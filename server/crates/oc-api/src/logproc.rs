//! The internal listener (`OC_LOGPROC_ADDR`): the log indexer, and profile uploads from the intake
//! (`/ingest/profiles`, see `routes::profiles`) and feature flag evaluation counts
//! (`/ingest/feature-flag-evaluations`, see `routes::feature_flags`), connector packages' push definitions and
//! signing secrets for the intake (`/ingest/connectors/push`, see `connectors::push`), and the server's own metrics
//! (`/metrics`, Prometheus text; see `cache`).
//!
//! The log indexer: Vector sends every normalized log here (NDJSON, internal listener on
//! `OC_LOGPROC_ADDR`) alongside writing it to `oc.logs_raw_dedup`. Each log goes to the first of its org's
//! indexes whose filter matches; that index's exclusion filters may drop it (sampled
//! deterministically by log id) and its daily quota may cap it. Kept logs are written to `oc.logs_dedup`
//! with their index name and retention, which the table's TTL uses. With Flex Logs on, an index's
//! flex retention (its total time, standard + flex tier) is the retention written.
//!
//! Logs no index keeps are not lost: live tail and archives get every log (they read before this step).
//!
//! Before routing, the org's log pipelines (see `pipelines`) process each log, so index filters,
//! exclusion filters and the indexed row see the parsed and remapped log.
//!
//! After the pipelines, the org's standard attributes (see `standard_attributes`) copy alias values
//! to their standard names (`status_code` → `http.status_code`), so generated metrics and routing see them.
//!
//! After the pipelines and before routing, every log is counted in the org's generated metrics (see
//! `log_metrics`), so logs an index excludes still count. Each request's buckets are durably queued
//! before acknowledgement, and a background worker retries their export after failures/restarts.
//!
//! After the pipelines, logs matching a custom destination's query are queued for forwarding (see
//! `log_forwarding`), whether an index keeps them or not.
//!
//! After the pipelines and standard attributes, the org's Sensitive Data Scanner (see `sds`) redacts and tags each
//! log, so everything downstream (indexes, generated metrics, forwarding, the 72-hour copy) gets the scanned log.
//!
//! Index rules, pipelines, standard attributes, custom destinations, generated metrics and scanners are reloaded every 10 s.
//! Quota-bearing indexes reserve shared, durable admissions in Postgres before storage delivery.

#[path = "log_quota.rs"]
mod quota;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use oc_query::{matches, parse_query, Fields, Term};
use serde::Deserialize;
use serde_json::Value;

use crate::ingest_stats::{self, Stage};
use crate::log_forwarding::{self, Forwarder};
use crate::log_metrics::{self, Aggregator, Definition, OrgMetrics, Retention};
use crate::pipelines::{self, Pipeline};
use crate::standard_attributes::{self, Override, Remapper, StoredRow};
use crate::state::AppState;

const DAY_MS: i64 = 86_400_000;

struct Exclusion {
    terms: Vec<Term>,
    /// Share of matching logs dropped, 0–100.
    rate: f64,
}

struct IndexRule {
    name: String,
    terms: Vec<Term>,
    retention_days: u16,
    daily_quota: Option<u64>,
    reset_hour: i64,
    exclusions: Vec<Exclusion>,
}

impl IndexRule {
    /// Start (epoch ms) of the quota day containing `now`.
    fn day_start(&self, now: i64) -> i64 {
        let offset = self.reset_hour * 3_600_000;
        (now - offset).div_euclid(DAY_MS) * DAY_MS + offset
    }
}

#[derive(Default)]
struct Counter {
    day_start: i64,
    n: u64,
}

#[derive(Default)]
pub struct Indexer {
    /// Bound decoded requests and pending rows while admission/storage overlap.
    ingest_slots: std::sync::OnceLock<tokio::sync::Semaphore>,
    rules: RwLock<HashMap<String, Arc<Vec<IndexRule>>>>,
    counters: Mutex<HashMap<(String, String), Counter>>,
    quota_orgs: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Each org's enabled log pipelines, in order.
    pipelines: RwLock<HashMap<String, Arc<Vec<Pipeline>>>>,
    /// The standard attributes of each org that changed the defaults; others use the defaults.
    standard: RwLock<HashMap<String, Arc<Remapper>>>,
    /// Each org's generated metrics, and their buckets not flushed yet.
    log_metrics: RwLock<HashMap<String, Arc<OrgMetrics>>>,
    #[cfg(test)]
    metric_buckets: Mutex<Aggregator>,
    /// Each org's custom destinations and the logs queued for them.
    forwarder: Arc<Forwarder>,
    /// Each org's Sensitive Data Scanner, run after the pipelines.
    pub(crate) sds: Arc<crate::sds::Scanners>,
    /// The tags of each org's Datadog Agent hosts (`datadog_hosts`), by host: Datadog adds them to the host's logs.
    host_tags: RwLock<HashMap<String, Arc<HostTags>>>,
}

type HostTags = HashMap<String, Vec<(String, String)>>;

#[derive(sqlx::FromRow)]
struct LogMetricRow {
    org_id: String,
    name: String,
    query: String,
    aggregation: String,
    path: Option<String>,
    group_by: Value,
    raw: i32,
    rollup_5m: i32,
    rollup_1h: i32,
}

#[derive(sqlx::FromRow)]
struct PipelineRow {
    org_id: String,
    id: String,
    name: String,
    filter: String,
    processors: Value,
}

#[derive(Deserialize, sqlx::FromRow)]
struct RuleRow {
    org_id: String,
    name: String,
    filter: String,
    retention_days: i32,
    daily_quota: Option<i64>,
    quota_reset_hour: i16,
    exclusion_filters: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExclusionDef {
    query: String,
    sample_rate: f64,
    #[serde(default = "yes")]
    enabled: bool,
}

fn yes() -> bool {
    true
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

impl Indexer {
    async fn reload(&self, st: &AppState) -> Result<(), sqlx::Error> {
        let rows: Vec<RuleRow> = sqlx::query_as(
            "SELECT i.org_id, i.name, i.filter, \
             CASE WHEN COALESCE(f.flex_enabled, false) AND i.flex_retention_days IS NOT NULL THEN GREATEST(i.retention_days, i.flex_retention_days) ELSE i.retention_days END AS retention_days, \
             i.daily_quota, i.quota_reset_hour, i.exclusion_filters \
             FROM log_indexes i JOIN orgs o ON o.id = i.org_id LEFT JOIN org_logs_settings f ON f.org_id = i.org_id \
             WHERE o.status = 'active' ORDER BY i.org_id, i.position, i.created_at",
        )
        .fetch_all(&st.postgres)
        .await?;
        let mut by_org: HashMap<String, Vec<IndexRule>> = HashMap::new();
        for r in rows {
            let exclusions = serde_json::from_value::<Vec<ExclusionDef>>(r.exclusion_filters)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| e.enabled)
                .map(|e| Exclusion {
                    terms: parse_query(&e.query),
                    rate: e.sample_rate.clamp(0.0, 100.0),
                })
                .collect();
            by_org.entry(r.org_id).or_default().push(IndexRule {
                name: r.name,
                terms: parse_query(&r.filter),
                retention_days: r.retention_days.clamp(1, u16::MAX as i32) as u16,
                daily_quota: r.daily_quota.map(|q| q as u64),
                reset_hour: r.quota_reset_hour as i64,
                exclusions,
            });
        }
        *self.rules.write().unwrap() = by_org.into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
        self.reload_pipelines(st).await
    }

    async fn reload_pipelines(&self, st: &AppState) -> Result<(), sqlx::Error> {
        let rows: Vec<PipelineRow> = sqlx::query_as(
            "SELECT p.org_id, p.id::text AS id, p.name, p.filter, p.processors FROM log_pipelines p JOIN orgs o ON o.id = p.org_id \
             WHERE o.status = 'active' AND p.enabled ORDER BY p.org_id, p.position, p.created_at",
        )
        .fetch_all(&st.postgres)
        .await?;
        let mut by_org: HashMap<String, Vec<Pipeline>> = HashMap::new();
        for r in rows {
            let processors = r.processors.as_array().map(Vec::as_slice).unwrap_or_default();
            let (p, errors) = Pipeline::compile(&r.name, &r.filter, processors);
            // Saved pipelines were checked by the API; a processor that stopped compiling is skipped.
            if !errors.is_empty() {
                tracing::warn!(org = %r.org_id, pipeline = %r.id, errors = %errors.join("; "), "log pipeline processors skipped");
            }
            by_org.entry(r.org_id).or_default().push(p);
        }
        *self.pipelines.write().unwrap() = by_org.into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
        self.reload_standard_attributes(st).await?;
        self.reload_host_tags(st).await?;
        self.forwarder.reload(st).await?;
        self.sds.reload(&st.postgres).await?;
        self.reload_log_metrics(st).await
    }

    async fn reload_standard_attributes(&self, st: &AppState) -> Result<(), sqlx::Error> {
        let rows: Vec<StoredRow> = sqlx::query_as(
            "SELECT a.org_id, a.path, a.hidden, a.type, a.description, a.aliases, a.preserve_source FROM log_standard_attributes a \
             JOIN orgs o ON o.id = a.org_id WHERE o.status = 'active' ORDER BY a.org_id, a.path",
        )
        .fetch_all(&st.postgres)
        .await?;
        let mut by_org: HashMap<String, Vec<Override>> = HashMap::new();
        for r in rows {
            by_org.entry(r.org_id.clone()).or_default().push(Override::from(r));
        }
        *self.standard.write().unwrap() = by_org.into_iter().map(|(org, o)| (org, Arc::new(Remapper::compile(&standard_attributes::merge(&o))))).collect();
        Ok(())
    }

    async fn reload_host_tags(&self, st: &AppState) -> Result<(), sqlx::Error> {
        let rows: Vec<(String, String, Vec<String>)> = sqlx::query_as(
            "SELECT h.org_id, h.host, h.host_tags FROM datadog_hosts h JOIN orgs o ON o.id = h.org_id \
             WHERE o.status = 'active' AND cardinality(h.host_tags) > 0 AND h.updated_at > now() - interval '2 days'",
        )
        .fetch_all(&st.postgres)
        .await?;
        self.set_host_tags(rows);
        Ok(())
    }

    /// `(org, host, ["key:value", …])` rows; tags without a value are left out.
    fn set_host_tags(&self, rows: Vec<(String, String, Vec<String>)>) {
        let mut by_org: HashMap<String, HostTags> = HashMap::new();
        for (org, host, tags) in rows {
            let tags = tags.iter().filter_map(|t| t.split_once(':')).filter(|(k, v)| !k.is_empty() && !v.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect();
            by_org.entry(org).or_default().insert(host, tags);
        }
        *self.host_tags.write().unwrap() = by_org.into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
    }

    /// The host tags `host` carries in `org` that `has` doesn't name already.
    fn host_tags_for(&self, org: &str, host: &str, has: impl Fn(&str) -> bool) -> Vec<(String, String)> {
        let all = self.host_tags.read().unwrap();
        all.get(org).and_then(|hosts| hosts.get(host)).map(|tags| tags.iter().filter(|(k, _)| !has(k)).cloned().collect()).unwrap_or_default()
    }

    fn standard_for(&self, org: &str) -> Arc<Remapper> {
        self.standard.read().unwrap().get(org).cloned().unwrap_or_else(standard_attributes::default_remapper)
    }

    async fn reload_log_metrics(&self, st: &AppState) -> Result<(), sqlx::Error> {
        let rows: Vec<LogMetricRow> = sqlx::query_as(
            "SELECT m.org_id, m.name, m.query, m.aggregation, m.path, m.group_by, COALESCE(s.metrics_retention_days, 0) AS raw, \
             COALESCE(s.metrics_5m_days, 0) AS rollup_5m, COALESCE(s.metrics_1h_days, 0) AS rollup_1h \
             FROM log_metrics m JOIN orgs o ON o.id = m.org_id LEFT JOIN org_data_settings s ON s.org_id = m.org_id \
             WHERE o.status = 'active' ORDER BY m.org_id, m.name",
        )
        .fetch_all(&st.postgres)
        .await?;
        let mut by_org: HashMap<String, OrgMetrics> = HashMap::new();
        for r in rows {
            let retention = Retention {
                raw: r.raw,
                rollup_5m: r.rollup_5m,
                rollup_1h: r.rollup_1h,
            };
            let definition = Definition::stored(&r.name, &r.query, &r.aggregation, r.path.as_deref(), &r.group_by);
            by_org.entry(r.org_id).or_insert_with(|| OrgMetrics { definitions: Vec::new(), retention }).definitions.push(definition);
        }
        *self.log_metrics.write().unwrap() = by_org.into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
        Ok(())
    }

    /// The index that keeps this log (and its retention), or None when it isn't indexed.
    fn route(&self, org: &str, id: &str, f: &Fields<'_>, now: i64, reservations: &mut Reservations<'_>, rules: &HashMap<String, Arc<Vec<IndexRule>>>) -> Option<(String, u16)> {
        let rules = rules.get(org)?;
        let rule = rules.iter().find(|r| matches(&r.terms, f))?;
        if let Some(ex) = rule.exclusions.iter().find(|e| matches(&e.terms, f)) {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            id.hash(&mut h);
            if (h.finish() % 10_000) as f64 / 100.0 < ex.rate {
                return None;
            }
        }
        if let Some(quota) = rule.daily_quota {
            let start = rule.day_start(now);
            let mut counters = self.counters.lock().unwrap();
            let c = counters.entry((org.to_string(), rule.name.clone())).or_default();
            if c.day_start != start {
                *c = Counter { day_start: start, n: 0 };
            }
            if c.n >= quota {
                return None;
            }
            c.n += 1;
            *reservations.counts.entry((org.to_string(), rule.name.clone(), start)).or_default() += 1;
        }
        Some((rule.name.clone(), rule.retention_days))
    }
}

/// Roll back local routing changes until the shared admission transaction commits.
/// Durable reservations are cleared from this guard before attempting storage delivery.
struct Reservations<'a> {
    ix: &'a Indexer,
    counts: HashMap<(String, String, i64), u64>,
    metrics: Aggregator,
    admitted: Admissions,
    metric_definitions: HashMap<String, Arc<OrgMetrics>>,
    /// When set, the logs no index keeps (processed), for the Kafka ingester's 72-hour copy.
    unindexed: Option<Vec<u8>>,
    // Drop rolls back uncommitted working counters BEFORE releasing these local locks.
    guards: Vec<tokio::sync::OwnedMutexGuard<()>>,
}

impl<'a> Reservations<'a> {
    fn new(ix: &'a Indexer) -> Self {
        Self {
            ix,
            counts: HashMap::new(),
            unindexed: None,
            metrics: Aggregator::default(),
            admitted: Admissions::new(),
            metric_definitions: ix.log_metrics.read().unwrap().clone(),
            guards: Vec::new(),
        }
    }
}

impl Drop for Reservations<'_> {
    fn drop(&mut self) {
        let mut counters = self.ix.counters.lock().unwrap();
        for ((org, index, day), n) in &self.counts {
            if let Some(c) = counters.get_mut(&(org.clone(), index.clone())).filter(|c| c.day_start == *day) {
                c.n = c.n.saturating_sub(*n);
            }
        }
    }
}

type Admissions = HashMap<(String, String), (String, u16)>;

/// Reuse persisted admissions after a lost response or a restart. Only quota-bearing orgs need
/// this read. Bound each lookup and prune partitions using the processed event timestamps.
/// A log the indexer admits: Vector's rows (JSON) or the Kafka ingester's (`log_normalize::Row`).
pub(crate) trait IndexRow: Send {
    fn org_id(&self) -> &str;
    fn id(&self) -> &str;
    fn ts_ms(&self) -> Option<i64>;
    /// Calls `f` with the log's search fields.
    fn with_fields<R>(&self, f: impl FnOnce(&Fields<'_>) -> R) -> R;
    /// The log as custom destinations receive it.
    fn to_value(&self) -> Value;
    /// Appends the indexed row (a JSONEachRow line) kept by `index`.
    fn write_indexed(&mut self, out: &mut Vec<u8>, index: &str, retention: u16) -> bool;
    /// Appends the row as no index keeps it (the 72-hour copy).
    fn write_unindexed(&self, out: &mut Vec<u8>) -> bool {
        let ok = serde_json::to_writer(&mut *out, &self.to_value()).is_ok();
        if ok {
            out.push(b'\n');
        }
        ok
    }
}

impl IndexRow for Value {
    fn org_id(&self) -> &str {
        self.get("org_id").and_then(Value::as_str).unwrap_or("")
    }
    fn id(&self) -> &str {
        self.get("id").and_then(Value::as_str).unwrap_or("")
    }
    fn ts_ms(&self) -> Option<i64> {
        self.get("ts_ms").and_then(Value::as_i64)
    }
    fn with_fields<R>(&self, f: impl FnOnce(&Fields<'_>) -> R) -> R {
        let s = |k: &str| self.get(k).and_then(Value::as_str).unwrap_or("");
        let (tags, attr) = (string_map(self.get("tags")), string_map(self.get("attr")));
        f(&Fields { service: s("service"), status: s("status"), host: s("host"), source: s("source"), message: s("message"), tags: &tags, attr: &attr, index: None })
    }
    fn to_value(&self) -> Value {
        self.clone()
    }
    fn write_indexed(&mut self, out: &mut Vec<u8>, index: &str, retention: u16) -> bool {
        if let Some(o) = self.as_object_mut() {
            o.insert("index_name".into(), Value::String(index.to_string()));
            o.insert("retention_days".into(), Value::from(retention));
        }
        let ok = serde_json::to_writer(&mut *out, self).is_ok();
        if ok {
            out.push(b'\n');
        }
        ok
    }
}

impl IndexRow for crate::log_normalize::Row {
    fn org_id(&self) -> &str {
        &self.org_id
    }
    fn id(&self) -> &str {
        &self.id
    }
    fn ts_ms(&self) -> Option<i64> {
        Some(self.ts_ms)
    }
    fn with_fields<R>(&self, f: impl FnOnce(&Fields<'_>) -> R) -> R {
        f(&Fields { service: &self.service, status: &self.status, host: &self.host, source: &self.source, message: &self.message, tags: &self.tags, attr: &self.attr, index: None })
    }
    fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
    fn write_unindexed(&self, out: &mut Vec<u8>) -> bool {
        let ok = serde_json::to_writer(&mut *out, self).is_ok();
        if ok {
            out.push(b'\n');
        }
        ok
    }
    fn write_indexed(&mut self, out: &mut Vec<u8>, index: &str, retention: u16) -> bool {
        self.index_name = Some(index.to_string());
        self.retention_days = Some(retention);
        let ok = serde_json::to_writer(&mut *out, self).is_ok();
        if ok {
            out.push(b'\n');
        }
        ok
    }
}

async fn persisted_admissions<R: IndexRow>(st: &AppState, rows: &[&R]) -> Result<Admissions, String> {
    #[derive(clickhouse::Row, Deserialize)]
    struct Admission {
        event_id: String,
        index_name: String,
        retention_days: u16,
    }
    let mut by_org: HashMap<&str, Vec<(&str, i64)>> = HashMap::new();
    for ev in rows {
        let org = Some(ev.org_id()).filter(|o| !o.is_empty()).ok_or("missing quota organization")?;
        let id = Some(ev.id()).filter(|i| !i.is_empty()).ok_or("missing quota event ID")?;
        let ts = ev.ts_ms().ok_or("missing quota event timestamp")?;
        by_org.entry(org).or_default().push((id, ts));
    }
    let mut out = Admissions::new();
    for (org, events) in by_org {
        for chunk in events.chunks(1000) {
            let min = chunk.iter().map(|e| e.1).min().unwrap();
            let max = chunk.iter().map(|e| e.1).max().unwrap();
            let ids: Vec<&str> = chunk.iter().map(|e| e.0).collect();
            let found = st
                .clickhouse
                .query(
                    "SELECT toString(id) AS event_id, toString(index_name) AS index_name, retention_days FROM logs_read WHERE org_id = ? \
                 AND timestamp >= fromUnixTimestamp64Milli(?) AND timestamp <= fromUnixTimestamp64Milli(?) \
                 AND id IN arrayMap(x -> toUUIDOrZero(x), ?)",
                )
                .bind(org)
                .bind(min)
                .bind(max)
                .bind(ids)
                .fetch_all::<Admission>()
                .await
                .map_err(|e| e.to_string())?;
            for r in found {
                out.insert((org.to_string(), r.event_id), (r.index_name, r.retention_days));
            }
        }
    }
    Ok(out)
}

fn string_map(v: Option<&Value>) -> HashMap<String, String> {
    v.and_then(Value::as_object)
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect())
        .unwrap_or_default()
}

/// Process pipelines once, before looking up the persisted event identities and timestamps.
fn prepare_batch(ix: &Indexer, body: &[u8], now: i64) -> Vec<Value> {
    prepare_rows(ix, body.split(|b| *b == b'\n').filter(|l| !l.is_empty()).filter_map(|line| serde_json::from_slice::<Value>(line).ok()).collect(), now)
}

/// [`prepare_batch`] for the Kafka ingester's rows, before they become JSON: pipelines and standard attributes
/// run on the typed attributes `log_normalize` kept, so nothing is parsed again.
pub(crate) fn prepare_normalized(ix: &Indexer, rows: &mut [crate::log_normalize::Row], now: i64) {
    let all = ix.pipelines.read().unwrap().clone();
    for row in rows {
        let added = ix.host_tags_for(&row.org_id, &row.host, |k| row.tags.contains_key(k));
        row.tags.extend(added);
        let org_pipelines = all.get(&row.org_id).cloned().unwrap_or_default();
        let standard = ix.standard_for(&row.org_id);
        if org_pipelines.is_empty() && !standard.names_an_alias(row.attr.keys()) {
            scan_normalized(&ix.sds, row, true);
            continue;
        }
        let mut log = pipelines::log::Log::default();
        log.message = row.message.clone();
        log.status = row.status.clone();
        log.service = row.service.clone();
        log.host = row.host.clone();
        log.source = row.source.clone();
        log.trace_id = row.trace_id.clone();
        log.tags = row.tags.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        log.attrs = std::mem::take(&mut row.attrs);
        if pipelines::process_log(&org_pipelines, &ix.standard_for(&row.org_id), &mut log, log_metrics::processing_clock(&row.id, now)) {
            row.message = log.message;
            row.status = log.status;
            row.service = log.service;
            row.host = log.host;
            row.source = log.source;
            row.trace_id = log.trace_id;
            row.tags = log.tags.into_iter().collect();
            row.attr = pipelines::log::flatten(&log.attrs).into_iter().collect();
            if let Some(at) = log.timestamp_ms.and_then(chrono::DateTime::from_timestamp_millis) {
                row.timestamp = at;
                row.ts_ms = at.timestamp_millis();
            }
        }
        row.attrs = log.attrs;
        scan_normalized(&ix.sds, row, true);
    }
}

/// Runs the org's Sensitive Data Scanner on a row of the Kafka ingester; `counted` counts its matches (not for
/// live tail's copy).
pub(crate) fn scan_normalized(sds: &crate::sds::Scanners, row: &mut crate::log_normalize::Row, counted: bool) {
    let crate::log_normalize::Row { org_id, id, service, status, host, source, message, tags, attr, .. } = row;
    let mut target = crate::sds::Target { id, service, status, host, source, message, tags, attr };
    if counted {
        sds.scan(org_id, &mut target);
    } else {
        sds.scan_uncounted(org_id, &mut target);
    }
}

/// [`prepare_batch`] of rows already parsed (the Kafka ingester's).
pub(crate) fn prepare_rows(ix: &Indexer, input: Vec<Value>, now: i64) -> Vec<Value> {
    let mut rows = Vec::with_capacity(input.len());
    for mut ev in input {
        let org_id = ev.get("org_id").and_then(Value::as_str).unwrap_or("").to_string();
        let org_pipelines = ix.pipelines.read().unwrap().get(&org_id).cloned().unwrap_or_default();
        let clock = ev.get("id").and_then(Value::as_str).map(|id| log_metrics::processing_clock(id, now)).unwrap_or(now);
        let host = ev.get("host").and_then(Value::as_str).unwrap_or_default();
        let added = ix.host_tags_for(&org_id, host, |k| ev.get("tags").is_some_and(|t| t.get(k).is_some()));
        if !added.is_empty() {
            if !ev.get("tags").is_some_and(Value::is_object) {
                ev["tags"] = Value::Object(Default::default());
            }
            let tags = ev["tags"].as_object_mut().unwrap();
            tags.extend(added.into_iter().map(|(k, v)| (k, Value::String(v))));
        }
        pipelines::process_row(&org_pipelines, &ix.standard_for(&org_id), &mut ev, clock);
        ix.sds.scan_row(&org_id, &mut ev);
        rows.push(ev);
    }
    rows
}

fn admit_batch<R: IndexRow>(ix: &Indexer, rows: Vec<R>, existing: &Admissions, reservations: &mut Reservations<'_>, now: i64, rules: &HashMap<String, Arc<Vec<IndexRule>>>) -> (Vec<u8>, usize, usize) {
    let (mut out, mut kept) = (Vec::new(), 0);
    let seen = rows.len();
    let mut decisions = HashMap::new();
    for mut ev in rows {
        let (org, id) = (ev.org_id().to_string(), ev.id().to_string());
        // Duplicate identities in one batch spend one slot, including before any row is persisted.
        let key = (org.clone(), id.clone());
        let decision = ev.with_fields(|f| {
            if let Some(m) = reservations.metric_definitions.get(&org).cloned() {
                let ts = ev.ts_ms().unwrap_or(now);
                reservations.metrics.record_event(&org, &m, f, ts, log_metrics::processing_clock(&id, now), &id);
            }
            ix.forwarder.record_with(&org, f, || ev.to_value());
            decisions.entry(key.clone()).or_insert_with(|| existing.get(&key).cloned().or_else(|| ix.route(&org, &id, f, now, reservations, rules))).clone()
        });
        let Some((index, retention)) = decision else {
            if let Some(out) = reservations.unindexed.as_mut() {
                ev.write_unindexed(out);
            }
            continue;
        };
        reservations.admitted.insert((org, id), (index.clone(), retention));
        if ev.write_indexed(&mut out, &index, retention) {
            kept += 1;
        }
    }
    (out, seen, kept)
}

#[cfg(test)]
fn route_batch(ix: &Indexer, body: &[u8]) -> (Vec<u8>, usize, usize) {
    let now = now_ms();
    let mut reservations = Reservations::new(ix);
    let rules = ix.rules.read().unwrap().clone();
    let result = admit_batch(ix, prepare_batch(ix, body, now), &Admissions::new(), &mut reservations, now, &rules);
    reservations.counts.clear();
    *ix.metric_buckets.lock().unwrap() = std::mem::take(&mut reservations.metrics);
    result
}

// Keep metric expansion bounded independently of indexed storage batching. Each admission is
// durable before reaching this buffer; a failure/cancellation leaves Kafka as the source owner.
const INDEX_WRITE_EVENTS: usize = 65_536;
const INDEX_WRITE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
struct PendingRows {
    bytes: Vec<u8>,
    events: usize,
}
impl PendingRows {
    async fn flush(&mut self, st: &AppState) -> Result<(), String> {
        if self.events == 0 {
            return Ok(());
        }
        self.events = 0;
        insert_rows(st, "oc.logs_dedup", std::mem::take(&mut self.bytes)).await
    }

    async fn push(&mut self, st: &AppState, rows: Vec<u8>, kept: usize) -> Result<(), String> {
        if kept == 0 {
            return Ok(());
        }
        if self.events + kept > INDEX_WRITE_EVENTS || self.bytes.len() + rows.len() > INDEX_WRITE_BYTES {
            self.flush(st).await?;
        }
        // One oversized admission chunk is delivered directly, never retained alongside a buffer.
        if kept >= INDEX_WRITE_EVENTS || rows.len() >= INDEX_WRITE_BYTES {
            return insert_rows(st, "oc.logs_dedup", rows).await;
        }
        self.bytes.extend_from_slice(&rows);
        self.events += kept;
        Ok(())
    }
}

async fn ingest(State((st, ix)): State<(AppState, Arc<Indexer>)>, headers: HeaderMap, body: Bytes) -> StatusCode {
    if !internal_authorized(st.config.internal_token.as_deref(), &headers) {
        return StatusCode::UNAUTHORIZED;
    }
    let _request_timer = ingest_stats::timer(Stage::Request);
    let slot_timer = ingest_stats::timer(Stage::RequestSlot);
    let Ok(_slot) = ix.ingest_slots.get_or_init(|| tokio::sync::Semaphore::new(4)).acquire().await else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    drop(slot_timer);
    let now = now_ms();
    let prepared = prepare_batch(&ix, &body, now);
    match index(&st, &ix, prepared, false).await {
        Ok(_) => StatusCode::OK,
        Err(e) => {
            tracing::warn!(error = %e, "indexing logs failed");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

/// Admits prepared rows to their indexes and stores the kept ones in `oc.logs_dedup`, with their generated
/// metrics durably queued. An error leaves the batch to be delivered again; committed prefixes replay safely.
/// With `unindexed`, returns the logs no index kept (JSONEachRow, processed), for the 72-hour copy.
pub(crate) async fn index<R: IndexRow>(st: &AppState, ix: &Indexer, prepared: Vec<R>, unindexed: bool) -> Result<Vec<u8>, String> {
    let rules = ix.rules.read().unwrap().clone();
    let quota_rows: Vec<&R> = {
        prepared
            .iter()
            .filter(|ev| rules.get(ev.org_id()).is_some_and(|rs| rs.iter().any(|r| r.daily_quota.is_some())))
            .collect()
    };
    let lookup_timer = ingest_stats::timer(Stage::PersistedLookup);
    let mut existing = match persisted_admissions(st, &quota_rows).await {
        Ok(existing) => existing,
        Err(e) => return Err(format!("checking persisted log admissions: {e}")),
    };
    drop(lookup_timer);
    let mut reservations = Reservations::new(ix);
    let mut skipped = Vec::new();
    let has_metrics = prepared
        .iter()
        .any(|ev| reservations.metric_definitions.contains_key(ev.org_id()));
    // Quota metadata does not expand per-event metric series, so it can amortize transactions
    // over larger chunks. Keep generated metric expansion at its existing memory bound.
    let chunk_size = if has_metrics { 512 } else if !quota_rows.is_empty() { 2048 } else { usize::MAX };
    let mut pending = PendingRows::default();
    let mut input = prepared.into_iter();
    loop {
        // Per-event identity must survive transport, but its expansion must not accumulate for
        // an entire Vector batch. Committed prefixes are safe to repeat after a later failure.
        let chunk: Vec<_> = input.by_ref().take(chunk_size).collect();
        if chunk.is_empty() {
            break;
        }
        // Only the admission transaction needs the working-counter locks. Never retain them
        // through ClickHouse/outbox I/O. Stable org order also applies to mixed chunks.
        let orgs: std::collections::BTreeSet<_> =
            chunk.iter().map(|ev| ev.org_id()).filter(|org| rules.get(*org).is_some_and(|rs| rs.iter().any(|r| r.daily_quota.is_some()))).collect();
        let locks: Vec<_> = {
            let mut gates = ix.quota_orgs.lock().unwrap();
            orgs.into_iter().map(|org| gates.entry(org.to_string()).or_default().clone()).collect()
        };
        let gate_timer = ingest_stats::timer(Stage::OrgGate);
        for lock in locks {
            reservations.guards.push(lock.lock_owned().await);
        }
        drop(gate_timer);
        reservations.unindexed = unindexed.then(Vec::new);
        let admission_timer = ingest_stats::timer(Stage::Admission);
        let admission = tokio::time::timeout(Duration::from_secs(20), quota::admit(st, ix, chunk, &mut existing, &mut reservations, now_ms(), &rules)).await;
        drop(admission_timer);
        let (rows, _seen, kept) = match admission {
            Ok(Ok(result)) => result,
            failure => return Err(format!("reserving shared log quota: {failure:?}")),
        };
        // A committed admission has cleared counts; cancellation/errors instead drop Reservations
        // with the guards still held, so rollback cannot clobber another request's working copy.
        reservations.guards.clear();
        skipped.extend(reservations.unindexed.take().unwrap_or_default());
        pending.push(st, rows, kept).await?;
        let (points, dropped) = reservations.metrics.take_contributions();
        for ((org, metric), logs) in dropped {
            tracing::warn!(%org, %metric, logs, max_series = log_metrics::MAX_SERIES_PER_METRIC, "generated metric has too many series: logs of new series not counted");
        }
        let outbox_timer = ingest_stats::timer(Stage::OutboxEnqueue);
        // Both log storage and the durable metric spool must succeed before the sender can commit.
        crate::log_metric_outbox::enqueue(st, points).await.map_err(|e| format!("persisting generated metric exports: {e}"))?;
        drop(outbox_timer);
        reservations.counts.clear();
        existing.extend(reservations.admitted.drain());
    }
    pending.flush(st).await?;
    Ok(skipped)
}

/// `INSERT INTO <table> … FORMAT JSONEachRow` of NDJSON rows.
pub(crate) async fn insert_rows(st: &AppState, table: &str, rows: Vec<u8>) -> Result<(), String> {
    let _timer = (table == "oc.logs_dedup").then(|| ingest_stats::timer(Stage::IndexedInsert));
    let query = format!("INSERT INTO {table} SETTINGS input_format_skip_unknown_fields = 1, date_time_input_format = 'best_effort', insert_distributed_sync = 1 FORMAT JSONEachRow");
    let res = st.ingest_http
        .post(&st.config.clickhouse_url)
        .timeout(Duration::from_secs(30))
        .basic_auth(&st.config.clickhouse_user, Some(&st.config.clickhouse_password))
        .query(&[("query", query.as_str()), ("wait_end_of_query", "1")])
        .body(rows)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let body = res.text().await.map_err(|e| e.to_string())?;
    if status.is_success() && body.trim().is_empty() {
        return Ok(());
    }
    Err(format!("{status}: {}", body.chars().take(300).collect::<String>()))
}

/// Requests to the internal listener carry `Authorization: Bearer <OC_INTERNAL_TOKEN>` when it is set.
pub(crate) fn internal_authorized(token: Option<&str>, headers: &HeaderMap) -> bool {
    token.is_none_or(|token| headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) == Some(token))
}

/// The server's own counters (shared cache: `oc_cache_*`) in Prometheus text format, for the
/// Datadog Agent's OpenMetrics check or a Collector's `prometheus` receiver.
async fn internal_metrics(State(st): State<AppState>, headers: HeaderMap) -> Response {
    if !internal_authorized(st.config.internal_token.as_deref(), &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], st.cache.render_metrics() + &ingest_stats::render()).into_response()
}

/// Starts the internal indexer listener and its refresh loops.
pub async fn serve(st: AppState) -> anyhow::Result<()> {
    let ix = Arc::new(Indexer::default());
    ix.sds.set_secret(&st.config.secret_key);
    ix.reload(&st).await?;
    log_forwarding::spawn(st.clone(), ix.forwarder.clone());
    tokio::spawn(crate::sds::write_matches(st.clone(), ix.sds.clone()));
    let (st2, ix2) = (st.clone(), ix.clone());
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(10));
        loop {
            tick.tick().await;
            if let Err(e) = ix2.reload(&st2).await {
                tracing::warn!(error = %e, "reloading log indexes failed");
            }
        }
    });
    tokio::spawn(crate::log_metric_outbox::run(st.clone()));
    tokio::spawn(quota::run(st.clone()));
    if st.config.log_ingest_kafka {
        match st.config.kafka_brokers {
            Some(_) => crate::log_ingest::spawn(st.clone(), ix.clone()).await?,
            None => tracing::warn!("OC_LOG_INGEST=kafka without OC_KAFKA_BROKERS: logs aren't ingested (OC_LOG_INGEST=vector for an install without Kafka)"),
        }
    }
    let addr = st.config.logproc_addr.clone();
    let st_posture = st.clone();
    let profiles = Router::new()
        .route("/ingest/profiles", post(crate::routes::profiles::ingest))
        .route("/ingest/feature-flag-evaluations", post(crate::routes::feature_flags::ingest_evaluations))
        .route("/ingest/apm-telemetry", post(crate::routes::code_security::ingest_telemetry))
        .route("/ingest/sbom", post(crate::routes::cloud_security::ingest_sbom))
        .route("/ingest/code-scans", post(crate::routes::code_security::ingest_sarif))
        .route("/ingest/autoscaling-recommendation", post(crate::routes::kubernetes_recommender::ingest))
        .route("/ingest/connectors/push", get(crate::connectors::push::list))
        .route("/ingest/connectors/push/{id}/secrets", get(crate::connectors::push::secrets))
        .route("/metrics", get(internal_metrics))
        .with_state(st.clone());
    let app = Router::new()
        .route("/ingest/logs", post(ingest))
        .with_state((st, ix))
        .merge(profiles)
        .merge(crate::posture::internal_router(st_posture))
        .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024));
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(%addr, "log indexer listening");
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!(error = %e, "log indexer stopped");
        }
    });
    Ok(())
}

/// [`admit_batch`] without durable quota, for other modules' tests.
#[cfg(test)]
pub(crate) fn admit_for_tests<R: IndexRow>(ix: &Indexer, rows: Vec<R>) -> (Vec<u8>, usize, usize) {
    let mut reservations = Reservations::new(ix);
    let rules = ix.rules.read().unwrap().clone();
    let result = admit_batch(ix, rows, &Admissions::new(), &mut reservations, now_ms(), &rules);
    reservations.counts.clear();
    result
}

/// An indexer keeping every log of `orgs` in one `main` index, for other modules' tests.
#[cfg(test)]
pub(crate) fn test_indexer(orgs: &[&str]) -> Arc<Indexer> {
    let ix = Indexer::default();
    for org in orgs {
        ix.rules.write().unwrap().insert(org.to_string(), Arc::new(vec![IndexRule { name: "main".into(), terms: vec![], retention_days: 7, daily_quota: None, reset_hour: 0, exclusions: vec![] }]));
    }
    Arc::new(ix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_metrics::{Aggregation, PointValue};

    #[tokio::test]
    async fn insert_checks_response_body_and_waits_for_distributed_completion() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let Some((_, states)) = crate::test_support::replicas_with(1, |cfg| cfg.clickhouse_url = url.clone()).await else {
            return;
        };
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let handler_calls = calls.clone();
        let peers = Arc::new(Mutex::new(Vec::new()));
        let handler_peers = peers.clone();
        let task = tokio::spawn(async move {
            let app = Router::new().route(
                "/",
                post(move |axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>, axum::extract::Query(query): axum::extract::Query<HashMap<String, String>>| {
                    let calls = handler_calls.clone();
                    let peers = handler_peers.clone();
                    async move {
                        peers.lock().unwrap().push(peer);
                        assert_eq!(query["wait_end_of_query"], "1");
                        assert!(query["query"].contains("insert_distributed_sync = 1"));
                        if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                            "Code: 999. late insert failure"
                        } else {
                            ""
                        }
                    }
                }),
            );
            axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.unwrap();
        });
        assert!(insert_rows(&states[0], "oc.logs_dedup", vec![]).await.is_err(), "HTTP 200 alone is not delivery");
        assert!(insert_rows(&states[0], "oc.logs_dedup", vec![]).await.is_ok());
        let connections = peers.lock().unwrap();
        assert_eq!(connections[0], connections[1], "sequential storage writes reuse their TCP connection");
        drop(connections);
        task.abort();
    }

    #[tokio::test]
    async fn same_org_admission_can_finish_while_another_storage_write_is_waiting() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let Some((_, states)) = crate::test_support::replicas_with(1, |cfg| cfg.clickhouse_url = url.clone()).await else {
            return;
        };
        let st = states[0].clone();
        let org = crate::test_support::new_org(&st, "quota-interleaved-io").await;
        let ix = Arc::new(Indexer::default());
        ix.rules.write().unwrap().insert(org.clone(), Arc::new(vec![rule("main", "", Some(2), vec![])]));
        let arrived = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let delivered = Arc::new(Mutex::new(Vec::new()));
        let (handler_arrived, handler_release, handler_delivered) = (arrived.clone(), release.clone(), delivered.clone());
        let server = tokio::spawn(async move {
            let app = Router::new().route(
                "/",
                post(move |body: Bytes| {
                    let (arrived, release, delivered) = (handler_arrived.clone(), handler_release.clone(), handler_delivered.clone());
                    async move {
                        let row: Value = serde_json::from_slice(body.trim_ascii_end()).unwrap();
                        let id = row["id"].as_str().unwrap().to_owned();
                        if id.ends_with("000000000001") {
                            arrived.notify_one();
                            release.notified().await;
                        }
                        delivered.lock().unwrap().push(id);
                        ""
                    }
                }),
            );
            axum::serve(listener, app).await.unwrap();
        });
        let now = now_ms();
        let body = |n| {
            Bytes::from(format!(
                "{}\n",
                serde_json::json!({"org_id":org,"id":format!("00000000-0000-4000-8000-{n:012}"),
            "ts_ms":now,"timestamp":chrono::DateTime::from_timestamp_millis(now).unwrap().to_rfc3339(),"service":"order-service","status":"info","message":"interleaved storage"})
            ))
        };
        let (first_state, first_indexer, first_body) = (st.clone(), ix.clone(), body(1));
        let first = tokio::spawn(async move { ingest(State((first_state, first_indexer)), HeaderMap::new(), first_body).await });
        tokio::time::timeout(Duration::from_secs(5), arrived.notified()).await.unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), ingest(State((st.clone(), ix.clone())), HeaderMap::new(), body(2)))
                .await
                .unwrap(),
            StatusCode::OK
        );
        assert_eq!(ingest(State((st.clone(), ix.clone())), HeaderMap::new(), body(3)).await, StatusCode::OK);
        assert_eq!(
            delivered.lock().unwrap().len(),
            1,
            "the second write finishes while the first remains blocked; the third spends no extra slot"
        );
        let reserved: i64 = sqlx::query_scalar("SELECT sum(n)::bigint FROM log_quota_counters WHERE org_id = $1")
            .bind(&org)
            .fetch_one(&st.postgres)
            .await
            .unwrap();
        assert_eq!(reserved, 2);
        release.notify_one();
        assert_eq!(tokio::time::timeout(Duration::from_secs(5), first).await.unwrap().unwrap(), StatusCode::OK);
        assert_eq!(delivered.lock().unwrap().len(), 2);
        server.abort();
    }
    #[tokio::test]
    async fn coalesced_partial_writes_replay_without_spending_fresh_quota() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let Some((_, states)) = crate::test_support::replicas_with(1, |cfg| cfg.clickhouse_url = url.clone()).await else {
            return;
        };
        let st = states[0].clone();
        let org = crate::test_support::new_org(&st, "coalesced-replay").await;
        let ix = Arc::new(Indexer::default());
        let total = INDEX_WRITE_EVENTS * 2 + 1;
        ix.rules.write().unwrap().insert(org.clone(), Arc::new(vec![rule("main", "", Some(total as u64), vec![])]));
        let writes = Arc::new(Mutex::new(Vec::new()));
        let delivered = Arc::new(Mutex::new(std::collections::HashSet::new()));
        let (handler_writes, handler_delivered) = (writes.clone(), delivered.clone());
        let server = tokio::spawn(async move {
            let app = Router::new().route(
                "/",
                post(move |body: Bytes| {
                    let (writes, delivered) = (handler_writes.clone(), handler_delivered.clone());
                    async move {
                        let rows: Vec<Value> = body.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
                        let mut writes = writes.lock().unwrap();
                        writes.push(rows.len());
                        if writes.len() == 2 {
                            return StatusCode::SERVICE_UNAVAILABLE;
                        }
                        for row in rows {
                            delivered.lock().unwrap().insert(row["id"].as_str().unwrap().to_owned());
                        }
                        StatusCode::OK
                    }
                }),
            ).layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024));
            axum::serve(listener, app).await.unwrap();
        });
        let now = now_ms();
        let body = Bytes::from(
            (1..=total)
                .map(|n| {
                    let mut row: Value = serde_json::from_str(&line(&org, &format!("00000000-0000-4000-8000-{n:012}"), "order-service", "info")).unwrap();
                    row["ts_ms"] = now.into();
                    row["timestamp"] = chrono::DateTime::from_timestamp_millis(now).unwrap().to_rfc3339().into();
                    format!("{row}\n")
                })
                .collect::<String>(),
        );
        assert_eq!(ingest(State((st.clone(), ix.clone())), HeaderMap::new(), body.clone()).await, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(delivered.lock().unwrap().len(), INDEX_WRITE_EVENTS);
        let reserved: i64 = sqlx::query_scalar("SELECT sum(n)::bigint FROM log_quota_counters WHERE org_id = $1")
            .bind(&org)
            .fetch_one(&st.postgres)
            .await
            .unwrap();
        assert_eq!(reserved, total as i64, "even the undelivered prefix retains its durable reservation");
        assert_eq!(ingest(State((st.clone(), ix.clone())), HeaderMap::new(), body).await, StatusCode::OK);
        assert_eq!(*writes.lock().unwrap(), vec![INDEX_WRITE_EVENTS, INDEX_WRITE_EVENTS, INDEX_WRITE_EVENTS, INDEX_WRITE_EVENTS, 1]);
        assert_eq!(delivered.lock().unwrap().len(), total);
        let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM log_quota_admissions WHERE org_id = $1")
            .bind(&org)
            .fetch_one(&st.postgres)
            .await
            .unwrap();
        assert_eq!(receipts, total as i64);
        assert_eq!(ix.counters.lock().unwrap()[&(org, "main".into())].n, total as u64);
        server.abort();
    }

    #[tokio::test]
    async fn indexed_write_buffer_flushes_on_bytes_and_delivers_oversized_chunks_directly() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let Some((_, states)) = crate::test_support::replicas_with(1, |cfg| cfg.clickhouse_url = url.clone()).await else {
            return;
        };
        let sizes = Arc::new(Mutex::new(Vec::new()));
        let handler_sizes = sizes.clone();
        let server = tokio::spawn(async move {
            let app = Router::new()
                .route(
                    "/",
                    post(move |body: Bytes| {
                        handler_sizes.lock().unwrap().push(body.len());
                        async { "" }
                    }),
                )
                .layer(axum::extract::DefaultBodyLimit::max(4 * INDEX_WRITE_BYTES));
            axum::serve(listener, app).await.unwrap();
        });
        let mut pending = PendingRows::default();
        let size = INDEX_WRITE_BYTES / 2 + 1;
        pending.push(&states[0], vec![b'x'; size], 1).await.unwrap();
        assert!(sizes.lock().unwrap().is_empty());
        pending.push(&states[0], vec![b'x'; size], 1).await.unwrap();
        assert_eq!(pending.bytes.len(), size);
        pending.push(&states[0], vec![b'x'; INDEX_WRITE_BYTES + 1], 1).await.unwrap();
        assert!(pending.bytes.is_empty());
        pending.flush(&states[0]).await.unwrap();
        assert_eq!(*sizes.lock().unwrap(), vec![size, size, INDEX_WRITE_BYTES + 1]);
        server.abort();
    }
    fn indexer(rules: Vec<IndexRule>) -> Indexer {
        let ix = Indexer::default();
        ix.rules.write().unwrap().insert("acme".into(), Arc::new(rules));
        ix
    }

    fn rule(name: &str, filter: &str, quota: Option<u64>, exclusions: Vec<Exclusion>) -> IndexRule {
        IndexRule { name: name.into(), terms: parse_query(filter), retention_days: 7, daily_quota: quota, reset_hour: 0, exclusions }
    }

    fn line(org: &str, id: &str, service: &str, status: &str) -> String {
        format!("{{\"org_id\":\"{org}\",\"id\":\"{id}\",\"service\":\"{service}\",\"status\":\"{status}\",\"message\":\"m\",\"tags\":{{\"env\":\"prod\"}},\"attr\":{{}}}}\n")
    }

    #[test]
    fn internal_requests_need_the_token_when_one_is_set() {
        let mut h = HeaderMap::new();
        assert!(internal_authorized(None, &h));
        assert!(!internal_authorized(Some("s3cret"), &h));
        h.insert("authorization", "Bearer wrong".parse().unwrap());
        assert!(!internal_authorized(Some("s3cret"), &h));
        h.insert("authorization", "Bearer s3cret".parse().unwrap());
        assert!(internal_authorized(Some("s3cret"), &h));
    }

    #[test]
    fn first_matching_index_wins_and_unmatched_logs_are_not_indexed() {
        let ix = indexer(vec![rule("errors", "status:error", None, vec![]), rule("prod", "env:prod -service:noisy", None, vec![])]);
        let body = [line("acme", "1", "api", "error"), line("acme", "2", "api", "info"), line("acme", "3", "noisy", "info"), line("other", "4", "api", "error")].concat();
        let (out, seen, kept) = route_batch(&ix, body.as_bytes());
        assert_eq!((seen, kept), (4, 2));
        let rows: Vec<Value> = out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
        assert_eq!(rows[0]["index_name"], "errors");
        assert_eq!(rows[1]["index_name"], "prod");
        assert_eq!(rows[0]["retention_days"], 7);
    }

    #[test]
    fn daily_quota_caps_an_index() {
        let ix = indexer(vec![rule("main", "", Some(2), vec![])]);
        let body = (0..5).map(|i| line("acme", &i.to_string(), "api", "info")).collect::<String>();
        assert_eq!(route_batch(&ix, body.as_bytes()).2, 2);
    }

    #[test]
    fn failed_or_cancelled_admission_releases_quota_and_duplicates_spend_one_slot() {
        let ix = indexer(vec![rule("main", "", Some(2), vec![])]);
        let rules = ix.rules.read().unwrap().clone();
        let body = [
            line("acme", "1", "api", "info"),
            line("acme", "1", "api", "info"),
            line("acme", "2", "api", "info"),
            line("acme", "3", "api", "info"),
        ]
        .concat();
        {
            let mut reservations = Reservations::new(&ix);
            let (_, _, kept) = admit_batch(&ix, prepare_batch(&ix, body.as_bytes(), 1), &Admissions::new(), &mut reservations, 1, &rules);
            assert_eq!(kept, 3, "two identities, including both copies of the first");
            assert_eq!(ix.counters.lock().unwrap()[&("acme".into(), "main".into())].n, 2);
            // Dropping the request future on cancellation follows the same rollback path.
        }
        assert_eq!(ix.counters.lock().unwrap()[&("acme".into(), "main".into())].n, 0);
        assert_eq!(route_batch(&ix, body.as_bytes()).2, 3, "the retry can still fill the quota");
        assert_eq!(route_batch(&ix, line("acme", "4", "api", "info").as_bytes()).2, 0);
    }

    #[test]
    fn rollback_does_not_subtract_from_a_new_quota_day() {
        let ix = indexer(vec![rule("main", "", Some(1), vec![])]);
        let rules = ix.rules.read().unwrap().clone();
        let mut old = Reservations::new(&ix);
        admit_batch(&ix, prepare_batch(&ix, line("acme", "1", "api", "info").as_bytes(), 1), &Admissions::new(), &mut old, 1, &rules);
        let mut new = Reservations::new(&ix);
        admit_batch(
            &ix,
            prepare_batch(&ix, line("acme", "2", "api", "info").as_bytes(), DAY_MS + 1),
            &Admissions::new(),
            &mut new,
            DAY_MS + 1,
            &rules,
        );
        drop(old);
        assert_eq!(ix.counters.lock().unwrap()[&("acme".into(), "main".into())].n, 1);
    }

    #[tokio::test]
    async fn failed_and_cancelled_storage_requests_preserve_durable_quota_for_retry() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let Some((_, states)) = crate::test_support::replicas_with(1, |cfg| cfg.clickhouse_url = url.clone()).await else {
            return;
        };
        let st = states[0].clone();
        let org = crate::test_support::new_org(&st, "quota-failure").await;
        let ix = Arc::new(Indexer::default());
        ix.rules.write().unwrap().insert(org.clone(), Arc::new(vec![rule("main", "", Some(1), vec![])]));
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let arrived = Arc::new(tokio::sync::Notify::new());
        let handler_calls = calls.clone();
        let handler_arrived = arrived.clone();
        let server = tokio::spawn(async move {
            let app = Router::new().route(
                "/",
                post(move || {
                    let calls = handler_calls.clone();
                    let arrived = handler_arrived.clone();
                    async move {
                        if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0 {
                            arrived.notify_one();
                            std::future::pending::<()>().await;
                        }
                        StatusCode::SERVICE_UNAVAILABLE
                    }
                }),
            );
            axum::serve(listener, app).await.unwrap();
        });
        let now = now_ms();
        let ev = serde_json::json!({"org_id": org, "id": "00000000-0000-4000-8000-000000000001", "ts_ms": now,
            "timestamp": chrono::DateTime::from_timestamp_millis(now).unwrap().to_rfc3339(), "service": "api-gateway", "message": "retry"});
        let body = Bytes::from(format!("{ev}\n"));
        assert_eq!(ingest(State((st.clone(), ix.clone())), HeaderMap::new(), body.clone()).await, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(ix.counters.lock().unwrap()[&(org.clone(), "main".into())].n, 1);
        let pending_ix = ix.clone();
        let request = tokio::spawn(async move { ingest(State((st, pending_ix)), HeaderMap::new(), body).await });
        tokio::time::timeout(Duration::from_secs(5), arrived.notified()).await.unwrap();
        assert_eq!(ix.counters.lock().unwrap()[&(org.clone(), "main".into())].n, 1);
        request.abort();
        assert!(request.await.unwrap_err().is_cancelled());
        assert_eq!(ix.counters.lock().unwrap()[&(org, "main".into())].n, 1, "cancellation must not free a slot that another replica could reuse");
        server.abort();
    }

    #[tokio::test]
    async fn persisted_admissions_survive_restart_and_replay_at_full_quota() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "quota-replay").await;
        let other = crate::test_support::new_org(st, "quota-other").await;
        let make_indexer = || {
            let ix = Indexer::default();
            for org in [&org, &other] {
                ix.rules.write().unwrap().insert(org.clone(), Arc::new(vec![rule("main", "", Some(2), vec![])]));
            }
            Arc::new(ix)
        };
        let ids: Vec<String> = (1..=3).map(|n| format!("00000000-0000-4000-8000-{n:012}")).collect();
        let now = now_ms();
        let row = |org: &str, id: &str| {
            let mut ev: Value = serde_json::from_str(&line(org, id, "api-gateway", "error")).unwrap();
            ev["ts_ms"] = now.into();
            ev["timestamp"] = chrono::DateTime::from_timestamp_millis(now).unwrap().to_rfc3339().into();
            format!("{ev}\n")
        };
        let first = [row(&org, &ids[0]), row(&org, &ids[1])].concat();
        assert_eq!(ingest(State((st.clone(), make_indexer())), HeaderMap::new(), Bytes::from(first.clone())).await, StatusCode::OK);
        // A new process loads shared counters and receipts when admitting its first request.
        let restarted = make_indexer();
        let retry = [row(&org, &ids[1]), row(&org, &ids[2]), row(&org, &ids[0])].concat();
        assert_eq!(ingest(State((st.clone(), restarted.clone())), HeaderMap::new(), Bytes::from(retry)).await, StatusCode::OK);
        assert_eq!(restarted.counters.lock().unwrap()[&(org.clone(), "main".into())].n, 2, "replay spends no fresh slots");
        let prepared = prepare_batch(&restarted, first.as_bytes(), now);
        let references: Vec<_> = prepared.iter().collect();
        let admissions = persisted_admissions(st, &references).await.unwrap();
        assert_eq!(admissions.len(), 2);
        assert_eq!(admissions[&(org.clone(), ids[0].clone())], ("main".into(), 7));
        assert_eq!(st.clickhouse.query("SELECT count() FROM logs_read WHERE org_id = ?").bind(&org).fetch_one::<u64>().await.unwrap(), 2);
        let other_row = row(&other, &ids[0]);
        assert_eq!(ingest(State((st.clone(), restarted.clone())), HeaderMap::new(), Bytes::from(other_row)).await, StatusCode::OK);
        assert_eq!(
            restarted.counters.lock().unwrap()[&(other.clone(), "main".into())].n,
            1,
            "same ID in another org is a separate admission"
        );
    }

    #[test]
    fn exclusion_filters_sample_matching_logs() {
        let ix = indexer(vec![rule("main", "", None, vec![Exclusion { terms: parse_query("status:info"), rate: 100.0 }])]);
        let body = [line("acme", "1", "api", "info"), line("acme", "2", "api", "error")].concat();
        assert_eq!(route_batch(&ix, body.as_bytes()).2, 1);
        let half = indexer(vec![rule("main", "", None, vec![Exclusion { terms: parse_query(""), rate: 50.0 }])]);
        let body = (0..2000).map(|i| line("acme", &format!("id-{i}"), "api", "info")).collect::<String>();
        let kept = route_batch(&half, body.as_bytes()).2;
        assert!((800..1200).contains(&kept), "about half kept, got {kept}");
    }

    #[test]
    fn pipelines_run_before_index_routing() {
        let ix = indexer(vec![rule("server-errors", "@http.status_code:5* status:error", None, vec![]), rule("main", "", None, vec![])]);
        let processors = serde_json::json!([
            {"type": "grok-parser", "grok": {"matchRules": "access %{word:http.method} %{notSpace:http.url} %{integer:http.status_code}"}},
            {"type": "category-processor", "target": "level", "categories": [{"filter": {"query": "@http.status_code:[500 TO 599]"}, "name": "error"}]},
            {"type": "status-remapper", "sources": ["level"]}
        ]);
        let (p, errors) = Pipeline::compile("access logs", "service:api", processors.as_array().unwrap());
        assert!(errors.is_empty());
        ix.pipelines.write().unwrap().insert("acme".into(), Arc::new(vec![p]));
        let access = |id: &str, msg: &str| format!("{{\"org_id\":\"acme\",\"id\":\"{id}\",\"service\":\"api\",\"status\":\"info\",\"message\":\"{msg}\",\"tags\":{{}},\"attr\":{{}},\"attributes\":\"{{}}\"}}\n");
        let body = [access("1", "GET /cart 503"), access("2", "GET /cart 200"), line("other", "3", "api", "info")].concat();
        let (out, seen, kept) = route_batch(&ix, body.as_bytes());
        assert_eq!((seen, kept), (3, 2), "the other org has no index");
        let rows: Vec<Value> = out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
        assert_eq!((rows[0]["index_name"].as_str(), rows[0]["status"].as_str()), (Some("server-errors"), Some("error")));
        assert_eq!(rows[0]["attr"]["http.url"], "/cart");
        assert_eq!(serde_json::from_str::<Value>(rows[0]["attributes"].as_str().unwrap()).unwrap()["http"]["status_code"], 503);
        assert_eq!((rows[1]["index_name"].as_str(), rows[1]["status"].as_str()), (Some("main"), Some("info")));
    }

    /// The Datadog Agent sends `kube_cluster_name` and its other host tags with the host's metadata, not with its
    /// logs: as Datadog does, the logs of a host get them (their own tags win), before pipelines and routing.
    #[test]
    fn logs_get_their_hosts_tags_without_losing_their_own() {
        let ix = indexer(vec![rule("prod", "kube_cluster_name:aks-prod", None, vec![]), rule("main", "", None, vec![])]);
        ix.set_host_tags(vec![("acme".into(), "node-1-aks-prod".into(), vec!["kube_cluster_name:aks-prod".into(), "env:shared".into(), "no-value".into()])]);
        let log = |id: &str, host: &str| format!("{{\"org_id\":\"acme\",\"id\":\"{id}\",\"service\":\"api\",\"host\":\"{host}\",\"status\":\"info\",\"message\":\"m\",\"tags\":{{\"env\":\"beacon\"}},\"attr\":{{}},\"attributes\":\"{{}}\"}}\n");
        let body = [log("1", "node-1-aks-prod"), log("2", "laptop")].concat();
        let (out, _, kept) = route_batch(&ix, body.as_bytes());
        assert_eq!(kept, 2);
        let rows: Vec<Value> = out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
        assert_eq!((rows[0]["index_name"].as_str(), &rows[0]["tags"]), (Some("prod"), &serde_json::json!({"kube_cluster_name": "aks-prod", "env": "beacon"})));
        assert_eq!((rows[1]["index_name"].as_str(), &rows[1]["tags"]), (Some("main"), &serde_json::json!({"env": "beacon"})));

        let fields = serde_json::json!({"source_type": "kafka", "_oc_kafka_headers": {"x-oc-org": "acme"}, "message": "m", "hostname": "node-1-aks-prod", "ddtags": "env:beacon"});
        let now = chrono::Utc::now();
        let mut typed = vec![crate::log_normalize::normalize(crate::log_normalize::LogEvent { fields: fields.as_object().unwrap().clone(), timestamp: Some(now) }, now).unwrap()];
        prepare_normalized(&ix, &mut typed, now.timestamp_millis());
        assert_eq!((typed[0].tags.get("kube_cluster_name").map(String::as_str), typed[0].tags.get("env").map(String::as_str)), (Some("aks-prod"), Some("beacon")));
    }

    #[test]
    fn generated_metrics_see_processed_logs_including_excluded_ones() {
        let ix = indexer(vec![rule("main", "", None, vec![Exclusion { terms: parse_query("status:info"), rate: 100.0 }])]);
        let (p, errors) = Pipeline::compile("teams", "service:api", serde_json::json!([{"type": "string-builder-processor", "template": "checkout", "target": "team"}]).as_array().unwrap());
        assert!(errors.is_empty());
        ix.pipelines.write().unwrap().insert("acme".into(), Arc::new(vec![p]));
        let group_by = [("status".to_string(), "status".to_string()), ("@team".to_string(), "team".to_string())];
        let definitions = vec![Definition::new("logs.api", "service:api", Aggregation::Count, &group_by)];
        ix.log_metrics.write().unwrap().insert("acme".into(), Arc::new(OrgMetrics { definitions, retention: Retention::default() }));
        let body = [line("acme", "1", "api", "info"), line("acme", "2", "api", "error"), line("acme", "3", "web", "error"), line("other", "4", "api", "error")].concat();
        let (_, seen, kept) = route_batch(&ix, body.as_bytes());
        assert_eq!((seen, kept), (4, 2), "the info log is excluded from the index");
        let (points, _) = ix.metric_buckets.lock().unwrap().drain();
        let mut got: Vec<_> = points.iter().map(|p| (p.org.as_str(), p.tags.clone(), p.value.clone())).collect();
        got.sort_by(|a, b| a.1.cmp(&b.1));
        let tags = |status: &str| vec![("status".to_string(), status.to_string()), ("team".to_string(), "checkout".to_string())];
        assert_eq!(got, vec![("acme", tags("error"), PointValue::Count(1)), ("acme", tags("info"), PointValue::Count(1))]);
    }

    #[test]
    fn standard_attributes_are_remapped_before_routing_and_generated_metrics() {
        let ix = indexer(vec![rule("server-errors", "@http.status_code:5*", None, vec![]), rule("main", "", None, vec![])]);
        let definitions = vec![Definition::new("logs.api.codes", "", Aggregation::Count, &[("@http.status_code".to_string(), "code".to_string())])];
        ix.log_metrics.write().unwrap().insert("acme".into(), Arc::new(OrgMetrics { definitions, retention: Retention::default() }));
        let access = |id: &str, attrs: &str| {
            let attr: Value = serde_json::from_str(attrs).unwrap();
            let flat: serde_json::Map<String, Value> = crate::pipelines::log::flatten(attr.as_object().unwrap()).into_iter().map(|(k, v)| (k, Value::from(v))).collect();
            format!(
                "{}\n",
                serde_json::json!({"org_id": "acme", "id": id, "service": "api", "status": "info", "message": "m", "tags": {}, "attr": flat, "attributes": attrs})
            )
        };
        // The defaults apply to an org that changed nothing; an existing standard value stays.
        let body = [access("1", r#"{"status_code":"503"}"#), access("2", r#"{"http":{"status_code":200},"status_code":"503"}"#), access("3", r#"{"team":"checkout"}"#)].concat();
        let (out, seen, kept) = route_batch(&ix, body.as_bytes());
        assert_eq!((seen, kept), (3, 3));
        let rows: Vec<Value> = out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
        assert_eq!((rows[0]["index_name"].as_str(), rows[0]["attr"]["http.status_code"].as_str(), rows[0]["attr"]["status_code"].as_str()), (Some("server-errors"), Some("503"), Some("503")));
        assert_eq!(serde_json::from_str::<Value>(rows[0]["attributes"].as_str().unwrap()).unwrap()["http"]["status_code"], 503, "cast to the integer type");
        assert_eq!((rows[1]["index_name"].as_str(), rows[1]["attr"]["http.status_code"].as_str()), (Some("main"), Some("200")));
        assert_eq!(rows[2]["attributes"], r#"{"team":"checkout"}"#, "a log without aliases isn't rewritten");
        let (points, _) = ix.metric_buckets.lock().unwrap().drain();
        let mut codes: Vec<_> = points.iter().map(|p| p.tags.clone()).collect();
        codes.sort();
        assert!(codes.contains(&vec![("code".to_string(), "503".to_string())]), "generated metrics see the standard attribute: {codes:?}");
        // An org's own list replaces the defaults.
        let own = crate::standard_attributes::merge(&[crate::standard_attributes::Override { path: "http.status_code".into(), definition: None }]);
        ix.standard.write().unwrap().insert("acme".into(), Arc::new(Remapper::compile(&own)));
        let (out, _, _) = route_batch(&ix, access("4", r#"{"status_code":"503"}"#).as_bytes());
        let row: Value = serde_json::from_slice(out.trim_ascii_end()).unwrap();
        assert_eq!((row["index_name"].as_str(), row["attr"].get("http.status_code")), (Some("main"), None));
    }

    #[test]
    fn quota_days_start_at_the_reset_hour() {
        let r = IndexRule { reset_hour: 14, ..rule("main", "", Some(1), vec![]) };
        // 2026-10-25T13:00Z belongs to the day that started 2026-10-24T14:00Z.
        assert_eq!(r.day_start(1_792_933_200_000), 1_792_850_400_000);
    }

    #[tokio::test]
    async fn chunked_metric_delivery_reuses_admissions_without_spending_quota_twice() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let Some((_, states)) = crate::test_support::replicas_with(1, |cfg| cfg.clickhouse_url = url.clone()).await else {
            return;
        };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "metric-chunks").await;
        let ix = Arc::new(Indexer::default());
        ix.rules.write().unwrap().insert(org.clone(), Arc::new(vec![rule("main", "", Some(3), vec![])]));
        ix.log_metrics.write().unwrap().insert(
            org.clone(),
            Arc::new(OrgMetrics {
                definitions: vec![Definition::new("logs.requests", "", Aggregation::Count, &[])],
                retention: Retention::default(),
            }),
        );
        let writes = Arc::new(Mutex::new(Vec::new()));
        let captured = writes.clone();
        let server = tokio::spawn(async move {
            let app = Router::new().route(
                "/",
                post(move |body: Bytes| {
                    let captured = captured.clone();
                    async move {
                        captured.lock().unwrap().push(body.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count());
                        ""
                    }
                }),
            );
            axum::serve(listener, app).await.unwrap();
        });
        let now = now_ms();
        let event = |n: usize| {
            let mut ev: Value = serde_json::from_str(&line(&org, &format!("00000000-0000-4000-8000-{n:012}"), "order-service", "info")).unwrap();
            ev["ts_ms"] = now.into();
            format!("{ev}\n")
        };
        let mut body = (1..=513).map(event).collect::<String>();
        body.push_str(&event(1));
        assert_eq!(ingest(State((st.clone(), ix.clone())), HeaderMap::new(), Bytes::from(body)).await, StatusCode::OK);
        assert_eq!(*writes.lock().unwrap(), vec![4], "indexed writes coalesce while the later chunk still reuses a previously admitted identity at full quota");
        assert_eq!(ix.counters.lock().unwrap()[&(org.clone(), "main".into())].n, 3);
        let batches: i64 = sqlx::query_scalar("SELECT count(*) FROM log_metric_outbox WHERE org_id = $1")
            .bind(&org)
            .fetch_one(&st.postgres)
            .await
            .unwrap();
        assert_eq!(batches, 2, "contributions are durably spooled in bounded chunks");
        server.abort();
    }

    #[tokio::test]
    async fn unindexed_logs_require_durable_metric_exports_and_backpressure_when_full() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "metric-spool-ingest").await;
        let ix = Arc::new(Indexer::default());
        ix.log_metrics.write().unwrap().insert(
            org.clone(),
            Arc::new(OrgMetrics {
                definitions: vec![Definition::new("logs.all", "", Aggregation::Count, &[])],
                retention: Retention::default(),
            }),
        );
        let body = Bytes::from(line(&org, "00000000-0000-4000-8000-000000000001", "storefront-api", "info"));
        assert_eq!(ingest(State((st.clone(), ix.clone())), HeaderMap::new(), body.clone()).await, StatusCode::OK);
        let pending: Vec<u8> = sqlx::query_scalar("SELECT sums FROM log_metric_outbox WHERE org_id = $1")
            .bind(&org)
            .fetch_one(&st.postgres)
            .await
            .unwrap();
        assert!(String::from_utf8(pending).unwrap().contains("logs.all"), "unindexed logs are durably counted before acknowledgement");
        sqlx::query("INSERT INTO log_metric_outbox (org_id, sums, histograms) SELECT $1, 'x'::bytea, ''::bytea FROM generate_series(1, 4095)")
            .bind(&org)
            .execute(&st.postgres)
            .await
            .unwrap();
        assert_eq!(ingest(State((st.clone(), ix)), HeaderMap::new(), body).await, StatusCode::SERVICE_UNAVAILABLE);
        let batches: i64 = sqlx::query_scalar("SELECT count(*) FROM log_metric_outbox WHERE org_id = $1")
            .bind(&org)
            .fetch_one(&st.postgres)
            .await
            .unwrap();
        assert_eq!(batches, 4096, "full queues leave new delivery with Kafka instead of growing without bound");
    }
}
