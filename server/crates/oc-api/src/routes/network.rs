//! Cloud Network Monitoring: the connections the Datadog Agent's system-probe reports
//! (`otel.otel_network`, by minute in `otel.network_flows_1m` / `network_dns_1m`), aggregated into client → server flows the way Datadog's Network Analytics
//! does: each side grouped by a tag (`service` by default), filtered with `client_*` / `server_*`
//! tags, with volume, throughput, TCP retransmits, latency (RTT), jitter (RTT variance) and
//! connections.
//!
//! Endpoint tags come from, in order:
//! - what the reporting Agent attaches to its own side (`local.tags`, `host.name`, the container);
//! - the Kubernetes inventory (`status.podIP` → pod, namespace, service; `spec.clusterIP` →
//!   `kube_service`);
//! - the host's Datadog metadata (host tags such as `env`, `availability-zone`);
//! - other Agents' reports: an IP some Agent reported as its local address takes that side's tags.
//!
//! What resolves to nothing groups under `N/A` (hidden unless asked for); public addresses are
//! external traffic. Each connection is oriented client → server from its direction: outgoing
//! (and local) ones are the client's view, with the server behind a NAT address resolved through
//! the translation; incoming ones count only when the client isn't monitored itself (otherwise
//! the client already reported the same connection).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;

use axum::extract::State;
use axum::Json;
use clickhouse::Row;
use oc_query::{glob, parse_query, Term};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::logs::TimeRange;
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, OrgId};

fn default_group() -> String {
    "service".into()
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FlowRequest {
    pub range: TimeRange,
    /// `client_service:checkout server_env:prod -server_port:53`, plus free text matched against
    /// the client and server names.
    #[serde(default)]
    pub query: String,
    /// Tag the clients are grouped by: service, env, availability-zone, kube_namespace, pod_name,
    /// kube_service, host, container_name, short_image, ip, port, domain.
    #[serde(default = "default_group")]
    pub client_group_by: String,
    #[serde(default = "default_group")]
    pub server_group_by: String,
    /// Traffic to public addresses.
    #[serde(default = "yes")]
    pub show_external: bool,
    /// Traffic whose client or server has no value for the group-by tag (`N/A`).
    #[serde(default)]
    pub show_unresolved: bool,
    pub limit: usize,
}

#[derive(Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    /// The client's value of the client group-by tag, or `N/A`.
    pub client: String,
    pub server: String,
    /// Tags every connection of the flow shares, per side (`key:value`).
    pub client_tags: Vec<String>,
    pub server_tags: Vec<String>,
    /// Bytes the client sent / received.
    pub bytes_sent: u64,
    pub bytes_received: u64,
    /// Bytes per second over the range.
    pub throughput_sent: f64,
    pub throughput_received: f64,
    pub retransmits: u64,
    /// Mean round-trip time and its variance (jitter), microseconds (TCP).
    pub rtt_us: Option<f64>,
    pub rtt_var_us: Option<f64>,
    /// TCP connections opened / closed in the range.
    pub established: u64,
    pub closed: u64,
    /// Whether the server is a public address.
    pub external: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetworkFacetValue {
    pub value: String,
    /// Connection reports of the matching traffic.
    pub count: u64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetworkFacet {
    /// `client_service`, `server_port`, …
    pub key: String,
    pub values: Vec<NetworkFacetValue>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetworkPoint {
    /// Bucket start, epoch ms.
    pub t: i64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub established: u64,
    pub closed: u64,
    pub retransmits: u64,
    pub rtt_us: Option<f64>,
    pub rtt_var_us: Option<f64>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FlowPage {
    pub flows: Vec<Flow>,
    /// Flows before the limit.
    pub total: usize,
    pub total_bytes: u64,
    /// Whether any connection data exists (system-probe enabled somewhere).
    pub enabled: bool,
    pub step_ms: i64,
    /// Totals of the matching traffic over time (the summary graphs).
    pub series: Vec<NetworkPoint>,
    pub facets: Vec<NetworkFacet>,
}

/// A connection's traffic in one step of the series: start, bytes sent and received, retransmits, RTT and its variance
/// (summed over `rtt_n` reports), connections established and closed.
#[derive(Deserialize)]
struct ConnBucket {
    t: i64,
    sent: u64,
    received: u64,
    retransmits: u64,
    rtt_sum: f64,
    rtt_var_sum: f64,
    rtt_n: u64,
    established: u64,
    closed: u64,
}

/// Connections between the same two endpoints over the range.
#[derive(Row, Deserialize)]
struct ConnRow {
    host: String,
    direction: String,
    local_ip: String,
    local_port: String,
    local_tags: String,
    local_host_tags: String,
    container: String,
    remote_ip: String,
    remote_port: String,
    remote_tags: String,
    translated_ip: String,
    remote_domain: String,
    buckets: Vec<ConnBucket>,
}

#[derive(Row, Deserialize)]
struct PodRow {
    ip: String,
    name: String,
    namespace: String,
    service: String,
    node: String,
    cluster: String,
}

#[derive(Row, Deserialize)]
struct SvcRow {
    ip: String,
    name: String,
    namespace: String,
}

type Tags = BTreeMap<String, String>;

/// Tags known for an address.
fn add(tags: &mut Tags, key: &str, value: &str) {
    if !value.is_empty() {
        tags.entry(key.to_string()).or_insert_with(|| value.to_string());
    }
}

/// `key:value,key:value` → tags.
fn parse_tags(s: &str, into: &mut Tags) {
    for t in s.split(',') {
        if let Some((k, v)) = t.trim().split_once(':') {
            add(into, k, v);
        }
    }
}

/// Public (internet) address: not private, loopback, link-local, CGNAT or unique-local.
pub fn is_public(ip: &str) -> bool {
    match ip.parse::<IpAddr>() {
        Ok(IpAddr::V4(v)) => {
            let o = v.octets();
            !(v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified() || (o[0] == 100 && (64..128).contains(&o[1])))
        }
        Ok(IpAddr::V6(v)) => !(v.is_loopback() || v.is_unspecified() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80),
        Err(_) => false,
    }
}

/// One connection, oriented and tagged.
struct Oriented<'a> {
    row: &'a ConnRow,
    client: Tags,
    server: Tags,
    /// Reported by the server: what it received, the client sent.
    incoming: bool,
    external: bool,
}

/// Whether a side's tags satisfy the `<side>_*` terms (and free text against `label`), skipping
/// terms on `skip`.
fn matches(terms: &[Term], (client, server): (&Tags, &Tags), labels: (&str, &str), skip: Option<&str>) -> bool {
    terms.iter().all(|t| match t {
        Term::Tag { key, values, negate } => {
            if Some(key.as_str()) == skip {
                return true;
            }
            let (tags, k) = match key.split_once('_') {
                Some(("client", k)) => (client, k),
                Some(("server", k)) => (server, k),
                // Neutral tags (both sides): either side matches.
                _ => {
                    let hit = [client, server].iter().any(|s| s.get(key.as_str()).is_some_and(|v| values.iter().any(|p| glob(p, v))));
                    return hit != *negate;
                }
            };
            let hit = tags.get(k).is_some_and(|v| values.iter().any(|p| glob(p, v)));
            hit != *negate
        }
        Term::Text { text, negate } => {
            let t = text.to_lowercase();
            let hit = labels.0.to_lowercase().contains(&t) || labels.1.to_lowercase().contains(&t);
            hit != *negate
        }
        Term::Any { alternatives, negate } => alternatives.iter().any(|a| matches(a, (client, server), labels, skip)) != *negate,
    })
}

const UNRESOLVED: &str = "N/A";
/// Pairs of endpoints (and DNS clients per server and name) a page reads, those with the most traffic first.
const MAX_PAIRS: u64 = 100_000;

/// About 60 points, never under a minute (what `otel.network_flows_1m` keeps).
fn step_of(span_ms: i64) -> i64 {
    (span_ms / 60).max(60_000) / 60_000 * 60_000
}

/// Facets of each side, as in Datadog's Client / Server panels.
const FACET_KEYS: [&str; 9] = ["service", "env", "availability-zone", "kube_namespace", "pod_name", "host", "ip", "port", "domain"];

/// What the org knows about addresses: Kubernetes pods and services, and the hosts' Datadog tags.
struct Lookups {
    pods: Vec<PodRow>,
    services: Vec<SvcRow>,
    host_tags: HashMap<String, Vec<String>>,
}

async fn lookups(st: &AppState, org: &str) -> Result<Lookups, ApiError> {
    let ch = st.ch(org);
    let pods = ch
        .query(
            "SELECT Ip AS ip, argMax(Name, LastSeen) AS name, argMax(toString(Namespace), LastSeen) AS namespace, \
             argMax(coalesce(nullIf(Labels['tags.datadoghq.com/service'], ''), nullIf(Labels['app.kubernetes.io/name'], ''), Labels['app']), LastSeen) AS service, \
             argMax(toString(Node), LastSeen) AS node, argMax(toString(Cluster), LastSeen) AS cluster \
             FROM otel.k8s_inventory WHERE OrgId = {oc_org:String} AND Kind = 'Pod' AND NOT HostNetwork GROUP BY ip HAVING ip != ''",
        )
        .fetch_all::<PodRow>();
    let services = ch
        .query(
            "SELECT Ip AS ip, argMax(Name, LastSeen) AS name, argMax(toString(Namespace), LastSeen) AS namespace \
             FROM otel.k8s_inventory WHERE OrgId = {oc_org:String} AND Kind = 'Service' GROUP BY ip HAVING ip NOT IN ('', 'None')",
        )
        .fetch_all::<SvcRow>();
    let host_tags = sqlx::query_as::<_, (String, Vec<String>)>("SELECT host, host_tags FROM datadog_hosts WHERE org_id = $1").bind(org).fetch_all(&st.postgres);
    let (pods, services, host_tags) =
        tokio::try_join!(async { pods.await.map_err(ApiError::from) }, async { services.await.map_err(ApiError::from) }, async { host_tags.await.map_err(ApiError::from) })?;
    Ok(Lookups { pods, services, host_tags: host_tags.into_iter().collect() })
}

/// Address → tags, from the lookups and each Agent's report about its own addresses.
struct Directory {
    by_ip: HashMap<String, Tags>,
    /// Addresses some Agent reported as its own.
    monitored: HashSet<String>,
    host_tags: HashMap<String, Vec<String>>,
}

impl Directory {
    /// `locals`: (local ip, local tags, the host's tags, reporting host) of every connection.
    fn new<'a>(l: Lookups, locals: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str)>) -> Self {
        let mut d = Directory { by_ip: HashMap::new(), monitored: HashSet::new(), host_tags: l.host_tags };
        for p in l.pods {
            let mut t = Tags::new();
            add(&mut t, "pod_name", &p.name);
            add(&mut t, "kube_namespace", &p.namespace);
            add(&mut t, "service", &p.service);
            add(&mut t, "kube_cluster_name", &p.cluster);
            d.with_host(&mut t, &p.node);
            d.by_ip.insert(p.ip, t);
        }
        for s in l.services {
            let mut t = Tags::new();
            add(&mut t, "kube_service", &s.name);
            add(&mut t, "service", &s.name);
            add(&mut t, "kube_namespace", &s.namespace);
            d.by_ip.entry(s.ip).or_insert(t);
        }
        for (ip, tags, host_tags, host) in locals {
            if ip.is_empty() || ip.starts_with("127.") || ip == "::1" {
                continue;
            }
            d.monitored.insert(ip.to_string());
            let mut t = d.by_ip.remove(ip).unwrap_or_default();
            parse_tags(tags, &mut t);
            parse_tags(host_tags, &mut t);
            // A pod runs on the reporting host too: it gets the host's tags it doesn't set itself.
            d.with_host(&mut t, host);
            d.by_ip.insert(ip.to_string(), t);
        }
        d
    }

    fn with_host(&self, tags: &mut Tags, host: &str) {
        add(tags, "host", host);
        for t in self.host_tags.get(host).into_iter().flatten() {
            if let Some((k, v)) = t.split_once(':') {
                add(tags, k, v);
            }
        }
    }

    fn resolve(&self, ip: &str, reporter: &str) -> Tags {
        if ip.starts_with("127.") || ip == "::1" {
            let mut t = Tags::new();
            self.with_host(&mut t, reporter);
            add(&mut t, "service", &format!("localhost ({reporter})"));
            return t;
        }
        self.by_ip.get(ip).cloned().unwrap_or_default()
    }
}

/// Flows between the client and server groups in the range, biggest first, with the summary
/// series and the facets.
#[utoipa::path(post, path = "/api/v1/network/flows", operation_id = "network_flows", request_body = FlowRequest, responses((status = 200, body = FlowPage)), tag = "network")]
pub async fn flows(State(st): State<AppState>, OrgId(org): OrgId, Json(req): Json<FlowRequest>) -> ApiResult<FlowPage> {
    req.range.validate()?;
    for g in [&req.client_group_by, &req.server_group_by] {
        if g.is_empty() || g.len() > 100 {
            return Err(ApiError::BadRequest("invalid group-by tag".into()));
        }
    }
    let span_ms = (req.range.to - req.range.from).max(1);
    let step_ms = step_of(span_ms);
    let ch = st.ch(&org);
    // Each pair of endpoints once, with its steps: their number doesn't grow with the range. Past the limit, those with
    // the least traffic are left out.
    let conns = ch
        .query(
            "SELECT Host AS host, Direction AS direction, LocalIp AS local_ip, LocalPort AS local_port, LocalTags AS local_tags, LocalHostTags AS local_host_tags, \
             Container AS container, RemoteIp AS remote_ip, RemotePort AS remote_port, RemoteTags AS remote_tags, TranslatedIp AS translated_ip, RemoteDomain AS remote_domain, \
             groupArray((t, sent, received, retransmits, rtt_sum, rtt_var_sum, rtt_n, established, closed)) AS buckets \
             FROM (SELECT toInt64(toUnixTimestamp(toStartOfInterval(Minute, toIntervalSecond(?)))) * 1000 AS t, \
               Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain, \
               sum(Sent) AS sent, sum(Received) AS received, sum(Retransmits) AS retransmits, sum(RttSum) AS rtt_sum, sum(RttVarSum) AS rtt_var_sum, \
               sum(RttCount) AS rtt_n, sum(Established) AS established, sum(Closed) AS closed \
               FROM otel.network_flows_1m WHERE OrgId = {oc_org:String} AND Minute >= toStartOfMinute(fromUnixTimestamp64Milli(?)) AND Minute <= fromUnixTimestamp64Milli(?) \
               GROUP BY t, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain) \
             GROUP BY host, direction, local_ip, local_port, local_tags, local_host_tags, container, remote_ip, remote_port, remote_tags, translated_ip, remote_domain \
             ORDER BY sum(sent + received) DESC LIMIT ?",
        )
        .bind(step_ms / 1000)
        .bind(req.range.from)
        .bind(req.range.to)
        .bind(MAX_PAIRS)
        .fetch_all::<ConnRow>();
    let (conns, lookups) = tokio::try_join!(async { conns.await.map_err(ApiError::from) }, lookups(&st, &org))?;
    let dir = Directory::new(lookups, conns.iter().map(|c| (c.local_ip.as_str(), c.local_tags.as_str(), c.local_host_tags.as_str(), c.host.as_str())));

    let mut oriented: Vec<Oriented> = Vec::with_capacity(conns.len());
    for c in &conns {
        let (client_ip, server_ip, client_port, server_port) = match c.direction.as_str() {
            "incoming" => {
                if dir.monitored.contains(c.remote_ip.as_str()) || c.remote_ip.starts_with("127.") || dir.by_ip.get(&c.remote_ip).is_some_and(|t| t.contains_key("pod_name")) {
                    continue;
                }
                (c.remote_ip.as_str(), c.local_ip.as_str(), "", c.local_port.as_str())
            }
            _ => {
                let server = if c.translated_ip.is_empty() { c.remote_ip.as_str() } else { c.translated_ip.as_str() };
                (c.local_ip.as_str(), server, c.local_port.as_str(), c.remote_port.as_str())
            }
        };
        let mut client = dir.resolve(client_ip, &c.host);
        if c.direction != "incoming" {
            // The reporting side: its Agent's tags and container.
            parse_tags(&c.local_tags, &mut client);
            parse_tags(&c.local_host_tags, &mut client);
            add(&mut client, "container_id", &c.container);
        }
        let mut server = dir.resolve(server_ip, &c.host);
        add(&mut client, "ip", client_ip);
        add(&mut server, "ip", server_ip);
        add(&mut client, "port", client_port);
        add(&mut server, "port", server_port);
        if c.direction != "incoming" {
            // The name the client resolved the address from, and (same host) the remote service.
            add(&mut server, "domain", &c.remote_domain);
            parse_tags(&c.remote_tags, &mut server);
        }
        if c.direction == "incoming" {
            parse_tags(&c.local_tags, &mut server);
            parse_tags(&c.local_host_tags, &mut server);
        }
        // Behind a Kubernetes service: the service address is what the client asked for.
        if !c.translated_ip.is_empty() {
            if let Some(svc) = dir.by_ip.get(&c.remote_ip).and_then(|t| t.get("kube_service")) {
                add(&mut server, "kube_service", svc);
            }
        }
        let external = is_public(server_ip) && !server.contains_key("service");
        oriented.push(Oriented { row: c, client, server, incoming: c.direction == "incoming", external });
    }
    let enabled = !oriented.is_empty();

    let terms = parse_query(&req.query);
    let label = |tags: &Tags, key: &str| tags.get(key).cloned().unwrap_or_else(|| UNRESOLVED.to_string());
    let visible = |o: &Oriented| (req.show_external || !o.external) && (req.show_unresolved || (o.client.contains_key(&req.client_group_by) && o.server.contains_key(&req.server_group_by)));

    // Flows, series and facets of the visible traffic.
    struct Acc {
        flow: Flow,
        rtt_sum: f64,
        rtt_var_sum: f64,
        rtt_n: u64,
        client_common: Option<Tags>,
        server_common: Option<Tags>,
    }
    let common = |acc: &mut Option<Tags>, tags: &Tags| match acc {
        None => *acc = Some(tags.clone()),
        Some(c) => c.retain(|k, v| tags.get(k) == Some(v)),
    };
    let mut agg: HashMap<(String, String), Acc> = HashMap::new();
    let mut series: BTreeMap<i64, (NetworkPoint, f64, f64, u64)> = BTreeMap::new();
    for o in oriented.iter().filter(|o| visible(o)) {
        let (cl, sl) = (label(&o.client, &req.client_group_by), label(&o.server, &req.server_group_by));
        if !matches(&terms, (&o.client, &o.server), (&cl, &sl), None) {
            continue;
        }
        let a = agg.entry((cl.clone(), sl.clone())).or_insert_with(|| Acc {
            flow: Flow {
                client: cl,
                server: sl,
                client_tags: vec![],
                server_tags: vec![],
                bytes_sent: 0,
                bytes_received: 0,
                throughput_sent: 0.0,
                throughput_received: 0.0,
                retransmits: 0,
                rtt_us: None,
                rtt_var_us: None,
                established: 0,
                closed: 0,
                external: o.external,
            },
            rtt_sum: 0.0,
            rtt_var_sum: 0.0,
            rtt_n: 0,
            client_common: None,
            server_common: None,
        });
        common(&mut a.client_common, &o.client);
        common(&mut a.server_common, &o.server);
        for b in &o.row.buckets {
            let (sent, received) = if o.incoming { (b.received, b.sent) } else { (b.sent, b.received) };
            a.flow.bytes_sent += sent;
            a.flow.bytes_received += received;
            a.flow.retransmits += b.retransmits;
            a.flow.established += b.established;
            a.flow.closed += b.closed;
            a.rtt_sum += b.rtt_sum;
            a.rtt_var_sum += b.rtt_var_sum;
            a.rtt_n += b.rtt_n;
            let p =
                series.entry(b.t).or_insert_with(|| (NetworkPoint { t: b.t, bytes_sent: 0, bytes_received: 0, established: 0, closed: 0, retransmits: 0, rtt_us: None, rtt_var_us: None }, 0.0, 0.0, 0));
            p.0.bytes_sent += sent;
            p.0.bytes_received += received;
            p.0.established += b.established;
            p.0.closed += b.closed;
            p.0.retransmits += b.retransmits;
            p.1 += b.rtt_sum;
            p.2 += b.rtt_var_sum;
            p.3 += b.rtt_n;
        }
    }
    let secs = span_ms as f64 / 1000.0;
    let tags_of = |t: Option<Tags>| t.unwrap_or_default().into_iter().map(|(k, v)| format!("{k}:{v}")).collect();
    let mut flows: Vec<Flow> = agg
        .into_values()
        .map(|a| {
            let mut f = a.flow;
            f.rtt_us = (a.rtt_n > 0).then(|| a.rtt_sum / a.rtt_n as f64);
            f.rtt_var_us = (a.rtt_n > 0).then(|| a.rtt_var_sum / a.rtt_n as f64);
            f.throughput_sent = f.bytes_sent as f64 / secs;
            f.throughput_received = f.bytes_received as f64 / secs;
            f.client_tags = tags_of(a.client_common);
            f.server_tags = tags_of(a.server_common);
            f
        })
        .collect();
    flows.sort_by(|a, b| (b.bytes_sent + b.bytes_received).cmp(&(a.bytes_sent + a.bytes_received)).then(a.client.cmp(&b.client)).then(a.server.cmp(&b.server)));
    let total = flows.len();
    let total_bytes = flows.iter().map(|f| f.bytes_sent + f.bytes_received).sum();
    flows.truncate(req.limit.clamp(1, 1000));
    let series = series
        .into_values()
        .map(|(mut p, rtt, var, n)| {
            p.rtt_us = (n > 0).then(|| rtt / n as f64);
            p.rtt_var_us = (n > 0).then(|| var / n as f64);
            p
        })
        .collect();

    // Facets honour every filter except their own.
    let mut facets = Vec::new();
    for side in ["client", "server"] {
        for key in FACET_KEYS {
            let facet = format!("{side}_{key}");
            let mut values: HashMap<String, u64> = HashMap::new();
            for o in oriented.iter().filter(|o| visible(o)) {
                let (cl, sl) = (label(&o.client, &req.client_group_by), label(&o.server, &req.server_group_by));
                if !matches(&terms, (&o.client, &o.server), (&cl, &sl), Some(&facet)) {
                    continue;
                }
                let tags = if side == "client" { &o.client } else { &o.server };
                if let Some(v) = tags.get(key) {
                    *values.entry(v.clone()).or_default() += 1;
                }
            }
            let mut values: Vec<NetworkFacetValue> = values.into_iter().map(|(value, count)| NetworkFacetValue { value, count }).collect();
            values.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));
            values.truncate(100);
            facets.push(NetworkFacet { key: facet, values });
        }
    }
    Ok(Json(FlowPage { flows, total, total_bytes, enabled, step_ms, series, facets }))
}

// ================================================================ DNS

fn default_dns_server() -> String {
    "dns_server".into()
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DnsRequest {
    pub range: TimeRange,
    /// `client_service:checkout server_dns_query:*.example.net`, plus free text on the names.
    #[serde(default)]
    pub query: String,
    /// Tag the clients (making DNS requests) are grouped by.
    #[serde(default = "default_group")]
    pub client_group_by: String,
    /// How DNS servers are shown: dns_server (pod or task, else host, else IP), host, service, ip
    /// or dns_query (the domain queried).
    #[serde(default = "default_dns_server")]
    pub server_group_by: String,
    /// Clients without a value for their group-by tag (`N/A`).
    #[serde(default)]
    pub show_unresolved: bool,
    pub limit: usize,
}

#[derive(Serialize, ToSchema, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DnsFlow {
    pub client: String,
    pub server: String,
    pub client_tags: Vec<String>,
    pub server_tags: Vec<String>,
    /// Requests: responses of every kind plus timeouts.
    pub requests: u64,
    pub requests_per_sec: f64,
    pub noerror: u64,
    pub servfail: u64,
    pub nxdomain: u64,
    /// Error codes other than SERVFAIL and NXDOMAIN.
    pub other_errors: u64,
    pub timeouts: u64,
    /// Mean response time of answered requests, microseconds.
    pub response_time_us: Option<f64>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DnsPoint {
    pub t: i64,
    pub requests: u64,
    /// SERVFAIL, NXDOMAIN and other error codes.
    pub errors: u64,
    pub timeouts: u64,
    pub response_time_us: Option<f64>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DnsPage {
    pub flows: Vec<DnsFlow>,
    pub total: usize,
    /// Whether any DNS data exists.
    pub enabled: bool,
    pub step_ms: i64,
    pub series: Vec<DnsPoint>,
    pub facets: Vec<NetworkFacet>,
}

/// A client's requests for a name in one step of the series.
#[derive(Deserialize)]
struct DnsBucket {
    t: i64,
    noerror: u64,
    servfail: u64,
    nxdomain: u64,
    other: u64,
    timeouts: u64,
    latency_us: f64,
}

#[derive(Row, Deserialize)]
struct DnsRow {
    host: String,
    local_ip: String,
    local_tags: String,
    local_host_tags: String,
    container: String,
    remote_ip: String,
    query: String,
    query_type: String,
    buckets: Vec<DnsBucket>,
}

/// One DNS record, tagged per side.
struct DnsSide<'a> {
    row: &'a DnsRow,
    client: Tags,
    server: Tags,
}

const DNS_CLIENT_FACETS: [&str; 7] = ["service", "env", "availability-zone", "kube_namespace", "pod_name", "host", "ip"];
const DNS_SERVER_FACETS: [&str; 6] = ["dns_server", "host", "service", "ip", "dns_query", "dns_query_type"];

/// DNS traffic between clients and the DNS servers they query (Network Analytics' DNS view): the
/// Agent's DNS stats per connection, domain and query type.
#[utoipa::path(post, path = "/api/v1/network/dns", operation_id = "network_dns", request_body = DnsRequest, responses((status = 200, body = DnsPage)), tag = "network")]
pub async fn dns(State(st): State<AppState>, OrgId(org): OrgId, Json(req): Json<DnsRequest>) -> ApiResult<DnsPage> {
    req.range.validate()?;
    for g in [&req.client_group_by, &req.server_group_by] {
        if g.is_empty() || g.len() > 100 {
            return Err(ApiError::BadRequest("invalid group-by tag".into()));
        }
    }
    let span_ms = (req.range.to - req.range.from).max(1);
    let step_ms = step_of(span_ms);
    let ch = st.ch(&org);
    let rows = ch
        .query(
            "SELECT Host AS host, LocalIp AS local_ip, LocalTags AS local_tags, LocalHostTags AS local_host_tags, Container AS container, RemoteIp AS remote_ip, \
             Query AS query, toString(QueryType) AS query_type, groupArray((t, noerror, servfail, nxdomain, other, timeouts, latency_us)) AS buckets \
             FROM (SELECT toInt64(toUnixTimestamp(toStartOfInterval(Minute, toIntervalSecond(?)))) * 1000 AS t, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType, \
               sum(NoError) AS noerror, sum(ServFail) AS servfail, sum(NxDomain) AS nxdomain, sum(OtherErrors) AS other, sum(Timeouts) AS timeouts, sum(LatencyUs) AS latency_us \
               FROM otel.network_dns_1m WHERE OrgId = {oc_org:String} AND Minute >= toStartOfMinute(fromUnixTimestamp64Milli(?)) AND Minute <= fromUnixTimestamp64Milli(?) \
               GROUP BY t, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType) \
             GROUP BY host, local_ip, local_tags, local_host_tags, container, remote_ip, query, query_type \
             ORDER BY sum(noerror + servfail + nxdomain + other + timeouts) DESC LIMIT ?",
        )
        .bind(step_ms / 1000)
        .bind(req.range.from)
        .bind(req.range.to)
        .bind(MAX_PAIRS)
        .fetch_all::<DnsRow>();
    // Every Agent's own addresses (from all its connections), to name the DNS servers.
    let locals = ch
        .query(
            "SELECT DISTINCT LocalIp AS ip, LocalTags AS tags, LocalHostTags AS host_tags, toString(Host) AS host \
             FROM otel.network_flows_1m WHERE OrgId = {oc_org:String} AND Minute >= toStartOfMinute(fromUnixTimestamp64Milli(?)) AND Minute <= fromUnixTimestamp64Milli(?) LIMIT 50000",
        )
        .bind(req.range.from)
        .bind(req.range.to)
        .fetch_all::<(String, String, String, String)>();
    let (rows, locals, lookups) = tokio::try_join!(async { rows.await.map_err(ApiError::from) }, async { locals.await.map_err(ApiError::from) }, lookups(&st, &org))?;
    let dir = Directory::new(lookups, locals.iter().map(|(ip, tags, host_tags, host)| (ip.as_str(), tags.as_str(), host_tags.as_str(), host.as_str())));

    let sides: Vec<DnsSide> = rows
        .iter()
        .map(|r| {
            let mut client = dir.resolve(&r.local_ip, &r.host);
            parse_tags(&r.local_tags, &mut client);
            parse_tags(&r.local_host_tags, &mut client);
            add(&mut client, "container_id", &r.container);
            add(&mut client, "ip", &r.local_ip);
            let mut server = dir.resolve(&r.remote_ip, &r.host);
            let name = server.get("pod_name").or_else(|| server.get("task_name")).or_else(|| server.get("host")).cloned().unwrap_or_else(|| r.remote_ip.clone());
            add(&mut server, "dns_server", &name);
            add(&mut server, "ip", &r.remote_ip);
            add(&mut server, "port", "53");
            add(&mut server, "dns_query", &r.query);
            add(&mut server, "dns_query_type", &r.query_type);
            DnsSide { row: r, client, server }
        })
        .collect();
    let enabled = !sides.is_empty();
    let terms = parse_query(&req.query);
    let label = |tags: &Tags, key: &str| tags.get(key).cloned().unwrap_or_else(|| UNRESOLVED.to_string());
    let visible = |s: &DnsSide| req.show_unresolved || (s.client.contains_key(&req.client_group_by) && s.server.contains_key(&req.server_group_by));

    struct Acc {
        flow: DnsFlow,
        latency: f64,
        client_common: Option<Tags>,
        server_common: Option<Tags>,
    }
    let common = |acc: &mut Option<Tags>, tags: &Tags| match acc {
        None => *acc = Some(tags.clone()),
        Some(c) => c.retain(|k, v| tags.get(k) == Some(v)),
    };
    let mut agg: HashMap<(String, String), Acc> = HashMap::new();
    let mut series: BTreeMap<i64, (DnsPoint, f64)> = BTreeMap::new();
    for s in sides.iter().filter(|s| visible(s)) {
        let (cl, sl) = (label(&s.client, &req.client_group_by), label(&s.server, &req.server_group_by));
        if !matches(&terms, (&s.client, &s.server), (&cl, &sl), None) {
            continue;
        }
        let a = agg.entry((cl.clone(), sl.clone())).or_insert_with(|| Acc {
            flow: DnsFlow {
                client: cl,
                server: sl,
                client_tags: vec![],
                server_tags: vec![],
                requests: 0,
                requests_per_sec: 0.0,
                noerror: 0,
                servfail: 0,
                nxdomain: 0,
                other_errors: 0,
                timeouts: 0,
                response_time_us: None,
            },
            latency: 0.0,
            client_common: None,
            server_common: None,
        });
        common(&mut a.client_common, &s.client);
        common(&mut a.server_common, &s.server);
        for r in &s.row.buckets {
            let errors = r.servfail + r.nxdomain + r.other;
            a.flow.noerror += r.noerror;
            a.flow.servfail += r.servfail;
            a.flow.nxdomain += r.nxdomain;
            a.flow.other_errors += r.other;
            a.flow.timeouts += r.timeouts;
            a.latency += r.latency_us;
            let p = series.entry(r.t).or_insert_with(|| (DnsPoint { t: r.t, requests: 0, errors: 0, timeouts: 0, response_time_us: None }, 0.0));
            p.0.requests += r.noerror + errors + r.timeouts;
            p.0.errors += errors;
            p.0.timeouts += r.timeouts;
            p.1 += r.latency_us;
        }
    }
    let secs = span_ms as f64 / 1000.0;
    let tags_of = |t: Option<Tags>| t.unwrap_or_default().into_iter().map(|(k, v)| format!("{k}:{v}")).collect();
    let mut flows: Vec<DnsFlow> = agg
        .into_values()
        .map(|a| {
            let mut f = a.flow;
            let answered = f.noerror + f.servfail + f.nxdomain + f.other_errors;
            f.requests = answered + f.timeouts;
            f.requests_per_sec = f.requests as f64 / secs;
            f.response_time_us = (answered > 0).then(|| a.latency / answered as f64);
            f.client_tags = tags_of(a.client_common);
            f.server_tags = tags_of(a.server_common);
            f
        })
        .collect();
    flows.sort_by(|a, b| b.requests.cmp(&a.requests).then(a.client.cmp(&b.client)).then(a.server.cmp(&b.server)));
    let total = flows.len();
    flows.truncate(req.limit.clamp(1, 1000));
    let series = series
        .into_values()
        .map(|(mut p, latency)| {
            let answered = p.requests - p.timeouts;
            p.response_time_us = (answered > 0).then(|| latency / answered as f64);
            p
        })
        .collect();

    let mut facets = Vec::new();
    for (side, keys) in [("client", &DNS_CLIENT_FACETS[..]), ("server", &DNS_SERVER_FACETS[..])] {
        for key in keys {
            let facet = format!("{side}_{key}");
            let mut values: HashMap<String, u64> = HashMap::new();
            for s in sides.iter().filter(|s| visible(s)) {
                let (cl, sl) = (label(&s.client, &req.client_group_by), label(&s.server, &req.server_group_by));
                if !matches(&terms, (&s.client, &s.server), (&cl, &sl), Some(&facet)) {
                    continue;
                }
                let tags = if side == "client" { &s.client } else { &s.server };
                if let Some(v) = tags.get(*key) {
                    *values.entry(v.clone()).or_default() += 1;
                }
            }
            let mut values: Vec<NetworkFacetValue> = values.into_iter().map(|(value, count)| NetworkFacetValue { value, count }).collect();
            values.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));
            values.truncate(100);
            facets.push(NetworkFacet { key: facet, values });
        }
    }
    Ok(Json(DnsPage { flows, total, enabled, step_ms, series, facets }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> ConnRow {
        ConnRow {
            host: "h".into(),
            direction: "outgoing".into(),
            local_ip: "10.0.0.1".into(),
            local_port: String::new(),
            local_tags: String::new(),
            local_host_tags: String::new(),
            container: String::new(),
            remote_ip: "10.0.0.2".into(),
            remote_port: "443".into(),
            remote_tags: String::new(),
            translated_ip: String::new(),
            remote_domain: String::new(),
            buckets: vec![],
        }
    }

    #[test]
    fn public_addresses() {
        assert!(is_public("203.0.113.7"));
        assert!(!is_public("10.1.2.3"));
        assert!(!is_public("100.70.0.1"));
        assert!(!is_public("127.0.0.1"));
        assert!(!is_public("fd00::1"));
        assert!(is_public("2001:4860::8888"));
    }

    #[test]
    fn side_filters() {
        let r = row();
        let mut client = Tags::new();
        parse_tags("service:checkout,env:prod", &mut client);
        let mut server = Tags::new();
        parse_tags("service:billing,port:443", &mut server);
        let o = Oriented { row: &r, client, server, incoming: false, external: false };
        let ok = |q: &str| matches(&parse_query(q), (&o.client, &o.server), ("checkout", "billing"), None);
        assert!(ok("client_service:checkout server_port:443"));
        assert!(!ok("client_service:billing"));
        assert!(ok("-server_service:orders"));
        assert!(ok("env:prod"));
        assert!(ok("server_service:bill*"));
        assert!(ok("bill"));
        assert!(matches(&parse_query("client_service:billing"), (&o.client, &o.server), ("checkout", "billing"), Some("client_service")));
    }

    /// A record as the collector writes it: `minute` minutes before the last full one.
    async fn reports(st: &AppState, org: &str, rows: &[(i64, &str, String)]) {
        let base = chrono::Utc::now().timestamp_millis() / 60_000 * 60_000 - 60_000;
        let values: Vec<String> = rows
            .iter()
            .map(|(minute, host, attrs)| format!("(fromUnixTimestamp64Milli(toInt64({})), map('oc.org_id', '{org}', 'host.name', '{host}'), map({attrs}))", base - minute * 60_000 + 5_000))
            .collect();
        st.ch(org).query(&format!("INSERT INTO otel.otel_network (Timestamp, ResourceAttributes, LogAttributes) VALUES {}", values.join(", "))).execute().await.expect("insert connections");
    }

    fn past_hour() -> TimeRange {
        let now = chrono::Utc::now().timestamp_millis();
        TimeRange { from: now - 3_600_000, to: now }
    }

    /// A server's clients connect from a new port each time: they are one pair of endpoints, with all their traffic.
    #[tokio::test]
    async fn incoming_connections_count_once_per_client_and_step() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "network-ports").await;
        let incoming = |port: u32| {
            format!("'direction', 'incoming', 'local.ip', '10.0.0.9', 'local.port', '8080', 'local.port_ephemeral', 'false', 'local.tags', 'service:billing', 'remote.ip', '10.0.0.77', 'remote.port', '{port}', 'bytes_sent', '10', 'bytes_received', '3', 'rtt_us', '200', 'rtt_var_us', '20', 'tcp_established', '1'")
        };
        let rows: Vec<(i64, &str, String)> = (0..40).map(|i| (i64::from(i % 2) * 10, "i-0a1b2c3d4e5f60001", incoming(40_000 + i))).collect();
        reports(st, &org, &rows).await;
        let req = FlowRequest { range: past_hour(), query: String::new(), client_group_by: "ip".into(), server_group_by: "service".into(), show_external: true, show_unresolved: true, limit: 10 };
        let Json(page) = flows(State(st.clone()), OrgId(org), Json(req)).await.unwrap();
        assert_eq!(page.flows.len(), 1);
        let f = &page.flows[0];
        // The client sent what the server received.
        assert_eq!((f.client.as_str(), f.server.as_str(), f.bytes_sent, f.bytes_received, f.established, f.rtt_us), ("10.0.0.77", "billing", 120, 400, 40, Some(200.0)));
        assert_eq!(page.series.iter().map(|p| p.bytes_received).collect::<Vec<_>>(), [200, 200]);
        let ports = page.facets.iter().find(|f| f.key == "server_port").unwrap();
        assert_eq!(ports.values.iter().map(|v| (v.value.as_str(), v.count)).collect::<Vec<_>>(), [("8080", 1)]);
    }

    #[tokio::test]
    async fn dns_requests_add_up_over_the_steps() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "network-dns").await;
        let lookup = |port: u32, ok: u32, nx: u32| {
            format!("'kind', 'dns', 'direction', 'outgoing', 'local.ip', '10.0.0.9', 'local.port', '{port}', 'local.port_ephemeral', 'true', 'local.tags', 'service:billing', 'remote.ip', '10.0.0.53', 'dns.query', 'db.example.com', 'dns.query_type', 'A', 'dns.noerror', '{ok}', 'dns.nxdomain', '{nx}', 'dns.success_latency_us', '600'")
        };
        reports(st, &org, &[(0, "h", lookup(40_001, 2, 0)), (0, "h", lookup(40_002, 1, 1)), (12, "h", lookup(40_003, 2, 0))]).await;
        let req = DnsRequest { range: past_hour(), query: String::new(), client_group_by: "service".into(), server_group_by: "ip".into(), show_unresolved: false, limit: 10 };
        let Json(page) = dns(State(st.clone()), OrgId(org.clone()), Json(req)).await.unwrap();
        let f = &page.flows[0];
        assert_eq!((f.client.as_str(), f.server.as_str(), f.requests, f.noerror, f.nxdomain, f.response_time_us), ("billing", "10.0.0.53", 6, 5, 1, Some(300.0)));
        assert_eq!(page.series.iter().map(|p| p.requests).collect::<Vec<_>>(), [2, 4]);
        // DNS stats aren't traffic.
        let req = FlowRequest { range: past_hour(), query: String::new(), client_group_by: "service".into(), server_group_by: "service".into(), show_external: true, show_unresolved: true, limit: 10 };
        let Json(page) = flows(State(st.clone()), OrgId(org), Json(req)).await.unwrap();
        assert!(!page.enabled);
    }
}
