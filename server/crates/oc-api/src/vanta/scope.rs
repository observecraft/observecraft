//! What an org sends Vanta of its vulnerabilities ([`VantaScope`], saved with the connection): only what really runs,
//! not development. A host is sent while it was seen in the last [`SEEN_HOURS`] hours, an image while such a host runs
//! it (`csm_sbom_sightings`; one only left in a node's cache isn't), both on the hosts the scope names. Of the
//! libraries: a service's in production, and a repository's on its release branch, without development dependencies.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::routes::cloud_security_explore::glob;
use crate::routes::code_security::{is_production, Occurrence};
use crate::state::AppState;

/// Agents report their SBOMs at least hourly: a host silent for a day is gone (a CI runner, a replaced node).
pub const SEEN_HOURS: i32 = 24;

/// Which vulnerabilities are sent.
#[derive(Serialize, Deserialize, ToSchema, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VantaScope {
    /// Host names (`*` wildcards) whose vulnerabilities and running images are sent; none: every host. The Datadog Agent
    /// ends a Kubernetes node's name with its cluster's (`*-shop-prod`).
    pub hosts: Vec<String>,
    /// The repositories whose libraries are sent; none: every repository.
    pub repositories: Vec<VantaRepository>,
    /// Leave out the vulnerabilities no version fixes yet.
    pub only_fixable: bool,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VantaRepository {
    pub repository: String,
    /// Its release branch: results of another branch aren't sent. Empty: whichever branch was scanned.
    pub branch: String,
}

impl VantaScope {
    pub fn host(&self, name: &str) -> bool {
        self.hosts.is_empty() || self.hosts.iter().any(|p| glob(p, name))
    }

    pub fn repository(&self, repository: &str, branch: &str) -> bool {
        self.repositories.is_empty() || self.repositories.iter().any(|r| r.repository == repository && (r.branch.is_empty() || r.branch == branch))
    }

    pub fn fix(&self, fixed: Option<&str>) -> bool {
        !self.only_fixable || fixed.is_some()
    }

    /// Whether a library's occurrence is sent.
    pub fn occurrence(&self, o: &Occurrence) -> bool {
        if o.dev || o.resolved {
            return false;
        }
        if o.service.is_empty() {
            self.repository(&o.repository, &o.branch)
        } else {
            o.env.is_empty() || is_production(&o.env)
        }
    }
}

/// The hosts and images in scope, and how many there are in all.
#[derive(Debug, Default, PartialEq)]
pub struct Resources {
    pub hosts: BTreeSet<String>,
    pub images: BTreeSet<String>,
    pub hosts_total: usize,
    pub images_total: usize,
}

impl Resources {
    pub fn ids(&self) -> Vec<String> {
        self.hosts.iter().chain(&self.images).cloned().collect()
    }
}

/// The org's hosts and images the scope sends, of those seen in the last [`SEEN_HOURS`] hours or not.
pub async fn resources(st: &AppState, org: &str, scope: &VantaScope) -> Result<Resources, sqlx::Error> {
    let rows: Vec<(String, String, String, bool)> = sqlx::query_as(
        "SELECT e.id, e.kind, s.host, s.in_use AND s.last_seen > now() - make_interval(hours => $2) FROM csm_sbom_entities e \
         JOIN csm_sbom_sightings s ON s.org_id = e.org_id AND s.entity_id = e.id WHERE e.org_id = $1 AND e.last_seen > now() - make_interval(days => $3)",
    )
    .bind(org)
    .bind(SEEN_HOURS)
    .bind(crate::routes::cloud_security::STALE_DAYS)
    .fetch_all(&st.postgres)
    .await?;
    let mut out = Resources::default();
    let (mut hosts, mut images) = (BTreeSet::new(), BTreeSet::new());
    for (id, kind, host, running) in rows {
        let (all, sent) = if kind == "host" { (&mut hosts, &mut out.hosts) } else { (&mut images, &mut out.images) };
        if running && scope.host(&host) {
            sent.insert(id.clone());
        }
        all.insert(id);
    }
    (out.hosts_total, out.images_total) = (hosts.len(), images.len());
    Ok(out)
}

/// The org's repositories with libraries, and the branches scanned of each.
pub async fn repositories(st: &AppState, org: &str) -> Result<BTreeMap<String, Vec<String>>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT repository, branch FROM cs_libraries WHERE org_id = $1 AND repository <> '' UNION SELECT repository, branch FROM cs_dependency_findings WHERE org_id = $1 AND repository <> '' ORDER BY 1, 2",
    )
    .bind(org)
    .fetch_all(&st.postgres)
    .await?;
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (repository, branch) in rows {
        let branches = out.entry(repository).or_default();
        if !branch.is_empty() {
            branches.push(branch);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(hosts: &[&str], repositories: &[(&str, &str)]) -> VantaScope {
        VantaScope {
            hosts: hosts.iter().map(|h| h.to_string()).collect(),
            repositories: repositories.iter().map(|(r, b)| VantaRepository { repository: r.to_string(), branch: b.to_string() }).collect(),
            only_fixable: false,
        }
    }

    fn of_repository(branch: &str) -> Occurrence {
        Occurrence { source: "gitlab".into(), service: String::new(), env: String::new(), repository: "example-org/storefront".into(), branch: branch.into(), file: String::new(), dev: false, resolved: false, first_seen: 0, last_seen: 0 }
    }

    fn of_service(env: &str) -> Occurrence {
        Occurrence { source: "runtime".into(), service: "order-service".into(), env: env.into(), repository: String::new(), branch: String::new(), ..of_repository("") }
    }

    #[test]
    fn hosts_are_named_by_pattern() {
        let s = scope(&["*-shop-prod"], &[]);
        assert!(s.host("node-1-shop-prod") && !s.host("node-1-shop-dev"));
        assert!(scope(&[], &[]).host("node-1-shop-dev"), "no pattern: every host");
    }

    #[test]
    fn a_repositorys_libraries_are_sent_from_its_release_branch() {
        let s = scope(&[], &[("example-org/storefront", "main")]);
        assert!(s.occurrence(&of_repository("main")));
        assert!(!s.occurrence(&of_repository("develop")));
        assert!(!s.occurrence(&Occurrence { repository: "example-org/playground".into(), ..of_repository("main") }));
        assert!(scope(&[], &[("example-org/storefront", "")]).occurrence(&of_repository("develop")), "no branch: any");
        assert!(scope(&[], &[]).occurrence(&of_repository("develop")), "no repository chosen: all");
    }

    #[test]
    fn development_dependencies_and_resolved_ones_are_never_sent() {
        let s = scope(&[], &[]);
        assert!(!s.occurrence(&Occurrence { dev: true, ..of_repository("main") }));
        assert!(!s.occurrence(&Occurrence { resolved: true, ..of_repository("main") }));
    }

    #[test]
    fn services_are_sent_from_production() {
        let s = scope(&[], &[("example-org/storefront", "main")]);
        assert!(s.occurrence(&of_service("prod")));
        assert!(!s.occurrence(&of_service("staging")));
        assert!(s.occurrence(&of_service("")), "a service without an env isn't hidden");
    }

    #[tokio::test]
    async fn only_live_hosts_and_the_images_they_run_are_in_scope() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "vanta-scope").await;
        let report = |host: &'static str, images: &'static [(&'static str, bool)]| {
            let mut entities = vec![serde_json::json!({"kind": "host", "id": host, "heartbeat": true})];
            entities.extend(images.iter().map(|(id, used)| serde_json::json!({"kind": "container_image", "id": id, "inUse": used, "heartbeat": true})));
            serde_json::from_value::<crate::routes::cloud_security::SbomUpload>(serde_json::json!({"host": host, "entities": entities})).unwrap()
        };
        // `shared` runs on one production node and is only cached on the one that reports last.
        for upload in [
            report("node-1-shop-prod", &[("shared", true), ("old-build", false)]),
            report("node-2-shop-prod", &[("shared", false)]),
            report("node-1-shop-dev", &[("dev-only", true)]),
            report("node-9-shop-prod", &[("gone", true)]),
        ] {
            crate::routes::cloud_security::store_sbom(st, &org, &upload).await.unwrap();
        }
        sqlx::query("UPDATE csm_sbom_sightings SET last_seen = now() - interval '2 days' WHERE org_id = $1 AND host = 'node-9-shop-prod'").bind(&org).execute(&st.postgres).await.unwrap();
        let r = resources(st, &org, &scope(&["*-shop-prod"], &[])).await.unwrap();
        assert_eq!(r.hosts.iter().map(String::as_str).collect::<Vec<_>>(), ["node-1-shop-prod", "node-2-shop-prod"]);
        assert_eq!(r.images.iter().map(String::as_str).collect::<Vec<_>>(), ["shared"]);
        assert_eq!((r.hosts_total, r.images_total), (4, 4));
        let everywhere = resources(st, &org, &VantaScope::default()).await.unwrap();
        assert_eq!(everywhere.images.iter().map(String::as_str).collect::<Vec<_>>(), ["dev-only", "shared"], "still only what runs");
    }
}
