//! Cloud Security → Findings → Vulnerabilities, explored on the server: the search terms, quick filters, facets and
//! grouping the page offers, over every (advisory, resource, package) occurrence of the org's hosts and images. At a
//! thousand images there are hundreds of thousands of them, too many to send to the browser (tens of megabytes).

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::cloud_security::InfraVulnerability;
use super::code_security_model as model;

/// A search term as the page's query parser makes it: `key:value` (values ORed, `*` wildcards) or free text.
#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Term {
    Tag { key: String, values: Vec<String>, negate: bool },
    Text { text: String, negate: bool },
}

#[derive(Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ExploreRequest {
    /// open (default) | muted | all
    pub status: String,
    /// vulnerability (default) | package | resource | none
    pub group: String,
    pub terms: Vec<Term>,
    /// Only on running resources.
    pub running: bool,
    /// Only with an exploit in CISA's catalog.
    pub exploit: bool,
    /// Only with a fixed version.
    pub fix: bool,
    /// Only high and critical.
    pub severe: bool,
    /// Groups returned (default 500); `groupsTotal` counts them all.
    pub limit: usize,
}

#[derive(Serialize, ToSchema, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VulnFacetValue {
    pub value: String,
    pub count: usize,
}

#[derive(Serialize, ToSchema, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VulnFacet {
    pub key: String,
    pub values: Vec<VulnFacetValue>,
}

/// A group of occurrences, described by its first (most severe) one.
#[derive(Serialize, ToSchema, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VulnGroup {
    pub key: String,
    pub advisory_id: String,
    pub cve: Option<String>,
    pub title: String,
    pub severity: String,
    pub score: Option<f64>,
    pub ecosystem: String,
    pub package: String,
    pub version: String,
    pub fixed: Option<String>,
    pub resource_id: String,
    pub resource_name: String,
    pub resource_kind: String,
    pub os: String,
    /// Any occurrence on a running resource.
    pub running: bool,
    pub exploit_available: bool,
    /// Distinct resources and advisories in the group.
    pub resources: usize,
    pub vulnerabilities: usize,
}

#[derive(Serialize, ToSchema, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VulnExplore {
    /// Occurrences of the status, before the terms and quick filters.
    pub total: usize,
    pub groups_total: usize,
    pub groups: Vec<VulnGroup>,
    pub facets: Vec<VulnFacet>,
}

const DEFAULT_LIMIT: usize = 500;
const FACETS: [&str; 7] = ["severity", "resource_type", "@package", "ecosystem", "os", "host", "env"];

/// The values of a search key on an occurrence (the page's field names; `@` prefixes are ignored).
fn field<'a>(v: &'a InfraVulnerability, key: &str) -> Vec<&'a str> {
    match key.trim_start_matches('@') {
        "severity" => vec![&v.severity],
        "status" => vec![&v.status],
        "cve" => v.cve.iter().map(String::as_str).chain([v.advisory_id.as_str()]).collect(),
        "package" => vec![&v.package],
        "ecosystem" => vec![&v.ecosystem],
        "resource_type" => vec![&v.resource_kind],
        "resource" => vec![&v.resource_name],
        "host" => vec![&v.host],
        "os" => vec![&v.os],
        "env" => vec![&v.env],
        "running" => vec![if v.running { "true" } else { "false" }],
        "exploit_available" => vec![if v.exploit_available { "true" } else { "false" }],
        "fix_available" => vec![if v.fixed.is_some() { "true" } else { "false" }],
        _ => vec![],
    }
}

/// Case-insensitive match of a whole value against a pattern with `*` wildcards.
pub(crate) fn glob(pattern: &str, value: &str) -> bool {
    let (pattern, value) = (pattern.to_lowercase(), value.to_lowercase());
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == value;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !value.starts_with(first) || !value[first.len()..].ends_with(last) || value.len() < first.len() + last.len() {
        return false;
    }
    let mut rest = &value[first.len()..value.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match rest.find(part) {
            Some(i) => rest = &rest[i + part.len()..],
            None => return false,
        }
    }
    true
}

fn matches(v: &InfraVulnerability, terms: &[Term]) -> bool {
    terms.iter().all(|t| match t {
        Term::Tag { key, values, negate } => values.iter().any(|p| field(v, key).iter().any(|f| !f.is_empty() && glob(p, f))) != *negate,
        Term::Text { text, negate } => {
            let hay = format!("{} {} {} {} {}", v.advisory_id, v.cve.as_deref().unwrap_or(""), v.title, v.package, v.resource_name).to_lowercase();
            hay.contains(&text.to_lowercase()) != *negate
        }
    })
}

fn kept(status: &str, filter: &str) -> bool {
    match filter {
        "all" => true,
        "" | "open" => status == "open",
        f => status == f,
    }
}

/// Filters, facets and groups the occurrences as the page asks.
pub fn explore(rows: &[InfraVulnerability], req: &ExploreRequest) -> VulnExplore {
    let of_status: Vec<&InfraVulnerability> = rows.iter().filter(|v| kept(&v.status, &req.status)).collect();
    let mut hits: Vec<&InfraVulnerability> = of_status
        .iter()
        .copied()
        .filter(|v| {
            matches(v, &req.terms) && (!req.running || v.running) && (!req.exploit || v.exploit_available) && (!req.fix || v.fixed.is_some()) && (!req.severe || matches!(v.severity.as_str(), "high" | "critical"))
        })
        .collect();
    hits.sort_by(|a, b| model::severity_rank(&b.severity).cmp(&model::severity_rank(&a.severity)).then(b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)).then(a.key.cmp(&b.key)));
    let facets = FACETS
        .iter()
        .map(|key| {
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            for v in &hits {
                for f in field(v, key).into_iter().filter(|f| !f.is_empty()) {
                    *counts.entry(f).or_default() += 1;
                }
            }
            let mut values: Vec<VulnFacetValue> = counts.into_iter().map(|(value, count)| VulnFacetValue { value: value.to_string(), count }).collect();
            values.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));
            VulnFacet { key: key.to_string(), values }
        })
        .collect();
    // Groups in the order of their first (most severe) occurrence.
    let group_key = |v: &InfraVulnerability| match req.group.as_str() {
        "package" => format!("{}:{}@{}", v.ecosystem, v.package, v.version),
        "resource" => v.resource_id.clone(),
        "none" => v.key.clone(),
        _ => v.advisory_id.clone(),
    };
    #[derive(Default)]
    struct Group<'a> {
        items: Vec<&'a InfraVulnerability>,
        resources: HashSet<&'a str>,
        advisories: HashSet<&'a str>,
    }
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Group> = HashMap::new();
    for v in &hits {
        let k = group_key(v);
        let g = groups.entry(k.clone()).or_insert_with(|| {
            order.push(k);
            Group::default()
        });
        g.items.push(v);
        g.resources.insert(&v.resource_id);
        g.advisories.insert(&v.advisory_id);
    }
    let limit = if req.limit == 0 { DEFAULT_LIMIT } else { req.limit };
    let out = order
        .iter()
        .take(limit)
        .map(|k| {
            let Group { items, resources, advisories } = &groups[k];
            let v = items[0];
            VulnGroup {
                key: k.clone(),
                advisory_id: v.advisory_id.clone(),
                cve: v.cve.clone(),
                title: v.title.clone(),
                severity: v.severity.clone(),
                score: v.score,
                ecosystem: v.ecosystem.clone(),
                package: v.package.clone(),
                version: v.version.clone(),
                fixed: v.fixed.clone(),
                resource_id: v.resource_id.clone(),
                resource_name: v.resource_name.clone(),
                resource_kind: v.resource_kind.clone(),
                os: v.os.clone(),
                running: items.iter().any(|x| x.running),
                exploit_available: items.iter().any(|x| x.exploit_available),
                resources: resources.len(),
                vulnerabilities: advisories.len(),
            }
        })
        .collect();
    VulnExplore { total: of_status.len(), groups_total: order.len(), groups: out, facets }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::cloud_security::InfraVulnerability;

    fn vuln(advisory: &str, severity: &str, score: f64, resource: &str, package: &str) -> InfraVulnerability {
        InfraVulnerability {
            key: format!("csm-vuln:{advisory}:{resource}:{package}"),
            advisory_id: advisory.into(),
            cve: Some(format!("CVE-{advisory}")),
            aliases: vec![format!("CVE-{advisory}")],
            title: format!("{package}: flaw {advisory}"),
            severity: severity.into(),
            score: Some(score),
            cwes: vec![],
            ecosystem: "Alpine:v3.19".into(),
            package: package.into(),
            version: "1.0".into(),
            fixed: None,
            resource_id: resource.into(),
            resource_name: format!("registry.example.com/{resource}:1.0"),
            resource_kind: "container_image".into(),
            host: String::new(),
            env: "prod".into(),
            os: "alpine 3.19".into(),
            running: true,
            exploit_available: false,
            status: "open".into(),
            first_seen: 0,
            last_seen: 0,
        }
    }

    fn rows() -> Vec<InfraVulnerability> {
        let mut muted = vuln("A", "high", 7.5, "order-service", "example-musl");
        muted.status = "muted".into();
        let mut fixed = vuln("B", "critical", 9.8, "storefront-api", "example-zlib");
        fixed.fixed = Some("1.1".into());
        let mut idle = vuln("C", "medium", 5.0, "billing", "example-curl");
        idle.running = false;
        vec![vuln("A", "high", 7.5, "storefront-api", "example-musl"), muted, fixed, idle, vuln("A", "high", 7.5, "billing", "example-musl")]
    }

    fn request(group: &str) -> ExploreRequest {
        ExploreRequest { status: "open".into(), group: group.into(), limit: 100, ..Default::default() }
    }

    fn tag(key: &str, values: &[&str], negate: bool) -> Term {
        Term::Tag { key: key.into(), values: values.iter().map(|v| v.to_string()).collect(), negate }
    }

    #[test]
    fn vulnerabilities_group_by_advisory_most_severe_first() {
        let e = explore(&rows(), &request("vulnerability"));
        // Open occurrences: the muted one isn't counted.
        assert_eq!(e.total, 4);
        assert_eq!(e.groups_total, 3);
        let g: Vec<(&str, usize, usize)> = e.groups.iter().map(|g| (g.advisory_id.as_str(), g.resources, g.vulnerabilities)).collect();
        // The muted occurrence of A is left out (status open).
        assert_eq!(g, vec![("B", 1, 1), ("A", 2, 1), ("C", 1, 1)]);
        assert_eq!(e.groups[0].fixed.as_deref(), Some("1.1"));
        assert!(e.groups[1].running && !e.groups[2].running);
    }

    #[test]
    fn resources_and_packages_are_groups_too_and_none_lists_occurrences() {
        let by_resource = explore(&rows(), &request("resource"));
        let g: Vec<(&str, usize)> = by_resource.groups.iter().map(|g| (g.resource_id.as_str(), g.vulnerabilities)).collect();
        assert_eq!(g, vec![("storefront-api", 2), ("billing", 2)]);
        assert_eq!(explore(&rows(), &request("package")).groups_total, 3);
        assert_eq!(explore(&rows(), &request("none")).groups_total, 4);
        let mut all = request("none");
        all.status = "all".into();
        assert_eq!(explore(&rows(), &all).groups_total, 5);
    }

    #[test]
    fn terms_and_quick_filters_narrow_the_occurrences() {
        let mut r = request("none");
        r.terms = vec![tag("@package", &["example-m*"], false)];
        assert_eq!(explore(&rows(), &r).groups_total, 2);
        r.terms = vec![tag("severity", &["HIGH", "critical"], true)];
        assert_eq!(explore(&rows(), &r).groups.iter().map(|g| g.advisory_id.as_str()).collect::<Vec<_>>(), vec!["C"]);
        r.terms = vec![Term::Text { text: "ZLIB".into(), negate: false }];
        assert_eq!(explore(&rows(), &r).groups_total, 1);
        r.terms = vec![tag("unknown", &["x"], false)];
        assert_eq!(explore(&rows(), &r).groups_total, 0);
        let mut quick = request("none");
        quick.running = true;
        assert_eq!(explore(&rows(), &quick).groups_total, 3);
        quick.fix = true;
        assert_eq!(explore(&rows(), &quick).groups_total, 1);
        let mut severe = request("none");
        severe.severe = true;
        assert_eq!(explore(&rows(), &severe).groups_total, 3);
    }

    #[test]
    fn facets_count_the_matching_occurrences_and_groups_stop_at_the_limit() {
        let mut r = request("vulnerability");
        r.running = true;
        r.limit = 1;
        let e = explore(&rows(), &r);
        assert_eq!((e.groups.len(), e.groups_total), (1, 2));
        let severity = e.facets.iter().find(|f| f.key == "severity").unwrap();
        let counts: Vec<(&str, usize)> = severity.values.iter().map(|v| (v.value.as_str(), v.count)).collect();
        assert_eq!(counts, vec![("high", 2), ("critical", 1)]);
        assert!(e.facets.iter().any(|f| f.key == "@package"));
    }
}
