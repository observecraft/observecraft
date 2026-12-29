//! Which packages of a lockfile an application ships: those its runtime dependencies reach. GitLab's vulnerabilities
//! don't say whether a dependency is for development (tests, build tools), the lockfile does.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::routes::code_security_model::normalize_name;

/// A package version, its name normalized.
pub type Package = (String, String);

/// The lockfiles [`runtime_packages`] reads.
pub fn is_known(file: &str) -> bool {
    matches!(file.rsplit('/').next().unwrap_or(file), "package-lock.json" | "npm-shrinkwrap.json" | "pnpm-lock.yaml" | "uv.lock" | "poetry.lock")
}

/// The package versions `file` installs without development dependencies; None when it doesn't tell (another kind of
/// file, another format): then nothing is known to be for development.
pub fn runtime_packages(file: &str, text: &str) -> Option<HashSet<Package>> {
    let found = match file.rsplit('/').next().unwrap_or(file) {
        "package-lock.json" | "npm-shrinkwrap.json" => npm(&serde_json::from_str(text).ok()?),
        "pnpm-lock.yaml" => pnpm(&serde_yaml_ng::from_str(text).ok()?),
        "uv.lock" => uv(&toml::from_str(text).ok()?),
        "poetry.lock" => poetry(&toml::from_str(text).ok()?),
        _ => None,
    }?;
    (!found.is_empty()).then_some(found)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// npm's lockfile 2 and 3 mark each package only development dependencies need (`dev`).
fn npm(v: &Value) -> Option<HashSet<Package>> {
    let packages = v["packages"].as_object()?;
    Some(
        packages
            .iter()
            .filter(|(path, p)| path.contains("node_modules/") && p["dev"] != true && p["devOptional"] != true)
            .map(|(path, p)| {
                let name = p["name"].as_str().unwrap_or_else(|| path.rsplit("node_modules/").next().unwrap_or(path));
                (normalize_name("npm", name), text(p, "version").to_string())
            })
            .collect(),
    )
}

/// `name@version` of a pnpm dependency: its version without the peers it was resolved with, or the package an alias
/// names.
fn pnpm_key(name: &str, version: &str) -> String {
    if version.get(1..).is_some_and(|v| v.split('(').next().unwrap_or(v).contains('@')) {
        version.to_string()
    } else {
        format!("{name}@{version}")
    }
}

/// pnpm's lockfile 9: what the workspace's `dependencies` reach through `snapshots`; before, a `dev` mark per package.
fn pnpm(v: &Value) -> Option<HashSet<Package>> {
    let package = |key: &str| {
        let key = key.trim_start_matches('/').split('(').next().unwrap_or(key);
        let at = key.rfind('@').filter(|i| *i > 0)?;
        Some((normalize_name("npm", &key[..at]), key[at + 1..].to_string()))
    };
    let Some(snapshots) = v["snapshots"].as_object() else {
        let packages = v["packages"].as_object()?;
        let marked = packages.values().any(|p| p["dev"].is_boolean());
        return marked.then(|| packages.iter().filter(|(_, p)| p["dev"] != true).filter_map(|(k, _)| package(k)).collect());
    };
    let mut queue: Vec<String> = Vec::new();
    for importer in v["importers"].as_object()?.values() {
        for kind in ["dependencies", "optionalDependencies"] {
            queue.extend(importer[kind].as_object().into_iter().flatten().map(|(name, d)| pnpm_key(name, text(d, "version"))));
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(key) = queue.pop() {
        let Some(snapshot) = snapshots.get(&key) else { continue };
        if seen.insert(key) {
            for kind in ["dependencies", "optionalDependencies"] {
                queue.extend(snapshot[kind].as_object().into_iter().flatten().map(|(name, d)| pnpm_key(name, d.as_str().unwrap_or_default())));
            }
        }
    }
    Some(seen.iter().filter_map(|k| package(k)).collect())
}

/// uv's lockfile: what the project's `dependencies` (and extras) reach; `dev-dependencies` are its groups.
fn uv(v: &Value) -> Option<HashSet<Package>> {
    let packages = v["package"].as_array()?;
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, p) in packages.iter().enumerate() {
        by_name.entry(normalize_name("PyPI", text(p, "name"))).or_default().push(i);
    }
    let is_project = |p: &Value| ["virtual", "editable", "directory"].iter().any(|k| p["source"][k].is_string());
    let mut queue: Vec<usize> = (0..packages.len()).filter(|i| is_project(&packages[*i])).collect();
    let mut seen: HashSet<usize> = HashSet::new();
    while let Some(i) = queue.pop() {
        if !seen.insert(i) {
            continue;
        }
        let extras = packages[i]["optional-dependencies"].as_object().into_iter().flatten().filter_map(|(_, d)| d.as_array()).flatten();
        for d in packages[i]["dependencies"].as_array().into_iter().flatten().chain(extras) {
            let version = text(d, "version");
            queue.extend(by_name.get(&normalize_name("PyPI", text(d, "name"))).into_iter().flatten().filter(|j| version.is_empty() || text(&packages[**j], "version") == version));
        }
    }
    Some(seen.iter().filter(|i| !is_project(&packages[**i])).map(|i| (normalize_name("PyPI", text(&packages[*i], "name")), text(&packages[*i], "version").to_string())).collect())
}

/// Poetry's lockfile names each package's `groups` (2.1) or `category` (before 1.5); the versions between say nothing.
fn poetry(v: &Value) -> Option<HashSet<Package>> {
    let packages = v["package"].as_array()?;
    if !packages.iter().all(|p| p["groups"].is_array() || p["category"].is_string()) {
        return None;
    }
    let main = |p: &&Value| p["category"] == "main" || p["groups"].as_array().is_some_and(|g| g.iter().any(|g| g == "main"));
    Some(packages.iter().filter(main).map(|p| (normalize_name("PyPI", text(p, "name")), text(p, "version").to_string())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(file: &str, text: &str) -> Vec<String> {
        let mut out: Vec<String> = runtime_packages(file, text).unwrap().into_iter().map(|(n, v)| format!("{n}@{v}")).collect();
        out.sort();
        out
    }

    #[test]
    fn npm_marks_development_packages() {
        let lock = r#"{"lockfileVersion": 3, "packages": {"": {"name": "storefront"}, "node_modules/express": {"version": "4.21.0"},
            "node_modules/express/node_modules/qs": {"version": "6.13.0"}, "node_modules/vite": {"version": "5.0.0", "dev": true}}}"#;
        assert_eq!(names("web/package-lock.json", lock), ["express@4.21.0", "qs@6.13.0"]);
    }

    #[test]
    fn pnpm_packages_are_followed_from_the_runtime_dependencies() {
        let lock = "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      '@shop/ui':\n        specifier: ^1.0.0\n        version: 1.2.0(react@18.3.1)\n      strings:\n        specifier: npm:string-width@4\n        version: string-width@4.2.3\n    devDependencies:\n      vite:\n        specifier: ^5.0.0\n        version: 5.0.0\nsnapshots:\n  '@shop/ui@1.2.0(react@18.3.1)':\n    dependencies:\n      react: 18.3.1\n  react@18.3.1: {}\n  string-width@4.2.3: {}\n  vite@5.0.0:\n    dependencies:\n      esbuild: 0.19.0\n  esbuild@0.19.0: {}\n";
        assert_eq!(names("pnpm-lock.yaml", lock), ["@shop/ui@1.2.0", "react@18.3.1", "string-width@4.2.3"]);
        let older = "lockfileVersion: '6.0'\npackages:\n  /react@18.3.1:\n    dev: false\n  /vite@5.0.0(less@4.0.0):\n    dev: true\n";
        assert_eq!(names("pnpm-lock.yaml", older), ["react@18.3.1"]);
    }

    #[test]
    fn uv_packages_are_followed_from_the_project() {
        let lock = "version = 1\n[[package]]\nname = \"billing\"\nversion = \"0.1.0\"\nsource = { virtual = \".\" }\ndependencies = [{ name = \"fastapi\" }]\n[package.optional-dependencies]\npdf = [{ name = \"pypdf\" }]\n[package.dev-dependencies]\ndev = [{ name = \"pytest\" }]\n\
            [[package]]\nname = \"fastapi\"\nversion = \"0.115.0\"\nsource = { registry = \"https://pypi.org/simple\" }\ndependencies = [{ name = \"typing-extensions\" }]\n\
            [[package]]\nname = \"typing-extensions\"\nversion = \"4.12.0\"\n[[package]]\nname = \"pypdf\"\nversion = \"5.0.0\"\n[[package]]\nname = \"pytest\"\nversion = \"8.0.0\"\n";
        assert_eq!(names("uv.lock", lock), ["fastapi@0.115.0", "pypdf@5.0.0", "typing-extensions@4.12.0"]);
    }

    #[test]
    fn poetry_names_groups_or_says_nothing() {
        let lock = "[[package]]\nname = \"requests\"\nversion = \"2.32.0\"\ngroups = [\"main\", \"dev\"]\n[[package]]\nname = \"pytest\"\nversion = \"8.0.0\"\ngroups = [\"dev\"]\n";
        assert_eq!(names("poetry.lock", lock), ["requests@2.32.0"]);
        assert!(runtime_packages("poetry.lock", "[[package]]\nname = \"requests\"\nversion = \"2.32.0\"\n").is_none());
    }

    #[test]
    fn files_that_do_not_tell_are_left_alone() {
        assert!(runtime_packages("go.mod", "module example.com/shop").is_none() && !is_known("go.mod"));
        assert!(runtime_packages("package-lock.json", "not json").is_none() && is_known("web/package-lock.json"));
    }
}
