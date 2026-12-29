//! Code Security: vulnerable libraries (SCA), code and secret findings of static scans (SAST,
//! Secrets, IaC) and the code vulnerabilities tracers detect at runtime (IAST).
//!
//! Data comes from Datadog's own senders, unchanged ([`super::code_security_model`] parses them):
//! - Libraries a service loads: the tracers' instrumentation telemetry (`app-dependencies-loaded`),
//!   which the Agent forwards to the intake's `/api/v2/apmtelemetry`; the intake passes it to
//!   [`ingest_telemetry`] (Postgres `cs_libraries`, source `runtime`).
//! - Libraries a repository declares: `datadog-ci sbom upload` ([`upload_sbom`], Datadog's
//!   `/api/v2/static-analysis-sca/dependencies`, application key), source `static`.
//! - Static findings: `datadog-ci sarif upload` (any SARIF 2.1.0 report: Datadog's static analyzer,
//!   Semgrep, Checkov, Gitleaks, …) to the intake's `/api/v2/cicodescan`, passed to [`ingest_sarif`]
//!   (`cs_findings`, `cs_rules`). A scan of a pull request records the findings it would introduce.
//! - IAST: the vulnerabilities tracers attach to spans (`_dd.iast.json`), read from `otel.otel_traces`.
//!
//! Libraries are matched against public advisories (`cs_advisories`): the OSV.dev records of every
//! package some org uses, looked up by [`run_osv_sync`] (`OC_OSV_URL`, off without internet), and
//! in demo mode the demo's own fictional advisories ([`seed_demo`]).
//!
//! Tenancy: org data is filtered on `org_id` (Postgres) and `OrgId = {oc_org:String}` (ClickHouse,
//! through `AppState::ch(org)`). Advisories are public reference data with no org.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Read;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use futures::{FutureExt as _, StreamExt as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;

use super::code_security_model::{self as model, AdvisoryRef, AffectedRange, IastVulnerability, Library, ScanContext};
use super::datadog_api::{DdAuth, DdError};
use super::logs::TimeRange;
use crate::auth::Writer;
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, OrgId};

const DAY_MS: i64 = 86_400_000;
/// How long a package's OSV lookup stays fresh.
const OSV_REFRESH_HOURS: i32 = 12;
const OSV_BATCH: usize = 500;
/// Advisories fetched at once: OSV takes about half a second for each.
const OSV_FETCHES: usize = 8;
const MAX_PAGE: usize = 200;

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The org of a request from the intake's internal listener (checked like the other `/ingest/*`).
pub(crate) fn internal_org(st: &AppState, headers: &HeaderMap) -> Result<String, StatusCode> {
    if let Some(token) = &st.config.internal_token {
        let ok = headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) == Some(token.as_str());
        if !ok {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    headers.get("x-oc-org").and_then(|v| v.to_str().ok()).filter(|o| !o.is_empty()).map(str::to_string).ok_or(StatusCode::BAD_REQUEST)
}

pub(crate) fn gunzip_if(headers: &HeaderMap, body: &[u8]) -> Option<Vec<u8>> {
    let gz = headers.get("content-encoding").and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("gzip")) || body.starts_with(&[0x1f, 0x8b]);
    if !gz {
        return Some(body.to_vec());
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(body).take(64 * 1024 * 1024).read_to_end(&mut out).ok()?;
    Some(out)
}

// ================================================================ storage

/// Upserts libraries; `replace` first drops the source's previous libraries of the same service
/// (runtime) or repository (static), so an upload is the current inventory.
async fn store_libraries(st: &AppState, org: &str, source: &str, ctx: &ScanContext, language: &str, libs: &[Library], replace: bool) -> Result<(), ApiError> {
    let mut tx = st.postgres.begin().await?;
    if replace {
        if source == "static" {
            sqlx::query("DELETE FROM cs_libraries WHERE org_id = $1 AND source = 'static' AND repository = $2").bind(org).bind(&ctx.repository).execute(&mut *tx).await?;
        } else {
            sqlx::query("DELETE FROM cs_libraries WHERE org_id = $1 AND source = 'runtime' AND service = $2 AND env = $3 AND last_seen < now() - interval '1 day'")
                .bind(org)
                .bind(&ctx.service)
                .bind(&ctx.env)
                .execute(&mut *tx)
                .await?;
        }
    }
    for l in libs {
        let lang = if language.is_empty() { model::language_of_ecosystem(&l.ecosystem) } else { language };
        sqlx::query(
            "INSERT INTO cs_libraries (org_id, source, ecosystem, name, version, service, env, repository, language, branch, commit_sha, file, direct, dev, licenses) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
             ON CONFLICT (org_id, source, ecosystem, name, version, service, env, repository) DO UPDATE SET last_seen = now(), branch = EXCLUDED.branch, \
             commit_sha = EXCLUDED.commit_sha, file = CASE WHEN EXCLUDED.file = '' THEN cs_libraries.file ELSE EXCLUDED.file END, \
             direct = COALESCE(EXCLUDED.direct, cs_libraries.direct), dev = EXCLUDED.dev, licenses = EXCLUDED.licenses",
        )
        .bind(org)
        .bind(source)
        .bind(&l.ecosystem)
        .bind(&l.name)
        .bind(&l.version)
        .bind(&ctx.service)
        .bind(&ctx.env)
        .bind(&ctx.repository)
        .bind(lang)
        .bind(&ctx.branch)
        .bind(&ctx.commit_sha)
        .bind(&l.file)
        .bind(l.direct)
        .bind(l.dev)
        .bind(&l.licenses)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn store_scan(st: &AppState, org: &str, id: &str, kind: &str, tool: &str, ctx: &ScanContext, results: usize) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO cs_scans (org_id, id, kind, tool, repository, branch, commit_sha, pr_number, base_branch, service, env, results) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) ON CONFLICT (org_id, id) DO NOTHING",
    )
    .bind(org)
    .bind(id)
    .bind(kind)
    .bind(tool)
    .bind(&ctx.repository)
    .bind(&ctx.branch)
    .bind(&ctx.commit_sha)
    .bind(&ctx.pr_number)
    .bind(&ctx.base_branch)
    .bind(&ctx.service)
    .bind(&ctx.env)
    .bind(results as i32)
    .execute(&st.postgres)
    .await?;
    Ok(())
}

/// Stores a SARIF report's rules and findings. A branch scan updates the repository's findings and
/// resolves those of its tools it no longer reports; a pull request scan only records the findings
/// the change would introduce.
pub async fn store_sarif(st: &AppState, org: &str, ctx: &ScanContext, report: &Value) -> Result<usize, ApiError> {
    let (rules, findings) = model::parse_sarif(report, &ctx.repository);
    let scan_id = crate::auth::crypto::random_token("scan_");
    let tools: BTreeSet<String> = rules.iter().map(|r| r.tool.clone()).chain(findings.iter().map(|f| f.tool.clone())).collect();
    let mut tx = st.postgres.begin().await?;
    for r in &rules {
        sqlx::query(
            "INSERT INTO cs_rules (org_id, kind, tool, rule_id, name, description, severity, cwes, help_uri, language) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (org_id, tool, rule_id) DO UPDATE SET kind = EXCLUDED.kind, name = EXCLUDED.name, description = EXCLUDED.description, severity = EXCLUDED.severity, \
             cwes = EXCLUDED.cwes, help_uri = EXCLUDED.help_uri, language = EXCLUDED.language",
        )
        .bind(org)
        .bind(r.kind)
        .bind(&r.tool)
        .bind(&r.rule_id)
        .bind(&r.name)
        .bind(&r.description)
        .bind(&r.severity)
        .bind(&r.cwes)
        .bind(&r.help_uri)
        .bind(&r.language)
        .execute(&mut *tx)
        .await?;
    }
    let pr = !ctx.pr_number.is_empty();
    for f in &findings {
        // A pull request's finding is its own row (id + PR), so it never touches the branch's.
        let id = if pr { format!("{}-pr{}", f.id, ctx.pr_number) } else { f.id.clone() };
        if pr {
            let known: Option<(String,)> = sqlx::query_as("SELECT id FROM cs_findings WHERE org_id = $1 AND id = $2 AND resolved_at IS NULL").bind(org).bind(&f.id).fetch_optional(&mut *tx).await?;
            if known.is_some() {
                continue;
            }
        }
        sqlx::query(
            "INSERT INTO cs_findings (org_id, id, kind, tool, rule_id, severity, message, repository, branch, commit_sha, file, line, snippet, pr_number, scan_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
             ON CONFLICT (org_id, id) DO UPDATE SET severity = EXCLUDED.severity, message = EXCLUDED.message, branch = EXCLUDED.branch, commit_sha = EXCLUDED.commit_sha, \
             line = EXCLUDED.line, snippet = EXCLUDED.snippet, scan_id = EXCLUDED.scan_id, last_seen = now(), resolved_at = NULL",
        )
        .bind(org)
        .bind(&id)
        .bind(f.kind)
        .bind(&f.tool)
        .bind(&f.rule_id)
        .bind(&f.severity)
        .bind(&f.message)
        .bind(&ctx.repository)
        .bind(&ctx.branch)
        .bind(&ctx.commit_sha)
        .bind(&f.file)
        .bind(f.line)
        .bind(&f.snippet)
        .bind(&ctx.pr_number)
        .bind(&scan_id)
        .execute(&mut *tx)
        .await?;
    }
    if !pr {
        let tools: Vec<String> = tools.iter().cloned().collect();
        sqlx::query("UPDATE cs_findings SET resolved_at = now() WHERE org_id = $1 AND repository = $2 AND pr_number = '' AND source = 'upload' AND tool = ANY($3) AND scan_id <> $4 AND resolved_at IS NULL")
            .bind(org)
            .bind(&ctx.repository)
            .bind(&tools)
            .bind(&scan_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    store_scan(st, org, &scan_id, "sarif", &tools.into_iter().collect::<Vec<_>>().join(", "), ctx, findings.len()).await?;
    Ok(findings.len())
}

// ================================================================ ingestion

/// Intake → server: a tracer's instrumentation telemetry message (JSON, maybe gzip).
pub async fn ingest_telemetry(State(st): State<AppState>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let org = match internal_org(&st, &headers) {
        Ok(o) => o,
        Err(s) => return s,
    };
    let Some(raw) = gunzip_if(&headers, &body) else { return StatusCode::BAD_REQUEST };
    let Ok(v) = serde_json::from_slice::<Value>(&raw) else { return StatusCode::BAD_REQUEST };
    let Some((app, libs)) = model::parse_telemetry(&v) else { return StatusCode::ACCEPTED };
    if app.service.is_empty() {
        return StatusCode::ACCEPTED;
    }
    let ctx = ScanContext { service: app.service, env: app.env, ..Default::default() };
    match store_libraries(&st, &org, "runtime", &ctx, &app.language, &libs, true).await {
        Ok(()) => StatusCode::ACCEPTED,
        Err(e) => {
            tracing::warn!(error = %e, "storing runtime libraries failed");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

/// Intake → server: a `datadog-ci sarif upload` (multipart: `event` JSON, `sarif_report_file` gzip).
pub async fn ingest_sarif(State(st): State<AppState>, headers: HeaderMap, mut form: Multipart) -> StatusCode {
    let org = match internal_org(&st, &headers) {
        Ok(o) => o,
        Err(s) => return s,
    };
    let mut event = Value::Null;
    let mut report = None;
    while let Ok(Some(field)) = form.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        let Ok(data) = field.bytes().await else { return StatusCode::BAD_REQUEST };
        if name == "event" {
            event = serde_json::from_slice(&data).unwrap_or(Value::Null);
        } else if name.starts_with("sarif") {
            let Some(raw) = gunzip_if(&HeaderMap::new(), &data) else { return StatusCode::BAD_REQUEST };
            report = serde_json::from_slice::<Value>(&raw).ok();
        }
    }
    let Some(report) = report else { return StatusCode::BAD_REQUEST };
    let ctx = model::sarif_context(&event);
    if ctx.repository.is_empty() {
        return StatusCode::BAD_REQUEST;
    }
    match store_sarif(&st, &org, &ctx, &report).await {
        Ok(_) => StatusCode::ACCEPTED,
        Err(e) => {
            tracing::warn!(error = %e, "storing a SARIF report failed");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

/// `POST /api/v2/static-analysis-sca/dependencies`: `datadog-ci sbom upload`, a repository's libraries.
pub async fn upload_sbom(State(st): State<AppState>, DdAuth(ctx): DdAuth, raw: Bytes) -> Result<(StatusCode, Json<Value>), DdError> {
    let bad = |m: String| DdError { status: StatusCode::BAD_REQUEST, errors: vec![m] };
    let v: Value = serde_json::from_slice(&raw).map_err(|e| bad(format!("invalid JSON: {e}")))?;
    let (scan, libs) = model::parse_sbom_request(&v).map_err(bad)?;
    if scan.repository.is_empty() {
        return Err(bad("repository.url is required".into()));
    }
    let id = v.pointer("/data/attributes/id").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| crate::auth::crypto::random_token("scan_"));
    let fail = |e: ApiError| DdError { status: StatusCode::INTERNAL_SERVER_ERROR, errors: vec![e.to_string()] };
    // A pull request's SBOM doesn't change the repository's inventory.
    if scan.pr_number.is_empty() {
        store_libraries(&st, &ctx.org_id, "static", &scan, "", &libs, true).await.map_err(fail)?;
    }
    store_scan(&st, &ctx.org_id, &id, "sbom", "datadog-ci", &scan, libs.len()).await.map_err(fail)?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "data": { "id": id, "type": "scarequests" } }))))
}

// ================================================================ advisories (OSV)

pub(crate) struct AdvisoryWrite<'a>(pub &'a model::Advisory, pub &'a str);

pub(crate) async fn store_advisory(pg: &sqlx::PgPool, AdvisoryWrite(a, source): AdvisoryWrite<'_>) -> Result<(), sqlx::Error> {
    let mut tx = pg.begin().await?;
    sqlx::query(
        "INSERT INTO cs_advisories (id, aliases, summary, details, severity, score, vector, cwes, refs, published, modified, withdrawn, source, parser, fetched_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::jsonb, to_timestamp($10 / 1000.0), to_timestamp($11 / 1000.0), to_timestamp($12 / 1000.0), $13, $14, now()) \
         ON CONFLICT (id) DO UPDATE SET aliases = EXCLUDED.aliases, summary = EXCLUDED.summary, details = EXCLUDED.details, severity = EXCLUDED.severity, \
         score = EXCLUDED.score, vector = EXCLUDED.vector, cwes = EXCLUDED.cwes, refs = EXCLUDED.refs, published = EXCLUDED.published, modified = EXCLUDED.modified, \
         withdrawn = EXCLUDED.withdrawn, source = EXCLUDED.source, parser = EXCLUDED.parser, fetched_at = now()",
    )
    .bind(&a.id)
    .bind(&a.aliases)
    .bind(&a.summary)
    .bind(&a.details)
    .bind(&a.severity)
    .bind(a.score.map(|s| s as f32))
    .bind(&a.vector)
    .bind(&a.cwes)
    .bind(serde_json::to_string(&a.refs).unwrap_or_else(|_| "[]".into()))
    .bind(a.published.map(|t| t as f64))
    .bind(a.modified.map(|t| t as f64))
    .bind(a.withdrawn.map(|t| t as f64))
    .bind(source)
    .bind(model::OSV_PARSER)
    .execute(&mut *tx)
    .await?;
    // The same packages and versions: its matches stand, only its text or severity changed.
    let stored: Vec<(String, String, String, Vec<String>, String)> =
        sqlx::query_as("SELECT ecosystem, package, ranges::text, versions, fixed FROM cs_advisory_packages WHERE advisory_id = $1").bind(&a.id).fetch_all(&mut *tx).await?;
    let same = |p: &model::AdvisoryPackage| {
        stored.iter().any(|(e, n, r, v, f)| *e == p.ecosystem && *n == p.package && *v == p.versions && *f == p.fixed && serde_json::from_str::<Value>(r).ok() == serde_json::to_value(&p.ranges).ok())
    };
    if stored.len() == a.packages.len() && a.packages.iter().all(same) {
        return tx.commit().await;
    }
    sqlx::query("DELETE FROM cs_advisory_packages WHERE advisory_id = $1").bind(&a.id).execute(&mut *tx).await?;
    for p in &a.packages {
        sqlx::query("INSERT INTO cs_advisory_packages (advisory_id, ecosystem, package, ranges, versions, fixed) VALUES ($1, $2, $3, $4::jsonb, $5, $6) ON CONFLICT DO NOTHING")
            .bind(&a.id)
            .bind(&p.ecosystem)
            .bind(&p.package)
            .bind(serde_json::to_string(&p.ranges).unwrap_or_else(|_| "[]".into()))
            .bind(&p.versions)
            .bind(&p.fixed)
            .execute(&mut *tx)
            .await?;
    }
    // Matched again: its matches go, and the next matching pass takes the versions of its packages.
    sqlx::query("DELETE FROM cs_version_matches WHERE advisory_id = $1").bind(&a.id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM cs_matched_versions m USING cs_advisory_packages p WHERE p.advisory_id = $1 AND m.ecosystem = p.ecosystem AND m.package = p.package")
        .bind(&a.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// Package versions matched per pass, and how often every version is matched again.
const MATCH_BATCH: i64 = 5000;
const REMATCH_HOURS: i32 = 24;

/// One matching pass: the package versions some org uses (libraries of Code Security, packages of Cloud Security's
/// SBOMs) that have advisories and weren't matched since their advisories changed, compared with those advisories'
/// ranges ([`model::match_versions`]) into `cs_version_matches`. Returns how many versions were due (0: none left).
pub(crate) async fn match_due_versions(pg: &sqlx::PgPool) -> Result<usize, sqlx::Error> {
    let cutoff: String = sqlx::query_scalar("SELECT (now() - make_interval(hours => $1))::text").bind(REMATCH_HOURS).fetch_one(pg).await?;
    let due: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT u.ecosystem, u.name, u.version FROM (SELECT ecosystem, name, version FROM csm_packages UNION SELECT ecosystem, name, version FROM cs_libraries) u \
         WHERE EXISTS (SELECT 1 FROM cs_advisory_packages p WHERE p.ecosystem = u.ecosystem AND p.package = u.name) \
         AND NOT EXISTS (SELECT 1 FROM cs_matched_versions m WHERE m.ecosystem = u.ecosystem AND m.package = u.name AND m.version = u.version \
           AND m.matched_at > now() - make_interval(hours => $1)) LIMIT $2",
    )
    .bind(REMATCH_HOURS)
    .bind(MATCH_BATCH)
    .fetch_all(pg)
    .await?;
    if due.is_empty() {
        // Matched before the cutoff and still not due: no org uses them any more (or nothing is known of the package).
        // Kept, they would call for a pass every 30 seconds ([`MatchInputs::rematch_due`]); used again, they are new.
        sqlx::query(
            "WITH gone AS (DELETE FROM cs_matched_versions WHERE matched_at <= $1::timestamptz RETURNING ecosystem, package, version) \
             DELETE FROM cs_version_matches m USING gone g WHERE m.ecosystem = g.ecosystem AND m.package = g.package AND m.version = g.version",
        )
        .bind(&cutoff)
        .execute(pg)
        .await?;
        return Ok(0);
    }
    let pkgs: HashSet<(&str, &str)> = due.iter().map(|(e, n, _)| (e.as_str(), n.as_str())).collect();
    let (ecos, names): (Vec<&str>, Vec<&str>) = pkgs.into_iter().unzip();
    let advisories: Vec<model::AdvisoryPackageRanges> = sqlx::query_as(
        "SELECT p.ecosystem, p.package, p.advisory_id, p.ranges, p.versions FROM cs_advisory_packages p \
         WHERE (p.ecosystem, p.package) IN (SELECT * FROM unnest($1::text[], $2::text[]))",
    )
    .bind(&ecos)
    .bind(&names)
    .fetch_all(pg)
    .await?;
    let found = model::match_versions(&due, &advisories);
    let col = |f: fn(&model::VersionMatch) -> String| found.iter().map(f).collect::<Vec<String>>();
    let due_col = |f: fn(&(String, String, String)) -> &str| due.iter().map(f).collect::<Vec<&str>>();
    let (d_ecos, d_names, d_versions) = (due_col(|d| &d.0), due_col(|d| &d.1), due_col(|d| &d.2));
    let mut tx = pg.begin().await?;
    sqlx::query("DELETE FROM cs_version_matches WHERE (ecosystem, package, version) IN (SELECT * FROM unnest($1::text[], $2::text[], $3::text[]))")
        .bind(&d_ecos)
        .bind(&d_names)
        .bind(&d_versions)
        .execute(&mut *tx)
        .await?;
    // An advisory deleted meanwhile (its packages rematched later) leaves its rows out.
    sqlx::query(
        "INSERT INTO cs_version_matches (ecosystem, package, version, advisory_id, fixed) SELECT u.* FROM unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[]) AS u(e, p, v, a, f) \
         WHERE EXISTS (SELECT 1 FROM cs_advisories a WHERE a.id = u.a) ON CONFLICT DO NOTHING",
    )
    .bind(col(|m| m.ecosystem.clone()))
    .bind(col(|m| m.package.clone()))
    .bind(col(|m| m.version.clone()))
    .bind(col(|m| m.advisory_id.clone()))
    .bind(found.iter().map(|m| m.fixed.clone()).collect::<Vec<Option<String>>>())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO cs_matched_versions (ecosystem, package, version) SELECT * FROM unnest($1::text[], $2::text[], $3::text[]) \
         ON CONFLICT (ecosystem, package, version) DO UPDATE SET matched_at = now()",
    )
    .bind(&d_ecos)
    .bind(&d_names)
    .bind(&d_versions)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(due.len())
}

/// What the matching pass reads changing: packages and libraries added, changed or removed, matches dropped (an
/// advisory changed), and whether a match is due again ([`REMATCH_HOURS`]). Read from the statistics counters and the
/// small matches table: the pass's own scan reads every package of every org (a million rows at a thousand images).
#[derive(Clone, Copy, PartialEq, Eq, Debug, sqlx::FromRow)]
pub(crate) struct MatchInputs {
    packages: i64,
    dropped: i64,
    rematch_due: bool,
}

pub(crate) async fn match_inputs(pg: &sqlx::PgPool) -> Result<MatchInputs, sqlx::Error> {
    sqlx::query_as(
        "SELECT COALESCE(sum(n_tup_ins + n_tup_upd + n_tup_del) FILTER (WHERE relname IN ('csm_packages', 'cs_libraries')), 0)::bigint AS packages, \
         COALESCE(sum(n_tup_del) FILTER (WHERE relname = 'cs_matched_versions'), 0)::bigint AS dropped, \
         EXISTS (SELECT 1 FROM cs_matched_versions WHERE matched_at <= now() - make_interval(hours => $1)) AS rematch_due \
         FROM pg_stat_user_tables",
    )
    .bind(REMATCH_HOURS)
    .fetch_one(pg)
    .await
}

/// Whether the matching pass has anything to do since it last ran (`None`: it hasn't on this server).
pub(crate) fn matching_due(last: Option<MatchInputs>, now: MatchInputs) -> bool {
    now.rematch_due || last != Some(now)
}

/// Keeps the matches current: every 30 seconds, under the OSV lookup's lock so an advisory isn't stored while its
/// versions are matched, when its inputs changed ([`matching_due`]). Without OSV (no internet) it matches the
/// advisories already stored.
pub async fn run_vulnerability_matching(st: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    let mut last: Option<MatchInputs> = None;
    loop {
        tick.tick().await;
        let Ok(mut conn) = st.postgres.acquire().await else { continue };
        if !matches!(sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock(7310)").fetch_one(&mut *conn).await, Ok(true)) {
            continue;
        }
        // Read before the pass: what changes while it runs is matched by the next one.
        let inputs = match_inputs(&st.postgres).await.ok();
        if inputs.is_some_and(|now| !matching_due(last, now)) {
            let _ = sqlx::query("SELECT pg_advisory_unlock(7310)").execute(&mut *conn).await;
            continue;
        }
        let started = std::time::Instant::now();
        let mut matched = 0;
        loop {
            match match_due_versions(&st.postgres).await {
                Ok(0) => {
                    last = inputs;
                    break;
                }
                Ok(n) => matched += n,
                Err(e) => {
                    // Not marked done: the next tick runs it again.
                    tracing::warn!(error = %e, "matching package versions with advisories failed");
                    break;
                }
            }
        }
        if matched > 0 {
            tracing::info!(versions = matched, ms = started.elapsed().as_millis() as u64, "vulnerability matching pass");
        }
        let _ = sqlx::query("SELECT pg_advisory_unlock(7310)").execute(&mut *conn).await;
    }
}

/// Reads one advisory from OSV and stores it.
async fn fetch_advisory(st: &AppState, base: &str, http: &reqwest::Client, id: String) -> (String, anyhow::Result<()>) {
    let fetch = async {
        let v: Value = http.get(format!("{base}/v1/vulns/{id}")).send().await?.error_for_status()?.json().await?;
        let a = model::parse_osv(&v).ok_or_else(|| anyhow::anyhow!("not an OSV record"))?;
        store_advisory(&st.postgres, AdvisoryWrite(&a, "osv")).await?;
        anyhow::Ok(())
    };
    let result = fetch.await;
    (id, result)
}

/// One pass of the OSV lookup: the packages some org uses that weren't looked up recently. Returns how
/// many packages were due (0: none left). One advisory failing doesn't fail the pass: the packages it
/// affects are looked up again in an hour, the others are checked.
async fn sync_osv(st: &AppState, base: &str, http: &reqwest::Client) -> anyhow::Result<usize> {
    // Package names only (no org data leaves the server, and none is read per org here): the
    // libraries of Code Security and the packages of Cloud Security's SBOMs.
    let due: Vec<(String, String)> = sqlx::query_as(
        "SELECT DISTINCT l.ecosystem, l.name FROM (SELECT ecosystem, name FROM cs_libraries UNION SELECT ecosystem, name FROM csm_packages) l \
         LEFT JOIN cs_osv_packages o ON o.ecosystem = l.ecosystem AND o.package = l.name WHERE o.checked_at IS NULL OR o.checked_at < now() - make_interval(hours => $1) LIMIT $2",
    )
    .bind(OSV_REFRESH_HOURS)
    .bind(OSV_BATCH as i64)
    .fetch_all(&st.postgres)
    .await?;
    if due.is_empty() {
        return Ok(0);
    }
    // OSV rejects a batch with an ecosystem it doesn't know (Amazon Linux, CentOS…): those are only checked.
    let queried: Vec<&(String, String)> = due.iter().filter(|(e, _)| model::osv_queryable(e)).collect();
    let ids = if queried.is_empty() {
        Default::default()
    } else {
        let queries: Vec<Value> = queried.iter().map(|(e, n)| json!({ "package": { "ecosystem": e, "name": n } })).collect();
        let res: Value = http.post(format!("{base}/v1/querybatch")).json(&json!({ "queries": queries })).send().await?.error_for_status()?.json().await?;
        model::osv_batch_advisories(&res)
    };
    // Advisories stored while distributions lost their release (`Debian` for `Debian:12`) are stored again.
    let known: Vec<(String, Option<i64>)> = sqlx::query_as(
        "SELECT a.id, (EXTRACT(EPOCH FROM a.modified) * 1000)::bigint FROM cs_advisories a WHERE a.id = ANY($1) AND (a.parser >= $3 OR a.id !~ '^(DEBIAN|UBUNTU)-') \
         AND NOT EXISTS (SELECT 1 FROM cs_advisory_packages p WHERE p.advisory_id = a.id AND p.ecosystem = ANY($2))",
    )
    .bind(ids.keys().cloned().collect::<Vec<_>>())
    .bind(model::DISTRO_ECOSYSTEMS.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    .bind(model::OSV_PARSER)
    .fetch_all(&st.postgres)
    .await?;
    let known: HashMap<String, Option<i64>> = known.into_iter().collect();
    let changed: Vec<String> = ids
        .iter()
        .filter(|(id, (modified, _))| {
            let modified = chrono::DateTime::parse_from_rfc3339(modified).ok().map(|d| d.timestamp_millis());
            !known.get(*id).is_some_and(|prev| prev.is_some() && *prev >= modified)
        })
        .map(|(id, _)| id.clone())
        .collect();
    let unchanged = ids.len() - changed.len();
    let fetches: Vec<_> = changed.into_iter().map(|id| fetch_advisory(st, base, http, id).boxed()).collect();
    let mut results = futures::stream::iter(fetches).buffer_unordered(OSV_FETCHES);
    let (mut fetched, mut failed) = (0, 0);
    let mut retry: HashSet<usize> = HashSet::new();
    while let Some((id, result)) = results.next().await {
        match result {
            Ok(()) => fetched += 1,
            Err(e) => {
                tracing::warn!(id, error = %e, "fetching an OSV advisory failed");
                failed += 1;
                retry.extend(ids[&id].1.iter().copied());
            }
        }
    }
    drop(results);
    let failed_pkg = |k: &usize| retry.contains(k);
    let again: Vec<&(String, String)> = queried.iter().enumerate().filter(|(k, _)| failed_pkg(k)).map(|(_, p)| *p).collect();
    let ok: Vec<&(String, String)> =
        due.iter().filter(|(e, _)| !model::osv_queryable(e)).chain(queried.iter().enumerate().filter(|(k, _)| !failed_pkg(k)).map(|(_, p)| *p)).collect();
    for (pkgs, hours_ago) in [(ok, 0), (again, OSV_REFRESH_HOURS - 1)] {
        let (ecos, names): (Vec<String>, Vec<String>) = pkgs.into_iter().cloned().unzip();
        sqlx::query(
            "INSERT INTO cs_osv_packages (ecosystem, package, checked_at) SELECT e, n, now() - make_interval(hours => $3) FROM unnest($1::text[], $2::text[]) AS u(e, n) \
             ON CONFLICT (ecosystem, package) DO UPDATE SET checked_at = EXCLUDED.checked_at",
        )
        .bind(&ecos)
        .bind(&names)
        .bind(hours_ago)
        .execute(&st.postgres)
        .await?;
    }
    let os = queried.iter().filter(|(e, _)| model::language_of_ecosystem(e).is_empty()).count();
    tracing::info!(
        due = due.len(),
        queried = queried.len(),
        os_packages = os,
        not_in_osv = due.len() - queried.len(),
        advisories = ids.len(),
        fetched,
        unchanged,
        failed,
        "OSV matching pass"
    );
    Ok(due.len())
}

/// Keeps the advisories of the packages in use current (every few minutes, one server at a time).
pub async fn run_osv_sync(st: AppState) {
    let Some(base) = st.config.osv_url.clone() else {
        tracing::info!("OSV lookups are off (OC_OSV_URL): Code Security matches only advisories already stored");
        return;
    };
    let http = reqwest::Client::builder().timeout(Duration::from_secs(60)).user_agent("ObserveCraft-CodeSecurity").build().unwrap_or_default();
    let mut tick = tokio::time::interval(Duration::from_secs(300));
    loop {
        tick.tick().await;
        let Ok(mut conn) = st.postgres.acquire().await else { continue };
        let locked: (bool,) = match sqlx::query_as("SELECT pg_try_advisory_lock(7310)").fetch_one(&mut *conn).await {
            Ok(r) => r,
            Err(_) => continue,
        };
        if !locked.0 {
            continue;
        }
        // Several passes while packages are due, so a new inventory is covered quickly.
        for _ in 0..10 {
            match sync_osv(&st, &base, &http).await {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "OSV lookup failed");
                    break;
                }
            }
        }
        let _ = sqlx::query("SELECT pg_advisory_unlock(7310)").execute(&mut *conn).await;
    }
}

// ================================================================ vulnerabilities (SCA)

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct CsFilter {
    /// Free text: advisory id, CVE, package, rule, file, message.
    pub query: String,
    pub severity: Vec<String>,
    pub repository: String,
    pub service: String,
    /// open (default) | muted | resolved | all
    pub status: String,
    /// production (default for libraries: not dev-only) | all
    pub scope: String,
    pub language: String,
    pub offset: usize,
    pub limit: usize,
}

impl CsFilter {
    fn page<T>(&self, rows: Vec<T>) -> (usize, Vec<T>) {
        let total = rows.len();
        let limit = if self.limit == 0 { 25 } else { self.limit.min(MAX_PAGE) };
        (total, rows.into_iter().skip(self.offset).take(limit).collect())
    }
    fn severity_ok(&self, s: &str) -> bool {
        self.severity.is_empty() || self.severity.iter().any(|x| x.eq_ignore_ascii_case(s))
    }
    fn text_ok(&self, hay: &[&str]) -> bool {
        let q = self.query.trim().to_lowercase();
        q.is_empty() || q.split_whitespace().all(|w| hay.iter().any(|h| h.to_lowercase().contains(w)))
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    /// runtime (a service loads it) | static (a repository declares it, uploaded) | gitlab (GitLab's dependency scanning)
    pub source: String,
    pub service: String,
    pub env: String,
    pub repository: String,
    /// The branch scanned (static, gitlab).
    pub branch: String,
    pub file: String,
    /// A development dependency of the repository (tests, build tools).
    pub dev: bool,
    /// GitLab no longer finds it in this repository (another may still have it).
    pub resolved: bool,
    pub first_seen: i64,
    pub last_seen: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LibraryVulnerability {
    /// `advisory|ecosystem|package|version`.
    pub key: String,
    pub advisory_id: String,
    pub cve: Option<String>,
    pub aliases: Vec<String>,
    pub title: String,
    pub severity: String,
    pub score: Option<f64>,
    pub cwes: Vec<String>,
    pub ecosystem: String,
    pub language: String,
    pub package: String,
    pub version: String,
    pub fixed: Option<String>,
    pub services: Vec<String>,
    pub repositories: Vec<String>,
    pub envs: Vec<String>,
    /// Loaded by a service running in a production environment.
    pub in_production: bool,
    pub direct: Option<bool>,
    pub first_seen: i64,
    pub last_seen: i64,
    pub status: String,
    /// Why it is muted (GitLab's dismissal reason).
    pub status_reason: String,
    /// Where it was found: runtime (tracers) | upload (an SBOM upload) | gitlab (GitLab's dependency scanning).
    pub sources: Vec<String>,
    /// The vulnerability's page in the source control (GitLab).
    pub url: String,
    pub occurrences: Vec<Occurrence>,
}

/// A library vulnerability a source control's dependency scanner reported (`cs_dependency_findings`).
#[derive(sqlx::FromRow, Clone, Debug, Default)]
pub(crate) struct DependencyFinding {
    pub source: String,
    pub repository: String,
    pub branch: String,
    pub ecosystem: String,
    pub package: String,
    pub version: String,
    pub file: String,
    pub advisory_id: String,
    pub aliases: Vec<String>,
    pub title: String,
    pub severity: String,
    pub cwes: Vec<String>,
    pub fixed: String,
    pub url: String,
    pub upstream_state: String,
    pub upstream_reason: String,
    pub first_seen: i64,
    pub last_seen: i64,
    pub resolved: bool,
    pub dev: bool,
}

/// How strongly a status holds when two sources report the same finding: a mute (a decision) over open over resolved.
fn status_rank(s: &str) -> u8 {
    match s {
        "muted" => 2,
        "open" => 1,
        _ => 0,
    }
}

/// A source's status: resolved there, else muted when dismissed upstream (GitLab), else open.
pub(crate) fn upstream_status(resolved: bool, upstream_state: &str) -> &'static str {
    if resolved {
        "resolved"
    } else if upstream_state == "dismissed" {
        "muted"
    } else {
        "open"
    }
}

/// The source name of a library occurrence.
fn occurrence_source(source: &str) -> &str {
    match source {
        "static" => "upload",
        s => s,
    }
}

/// Adds a source control's dependency findings to the OSV-matched vulnerabilities: a finding of the same package
/// version and advisory (by id or alias) joins it as another source; others become vulnerabilities of their own.
/// Our triage wins over the source's state.
pub(crate) fn merge_dependency_findings(list: &mut BTreeMap<String, LibraryVulnerability>, rows: Vec<DependencyFinding>, triage: &HashMap<String, String>) {
    for r in rows {
        let ids: Vec<&str> = std::iter::once(r.advisory_id.as_str()).chain(r.aliases.iter().map(String::as_str)).collect();
        let found = list.values_mut().find(|v| {
            v.package == r.package && v.version == r.version && (r.ecosystem.is_empty() || v.ecosystem == r.ecosystem) && (ids.contains(&v.advisory_id.as_str()) || v.aliases.iter().any(|a| ids.contains(&a.as_str())))
        });
        let theirs = upstream_status(r.resolved, &r.upstream_state);
        let occurrence = Occurrence { source: r.source.clone(), service: String::new(), env: String::new(), repository: r.repository.clone(), branch: r.branch.clone(), file: r.file.clone(), dev: r.dev, resolved: r.resolved, first_seen: r.first_seen, last_seen: r.last_seen };
        let v = match found {
            Some(v) => {
                let triaged = triage.contains_key(&format!("vuln:{}:{}:{}", v.advisory_id, v.ecosystem, v.package));
                if !triaged && status_rank(theirs) > status_rank(&v.status) {
                    v.status = theirs.into();
                    v.status_reason = r.upstream_reason.clone();
                }
                v
            }
            None => {
                let key = format!("{}|{}|{}|{}", r.advisory_id, r.ecosystem, r.package, r.version);
                let triaged = triage.get(&format!("vuln:{}:{}:{}", r.advisory_id, r.ecosystem, r.package));
                list.entry(key.clone()).or_insert_with(|| LibraryVulnerability {
                    status: triaged.cloned().unwrap_or_else(|| theirs.into()),
                    status_reason: if triaged.is_none() && theirs == "muted" { r.upstream_reason.clone() } else { String::new() },
                    key,
                    cve: model::cve_of(&r.advisory_id, &r.aliases),
                    aliases: r.aliases.iter().filter(|a| **a != r.advisory_id).cloned().collect(),
                    title: if r.title.is_empty() { r.advisory_id.clone() } else { r.title.clone() },
                    severity: r.severity.clone(),
                    score: None,
                    cwes: r.cwes.clone(),
                    language: model::language_of_ecosystem(&r.ecosystem).into(),
                    fixed: (!r.fixed.is_empty()).then(|| r.fixed.clone()),
                    ecosystem: r.ecosystem.clone(),
                    package: r.package.clone(),
                    version: r.version.clone(),
                    advisory_id: r.advisory_id.clone(),
                    services: vec![],
                    repositories: vec![],
                    envs: vec![],
                    in_production: false,
                    direct: None,
                    first_seen: r.first_seen,
                    last_seen: r.last_seen,
                    sources: vec![],
                    url: String::new(),
                    occurrences: vec![],
                })
            }
        };
        if v.url.is_empty() {
            v.url = r.url.clone();
        }
        if !v.repositories.contains(&r.repository) {
            v.repositories.push(r.repository.clone());
        }
        let source = occurrence_source(&r.source).to_string();
        if !v.sources.contains(&source) {
            v.sources.push(source);
        }
        v.first_seen = v.first_seen.min(r.first_seen);
        v.last_seen = v.last_seen.max(r.last_seen);
        v.occurrences.push(occurrence);
    }
}

/// One vulnerability per package version and CVE: databases file the same one under their own ids (GHSA, PYSEC, GO,
/// RUSTSEC), and each would count. The record that says most is kept, GitHub's over another as good, with where every
/// one of them was found.
pub(crate) fn merge_same_vulnerability(list: Vec<LibraryVulnerability>) -> Vec<LibraryVulnerability> {
    let quality = |v: &LibraryVulnerability| (v.severity != "unknown", v.score.is_some(), v.fixed.is_some(), v.advisory_id.starts_with("GHSA-"));
    let add = |into: &mut Vec<String>, from: &[String]| from.iter().for_each(|x| if !into.contains(x) { into.push(x.clone()) });
    let mut out: Vec<LibraryVulnerability> = Vec::with_capacity(list.len());
    let mut at: HashMap<(String, String, String, String), usize> = HashMap::new();
    for mut v in list {
        let id = v.cve.clone().unwrap_or_else(|| v.advisory_id.clone());
        let i = *at.entry((id, v.ecosystem.clone(), v.package.clone(), v.version.clone())).or_insert(out.len());
        let Some(kept) = out.get_mut(i) else {
            out.push(v);
            continue;
        };
        if quality(&v) > quality(kept) {
            std::mem::swap(kept, &mut v);
        }
        if v.advisory_id != kept.advisory_id {
            add(&mut kept.aliases, std::slice::from_ref(&v.advisory_id));
        }
        add(&mut kept.aliases, &v.aliases);
        kept.aliases.retain(|a| *a != kept.advisory_id);
        add(&mut kept.services, &v.services);
        add(&mut kept.repositories, &v.repositories);
        add(&mut kept.envs, &v.envs);
        add(&mut kept.sources, &v.sources);
        kept.in_production |= v.in_production;
        kept.direct = kept.direct.or(v.direct);
        kept.fixed = kept.fixed.take().or(v.fixed);
        kept.first_seen = kept.first_seen.min(v.first_seen);
        kept.last_seen = kept.last_seen.max(v.last_seen);
        if kept.url.is_empty() {
            kept.url = v.url;
        }
        if status_rank(&v.status) > status_rank(&kept.status) {
            (kept.status, kept.status_reason) = (v.status, v.status_reason);
        }
        for o in v.occurrences {
            if !kept.occurrences.iter().any(|k| (&k.source, &k.service, &k.env, &k.repository, &k.branch, &k.file) == (&o.source, &o.service, &o.env, &o.repository, &o.branch, &o.file)) {
                kept.occurrences.push(o);
            }
        }
    }
    out
}

#[derive(sqlx::FromRow)]
struct MatchRow {
    source: String,
    ecosystem: String,
    name: String,
    version: String,
    service: String,
    env: String,
    repository: String,
    branch: String,
    language: String,
    file: String,
    direct: Option<bool>,
    dev: bool,
    first_seen: i64,
    last_seen: i64,
    advisory_id: String,
    fixed: Option<String>,
    aliases: Vec<String>,
    summary: String,
    details: String,
    severity: String,
    score: Option<f32>,
    cwes: Vec<String>,
}

pub(crate) fn is_production(env: &str) -> bool {
    matches!(env.to_lowercase().as_str(), "prod" | "production" | "prd" | "live")
}

/// Every library vulnerability of the org: each (advisory, package version) its libraries match, as the matching pass
/// ([`match_due_versions`]) found them.
pub(crate) async fn library_vulnerabilities(st: &AppState, org: &str) -> Result<Vec<LibraryVulnerability>, ApiError> {
    let rows: Vec<MatchRow> = sqlx::query_as(
        "SELECT l.source, l.ecosystem, l.name, l.version, l.service, l.env, l.repository, l.branch, l.language, l.file, l.direct, l.dev, \
         (EXTRACT(EPOCH FROM l.first_seen) * 1000)::bigint AS first_seen, (EXTRACT(EPOCH FROM l.last_seen) * 1000)::bigint AS last_seen, \
         m.advisory_id, m.fixed, a.aliases, a.summary, left(a.details, 400) AS details, a.severity, a.score, a.cwes \
         FROM cs_libraries l JOIN cs_version_matches m ON m.ecosystem = l.ecosystem AND m.package = l.name AND m.version = l.version \
         JOIN cs_advisories a ON a.id = m.advisory_id WHERE l.org_id = $1 AND a.withdrawn IS NULL",
    )
    .bind(org)
    .fetch_all(&st.postgres)
    .await?;
    let triage = triage_map(st, org).await?;
    let mut out: BTreeMap<String, LibraryVulnerability> = BTreeMap::new();
    for r in rows {
        let key = format!("{}|{}|{}|{}", r.advisory_id, r.ecosystem, r.name, r.version);
        let v = out.entry(key.clone()).or_insert_with(|| LibraryVulnerability {
            status: triage.get(&format!("vuln:{}:{}:{}", r.advisory_id, r.ecosystem, r.name)).cloned().unwrap_or_else(|| "open".into()),
            key,
            cve: model::cve_of(&r.advisory_id, &r.aliases),
            aliases: r.aliases.clone(),
            title: model::vulnerability_title(&r.summary, &r.details, &r.name, model::cve_of(&r.advisory_id, &r.aliases).as_deref(), &r.advisory_id),
            severity: r.severity.clone(),
            score: r.score.map(|s| (s as f64 * 10.0).round() / 10.0),
            cwes: r.cwes.clone(),
            language: if r.language.is_empty() { model::language_of_ecosystem(&r.ecosystem).into() } else { r.language.clone() },
            fixed: r.fixed.clone(),
            ecosystem: r.ecosystem.clone(),
            package: r.name.clone(),
            version: r.version.clone(),
            advisory_id: r.advisory_id.clone(),
            services: vec![],
            repositories: vec![],
            envs: vec![],
            in_production: false,
            direct: None,
            first_seen: r.first_seen,
            last_seen: r.last_seen,
            status_reason: String::new(),
            sources: vec![],
            url: String::new(),
            occurrences: vec![],
        });
        // Dev-only libraries of a repository never reach production.
        if r.source == "runtime" {
            if !v.services.contains(&r.service) {
                v.services.push(r.service.clone());
            }
            if !r.env.is_empty() && !v.envs.contains(&r.env) {
                v.envs.push(r.env.clone());
            }
            v.in_production |= is_production(&r.env);
        } else if !v.repositories.contains(&r.repository) {
            v.repositories.push(r.repository.clone());
        }
        v.direct = v.direct.or(r.direct);
        v.first_seen = v.first_seen.min(r.first_seen);
        v.last_seen = v.last_seen.max(r.last_seen);
        let source = occurrence_source(&r.source).to_string();
        if !v.sources.contains(&source) {
            v.sources.push(source);
        }
        v.occurrences.push(Occurrence { source: r.source, service: r.service, env: r.env, repository: r.repository, branch: r.branch, file: r.file, dev: r.dev, resolved: false, first_seen: r.first_seen, last_seen: r.last_seen });
    }
    let found: Vec<DependencyFinding> = sqlx::query_as(
        "SELECT source, repository, branch, ecosystem, package, version, file, advisory_id, aliases, title, severity, cwes, fixed, url, upstream_state, upstream_reason, \
         (EXTRACT(EPOCH FROM first_seen) * 1000)::bigint AS first_seen, (EXTRACT(EPOCH FROM last_seen) * 1000)::bigint AS last_seen, resolved_at IS NOT NULL AS resolved, dev \
         FROM cs_dependency_findings WHERE org_id = $1",
    )
    .bind(org)
    .fetch_all(&st.postgres)
    .await?;
    merge_dependency_findings(&mut out, found, &triage);
    let mut list = merge_same_vulnerability(out.into_values().collect());
    list.sort_by(|a, b| {
        model::severity_rank(&b.severity)
            .cmp(&model::severity_rank(&a.severity))
            .then(b.score.unwrap_or(0.0).partial_cmp(&a.score.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.title.cmp(&b.title))
    });
    Ok(list)
}

pub(crate) async fn triage_map(st: &AppState, org: &str) -> Result<HashMap<String, String>, ApiError> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, status FROM cs_triage WHERE org_id = $1").bind(org).fetch_all(&st.postgres).await?;
    Ok(rows.into_iter().collect())
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LibraryVulnerabilityPage {
    pub total: usize,
    /// Occurrences (library × service or repository) of the matching vulnerabilities.
    pub findings: usize,
    pub vulnerabilities: Vec<LibraryVulnerability>,
}

fn status_ok(f: &CsFilter, status: &str) -> bool {
    match f.status.as_str() {
        "" | "open" => status == "open",
        "all" => true,
        s => s == status,
    }
}

#[utoipa::path(post, path = "/api/v1/code-security/library-vulnerabilities", request_body = CsFilter, responses((status = 200, body = LibraryVulnerabilityPage)), tag = "code-security")]
pub async fn list_library_vulnerabilities(State(st): State<AppState>, OrgId(org): OrgId, Json(f): Json<CsFilter>) -> ApiResult<LibraryVulnerabilityPage> {
    let rows: Vec<LibraryVulnerability> = library_vulnerabilities(&st, &org)
        .await?
        .into_iter()
        .filter(|v| {
            status_ok(&f, &v.status)
                && f.severity_ok(&v.severity)
                && (f.repository.is_empty() || v.repositories.contains(&f.repository))
                && (f.service.is_empty() || v.services.contains(&f.service))
                && (f.language.is_empty() || v.language == f.language)
                && (f.scope != "production" || v.occurrences.iter().any(|o| !o.dev))
                && f.text_ok(&[&v.advisory_id, v.cve.as_deref().unwrap_or(""), &v.title, &v.package])
        })
        .collect();
    let findings = rows.iter().map(|v| v.occurrences.len()).sum();
    let (total, vulnerabilities) = f.page(rows);
    Ok(Json(LibraryVulnerabilityPage { total, findings, vulnerabilities }))
}

// ================================================================ advisories (CVE explorer)

/// id, aliases, summary, severity, score, published, packages, ecosystems.
type AdvisoryListRow = (String, Vec<String>, String, String, Option<f32>, Option<i64>, Vec<String>, Vec<String>);

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisorySummary {
    pub id: String,
    pub cve: Option<String>,
    pub aliases: Vec<String>,
    pub summary: String,
    pub severity: String,
    pub score: Option<f64>,
    pub packages: Vec<String>,
    pub ecosystems: Vec<String>,
    pub published: Option<i64>,
    /// Some library of the org is in an affected range.
    pub impacted: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryPage {
    pub total: usize,
    pub advisories: Vec<AdvisorySummary>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvisoryFilter {
    pub query: String,
    pub severity: Vec<String>,
    /// impacted | not_impacted
    pub impact: String,
    pub ecosystem: String,
    pub offset: usize,
    pub limit: usize,
}

#[utoipa::path(post, path = "/api/v1/code-security/advisories", request_body = AdvisoryFilter, responses((status = 200, body = AdvisoryPage)), tag = "code-security")]
pub async fn list_advisories(State(st): State<AppState>, OrgId(org): OrgId, Json(f): Json<AdvisoryFilter>) -> ApiResult<AdvisoryPage> {
    let rows: Vec<AdvisoryListRow> = sqlx::query_as(
        "SELECT a.id, a.aliases, a.summary, a.severity, a.score, (EXTRACT(EPOCH FROM a.published) * 1000)::bigint, \
         array_agg(DISTINCT p.package), array_agg(DISTINCT p.ecosystem) FROM cs_advisories a JOIN cs_advisory_packages p ON p.advisory_id = a.id \
         WHERE a.withdrawn IS NULL GROUP BY a.id ORDER BY a.published DESC NULLS LAST",
    )
    .fetch_all(&st.postgres)
    .await?;
    let impacted: HashSet<String> = library_vulnerabilities(&st, &org).await?.into_iter().map(|v| v.advisory_id).collect();
    let cf = CsFilter { query: f.query.clone(), severity: f.severity.clone(), offset: f.offset, limit: f.limit, ..Default::default() };
    let list: Vec<AdvisorySummary> = rows
        .into_iter()
        .map(|(id, aliases, summary, severity, score, published, packages, ecosystems)| AdvisorySummary {
            impacted: impacted.contains(&id),
            cve: model::cve_of(&id, &aliases),
            id,
            aliases,
            summary,
            severity,
            score: score.map(|s| (s as f64 * 10.0).round() / 10.0),
            packages,
            ecosystems,
            published,
        })
        .filter(|a| {
            cf.severity_ok(&a.severity)
                && (f.ecosystem.is_empty() || a.ecosystems.contains(&f.ecosystem))
                && match f.impact.as_str() {
                    "impacted" => a.impacted,
                    "not_impacted" => !a.impacted,
                    _ => true,
                }
                && cf.text_ok(&[&a.id, &a.aliases.join(" "), &a.summary, &a.packages.join(" ")])
        })
        .collect();
    let (total, advisories) = cf.page(list);
    Ok(Json(AdvisoryPage { total, advisories }))
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryPackageInfo {
    pub ecosystem: String,
    pub package: String,
    pub ranges: Vec<AffectedRange>,
    pub fixed: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryDetail {
    pub id: String,
    pub aliases: Vec<String>,
    pub summary: String,
    pub details: String,
    pub severity: String,
    pub score: Option<f64>,
    pub vector: String,
    pub cwes: Vec<String>,
    pub refs: Vec<AdvisoryRef>,
    pub published: Option<i64>,
    pub modified: Option<i64>,
    pub source: String,
    pub packages: Vec<AdvisoryPackageInfo>,
    /// The org's vulnerabilities from this advisory.
    pub vulnerabilities: Vec<LibraryVulnerability>,
    pub services_analyzed: usize,
    pub repositories_analyzed: usize,
}

#[derive(sqlx::FromRow)]
struct AdvisoryRow {
    id: String,
    aliases: Vec<String>,
    summary: String,
    details: String,
    severity: String,
    score: Option<f32>,
    vector: String,
    cwes: Vec<String>,
    refs: String,
    published: Option<i64>,
    modified: Option<i64>,
    source: String,
}

#[utoipa::path(get, path = "/api/v1/code-security/advisories/{id}", params(("id" = String, Path)), responses((status = 200, body = AdvisoryDetail)), tag = "code-security")]
pub async fn get_advisory(State(st): State<AppState>, OrgId(org): OrgId, Path(id): Path<String>) -> ApiResult<AdvisoryDetail> {
    let a: AdvisoryRow = sqlx::query_as(
        "SELECT id, aliases, summary, details, severity, score, vector, cwes, refs::text AS refs, (EXTRACT(EPOCH FROM published) * 1000)::bigint AS published, \
         (EXTRACT(EPOCH FROM modified) * 1000)::bigint AS modified, source FROM cs_advisories WHERE id = $1",
    )
    .bind(&id)
    .fetch_optional(&st.postgres)
    .await?
    .ok_or_else(|| ApiError::NotFound("advisory not found".into()))?;
    let packages: Vec<(String, String, String, String)> =
        sqlx::query_as("SELECT ecosystem, package, ranges::text, fixed FROM cs_advisory_packages WHERE advisory_id = $1 ORDER BY ecosystem, package").bind(&id).fetch_all(&st.postgres).await?;
    let (services, repos): (i64, i64) = sqlx::query_as(
        "SELECT count(DISTINCT service) FILTER (WHERE source = 'runtime'), count(DISTINCT repository) FILTER (WHERE source <> 'runtime') FROM cs_libraries WHERE org_id = $1",
    )
    .bind(&org)
    .fetch_one(&st.postgres)
    .await?;
    Ok(Json(AdvisoryDetail {
        vulnerabilities: library_vulnerabilities(&st, &org).await?.into_iter().filter(|v| v.advisory_id == id).collect(),
        packages: packages
            .into_iter()
            .map(|(ecosystem, package, ranges, fixed)| AdvisoryPackageInfo { ecosystem, package, ranges: serde_json::from_str(&ranges).unwrap_or_default(), fixed })
            .collect(),
        id: a.id,
        aliases: a.aliases,
        summary: a.summary,
        details: a.details,
        severity: a.severity,
        score: a.score.map(|s| (s as f64 * 10.0).round() / 10.0),
        vector: a.vector,
        cwes: a.cwes,
        refs: serde_json::from_str(&a.refs).unwrap_or_default(),
        published: a.published,
        modified: a.modified,
        source: a.source,
        services_analyzed: services as usize,
        repositories_analyzed: repos as usize,
    }))
}

// ================================================================ static findings (SAST, Secrets, IaC)

#[derive(Serialize, ToSchema, sqlx::FromRow, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct StaticFinding {
    pub id: String,
    pub kind: String,
    pub tool: String,
    pub rule_id: String,
    pub rule_name: String,
    pub description: String,
    pub cwes: Vec<String>,
    pub help_uri: String,
    pub severity: String,
    pub message: String,
    pub repository: String,
    pub branch: String,
    pub commit_sha: String,
    pub file: String,
    pub line: i32,
    pub snippet: String,
    pub pr_number: String,
    pub first_seen: i64,
    pub last_seen: i64,
    pub resolved_at: Option<i64>,
    #[sqlx(skip)]
    pub status: String,
    /// Why it is muted (GitLab's dismissal reason).
    pub status_reason: String,
    /// The row's origin: upload (datadog-ci sarif upload) | gitlab (GitLab's Vulnerability Report).
    #[serde(skip)]
    pub source: String,
    /// Every source that reports it: upload | gitlab.
    #[sqlx(skip)]
    pub sources: Vec<String>,
    /// The finding's page in the source control (GitLab).
    pub url: String,
    #[serde(skip)]
    pub upstream_state: String,
    #[serde(skip)]
    pub identifiers: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct FindingFilter {
    /// sast | secret | iac
    pub kind: String,
    #[serde(flatten)]
    pub filter: CsFilter,
}

pub(crate) async fn static_findings(st: &AppState, org: &str, kind: Option<&str>, prs: bool) -> Result<Vec<StaticFinding>, ApiError> {
    let rows: Vec<StaticFinding> = sqlx::query_as(
        "SELECT f.id, f.kind, f.tool, f.rule_id, COALESCE(NULLIF(r.name, ''), f.rule_id) AS rule_name, COALESCE(r.description, '') AS description, \
         COALESCE(r.cwes, '{}') AS cwes, COALESCE(r.help_uri, '') AS help_uri, f.severity, f.message, f.repository, f.branch, f.commit_sha, f.file, f.line, f.snippet, f.pr_number, \
         (EXTRACT(EPOCH FROM f.first_seen) * 1000)::bigint AS first_seen, (EXTRACT(EPOCH FROM f.last_seen) * 1000)::bigint AS last_seen, \
         (EXTRACT(EPOCH FROM f.resolved_at) * 1000)::bigint AS resolved_at, f.upstream_reason AS status_reason, f.source, f.url, f.upstream_state, f.identifiers \
         FROM cs_findings f LEFT JOIN cs_rules r ON r.org_id = f.org_id AND r.tool = f.tool AND r.rule_id = f.rule_id \
         WHERE f.org_id = $1 AND ($2 = '' OR f.kind = $2) AND ((f.pr_number <> '') = $3) ORDER BY f.last_seen DESC",
    )
    .bind(org)
    .bind(kind.unwrap_or(""))
    .bind(prs)
    .fetch_all(&st.postgres)
    .await?;
    let triage = triage_map(st, org).await?;
    let mut rows = merge_static_findings(rows, &triage);
    rows.sort_by(|a, b| model::severity_rank(&b.severity).cmp(&model::severity_rank(&a.severity)).then(b.last_seen.cmp(&a.last_seen)));
    Ok(rows)
}

/// A finding's own status: resolved, else our triage, else muted when dismissed upstream (GitLab), else open.
fn finding_status(f: &StaticFinding, triage: &HashMap<String, String>) -> String {
    match (f.resolved_at, triage.get(&format!("finding:{}", f.id))) {
        (Some(_), _) => "resolved".into(),
        (None, Some(t)) => t.clone(),
        (None, None) => upstream_status(false, &f.upstream_state).into(),
    }
}

/// An uploaded finding and GitLab's are the same one: same repository, kind, file and line, and GitLab names the
/// uploaded rule (or the same rule id, or a shared CWE).
fn same_finding(upload: &StaticFinding, gitlab: &StaticFinding) -> bool {
    upload.repository == gitlab.repository
        && upload.kind == gitlab.kind
        && upload.file == gitlab.file
        && upload.line == gitlab.line
        && (upload.rule_id == gitlab.rule_id || gitlab.identifiers.contains(&upload.rule_id) || upload.cwes.iter().any(|c| gitlab.cwes.contains(c)))
}

/// Sets each finding's status and lists a finding both uploaded and imported from GitLab once, with both sources
/// (the upload's row, GitLab's link; a mute over open over resolved, our triage over GitLab's state).
pub(crate) fn merge_static_findings(rows: Vec<StaticFinding>, triage: &HashMap<String, String>) -> Vec<StaticFinding> {
    let (gitlab, uploads): (Vec<StaticFinding>, Vec<StaticFinding>) = rows.into_iter().partition(|f| f.source == "gitlab");
    let mut out: Vec<StaticFinding> = Vec::with_capacity(uploads.len() + gitlab.len());
    let with_status = |mut f: StaticFinding| {
        f.status = finding_status(&f, triage);
        if f.status != "muted" || triage.contains_key(&format!("finding:{}", f.id)) {
            f.status_reason.clear();
        }
        f.sources = vec![occurrence_source(&f.source).to_string()];
        f
    };
    out.extend(uploads.into_iter().map(&with_status));
    let uploaded = out.len();
    for g in gitlab.into_iter().map(&with_status) {
        let Some(u) = out[..uploaded].iter_mut().find(|u| same_finding(u, &g)) else {
            out.push(g);
            continue;
        };
        if !u.sources.contains(&g.source) {
            u.sources.push(g.source.clone());
        }
        if u.url.is_empty() {
            u.url = g.url.clone();
        }
        if !triage.contains_key(&format!("finding:{}", u.id)) && status_rank(&g.status) > status_rank(&u.status) {
            u.status = g.status.clone();
            u.status_reason = g.status_reason.clone();
        }
        if u.status != "resolved" {
            u.resolved_at = None;
        }
        u.first_seen = u.first_seen.min(g.first_seen);
        u.last_seen = u.last_seen.max(g.last_seen);
    }
    out
}

/// A repository's source control (github | gitlab | bitbucket | git) and its page: GitLab also on the hosts of the
/// org's GitLab connection (self-managed instances).
pub(crate) fn repository_link(repository: &str, gitlab_hosts: &[String]) -> (&'static str, String) {
    let Some((host, _)) = repository.split_once('/') else { return ("git", String::new()) };
    let host = host.to_ascii_lowercase();
    let provider = if host == "github.com" || host.starts_with("github.") {
        "github"
    } else if host == "gitlab.com" || host.starts_with("gitlab.") || gitlab_hosts.contains(&host) {
        "gitlab"
    } else if host.contains("bitbucket") {
        "bitbucket"
    } else {
        "git"
    };
    (provider, format!("https://{repository}"))
}

#[derive(Serialize, ToSchema)]
pub struct StaticFindingPage {
    pub total: usize,
    pub findings: Vec<StaticFinding>,
}

#[utoipa::path(post, path = "/api/v1/code-security/findings", request_body = FindingFilter, responses((status = 200, body = StaticFindingPage)), tag = "code-security")]
pub async fn list_findings(State(st): State<AppState>, OrgId(org): OrgId, Json(f): Json<FindingFilter>) -> ApiResult<StaticFindingPage> {
    let c = &f.filter;
    let rows: Vec<StaticFinding> = static_findings(&st, &org, Some(&f.kind), false)
        .await?
        .into_iter()
        .filter(|x| status_ok(c, &x.status) && c.severity_ok(&x.severity) && (c.repository.is_empty() || x.repository == c.repository) && c.text_ok(&[&x.rule_id, &x.rule_name, &x.file, &x.message]))
        .collect();
    let (total, findings) = c.page(rows);
    Ok(Json(StaticFindingPage { total, findings }))
}

// ================================================================ IAST

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeCodeVulnerability {
    #[serde(flatten)]
    pub vulnerability: IastVulnerability,
    pub services: Vec<String>,
    pub envs: Vec<String>,
    pub resources: Vec<String>,
    pub count: u64,
    pub first_seen: i64,
    pub last_seen: i64,
    pub trace_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct IastRequest {
    pub range: Option<TimeRange>,
    #[serde(flatten)]
    pub filter: CsFilter,
}

#[derive(clickhouse::Row, Serialize, Deserialize)]
struct IastRow {
    service: String,
    env: String,
    resource: String,
    json: String,
    ts: i64,
    trace_id: String,
}

/// The spans with IAST findings. The attribute key index skips granules, but its false positives repeat (granules with
/// the same keys) and can let through half of a week's: PREWHERE reads the keys alone first, and every attribute's value
/// only of the granules left (3 s instead of 45 s on 30 million spans without findings).
const IAST_SPANS: &str = "PREWHERE has(SpanAttributes.keys, '_dd.iast.json') WHERE mapContains(SpanAttributes, '_dd.iast.json')";

/// Shared cache namespace of the default week's IAST spans, read by the summary, services, setup and overview pages.
const IAST: &str = "code_security_iast";
const IAST_TTL: Duration = Duration::from_secs(300);

async fn iast_rows(st: &AppState, org: &str, range: TimeRange) -> Result<Vec<IastRow>, ApiError> {
    Ok(st
        .ch(org)
        .query(&format!(
            "SELECT toString(ServiceName) AS service, ResourceAttributes['deployment.environment'] AS env, toString(SpanName) AS resource, \
             SpanAttributes['_dd.iast.json'] AS json, toUnixTimestamp64Milli(Timestamp) AS ts, TraceId AS trace_id FROM otel.otel_traces {IAST_SPANS} \
             AND OrgId = {{oc_org:String}} AND Timestamp >= fromUnixTimestamp64Milli(?) AND Timestamp <= fromUnixTimestamp64Milli(?) ORDER BY Timestamp DESC LIMIT 5000"
        ))
        .bind(range.from)
        .bind(range.to)
        .fetch_all()
        .await?)
}

/// The vulnerabilities of `range`, else of the last week (cached [`IAST_TTL`]; triage is always current).
async fn iast_vulnerabilities(st: &AppState, org: &str, range: Option<TimeRange>) -> Result<Vec<RuntimeCodeVulnerability>, ApiError> {
    let rows = match range {
        Some(range) => std::sync::Arc::new(iast_rows(st, org, range).await?),
        None => st.cache.get_or_load(IAST, org, "", IAST_TTL, || iast_rows(st, org, default_range(None))).await?,
    };
    let triage = triage_map(st, org).await?;
    let mut by: BTreeMap<String, RuntimeCodeVulnerability> = BTreeMap::new();
    for r in rows.iter() {
        for v in model::parse_iast(&r.json) {
            let key = if v.hash.is_empty() { format!("{}:{}:{}", v.kind, v.path, v.line) } else { v.hash.clone() };
            let e = by.entry(key.clone()).or_insert_with(|| RuntimeCodeVulnerability {
                status: triage.get(&format!("iast:{key}")).cloned().unwrap_or_else(|| "open".into()),
                vulnerability: v.clone(),
                services: vec![],
                envs: vec![],
                resources: vec![],
                count: 0,
                first_seen: r.ts,
                last_seen: r.ts,
                trace_id: r.trace_id.clone(),
            });
            e.count += 1;
            e.first_seen = e.first_seen.min(r.ts);
            e.last_seen = e.last_seen.max(r.ts);
            for (list, val) in [(&mut e.services, &r.service), (&mut e.envs, &r.env), (&mut e.resources, &r.resource)] {
                if !val.is_empty() && !list.contains(val) {
                    list.push(val.clone());
                }
            }
        }
    }
    let mut out: Vec<RuntimeCodeVulnerability> = by.into_values().collect();
    out.sort_by(|a, b| model::severity_rank(&b.vulnerability.severity).cmp(&model::severity_rank(&a.vulnerability.severity)).then(b.last_seen.cmp(&a.last_seen)));
    Ok(out)
}

fn default_range(r: Option<TimeRange>) -> TimeRange {
    r.unwrap_or_else(|| {
        let to = now_ms();
        TimeRange { from: to - 7 * DAY_MS, to }
    })
}

#[derive(Serialize, ToSchema)]
pub struct RuntimeCodeVulnerabilityPage {
    pub total: usize,
    pub vulnerabilities: Vec<RuntimeCodeVulnerability>,
}

#[utoipa::path(post, path = "/api/v1/code-security/runtime-code-vulnerabilities", request_body = IastRequest, responses((status = 200, body = RuntimeCodeVulnerabilityPage)), tag = "code-security")]
pub async fn list_iast(State(st): State<AppState>, OrgId(org): OrgId, Json(req): Json<IastRequest>) -> ApiResult<RuntimeCodeVulnerabilityPage> {
    if let Some(range) = &req.range {
        range.validate()?;
    }
    let c = &req.filter;
    let rows: Vec<RuntimeCodeVulnerability> = iast_vulnerabilities(&st, &org, req.range)
        .await?
        .into_iter()
        .filter(|v| {
            status_ok(c, &v.status)
                && c.severity_ok(&v.vulnerability.severity)
                && (c.service.is_empty() || v.services.contains(&c.service))
                && c.text_ok(&[&v.vulnerability.title, &v.vulnerability.path, &v.vulnerability.method, &v.services.join(" ")])
        })
        .collect();
    let (total, vulnerabilities) = c.page(rows);
    Ok(Json(RuntimeCodeVulnerabilityPage { total, vulnerabilities }))
}

// ================================================================ summary

#[derive(Serialize, ToSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct SeverityCounts {
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub unknown: usize,
}

impl SeverityCounts {
    fn add(&mut self, s: &str) {
        match s {
            "critical" => self.critical += 1,
            "high" => self.high += 1,
            "medium" => self.medium += 1,
            "low" => self.low += 1,
            _ => self.unknown += 1,
        }
    }
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupCount {
    pub name: String,
    pub count: usize,
    pub critical: usize,
    pub high: usize,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DayCount {
    pub day: i64,
    pub libraries: usize,
    pub code: usize,
    pub secrets: usize,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeSecuritySummary {
    pub libraries: SeverityCounts,
    pub code: SeverityCounts,
    pub runtime_code: SeverityCounts,
    pub secrets: SeverityCounts,
    pub iac: SeverityCounts,
    /// Library vulnerabilities by stage: on the default branch, loaded in production, with a fix.
    pub in_repositories: usize,
    pub in_production: usize,
    pub fixable: usize,
    pub repositories_analyzed: usize,
    pub services_analyzed: usize,
    /// Advisories published in the last 30 days for packages in use, and how many affect the org.
    pub emerging: Vec<AdvisorySummary>,
    pub by_service: Vec<GroupCount>,
    pub by_repository: Vec<GroupCount>,
    pub history: Vec<DayCount>,
}

fn group(list: impl Iterator<Item = (String, String)>) -> Vec<GroupCount> {
    let mut m: BTreeMap<String, GroupCount> = BTreeMap::new();
    for (name, sev) in list {
        if name.is_empty() {
            continue;
        }
        let g = m.entry(name.clone()).or_insert(GroupCount { name, count: 0, critical: 0, high: 0 });
        g.count += 1;
        g.critical += usize::from(sev == "critical");
        g.high += usize::from(sev == "high");
    }
    let mut v: Vec<GroupCount> = m.into_values().collect();
    v.sort_by_key(|g| std::cmp::Reverse((g.critical, g.high, g.count)));
    v.truncate(10);
    v
}

#[utoipa::path(get, path = "/api/v1/code-security/summary", responses((status = 200, body = CodeSecuritySummary)), tag = "code-security")]
pub async fn summary(State(st): State<AppState>, OrgId(org): OrgId) -> ApiResult<CodeSecuritySummary> {
    let libs: Vec<LibraryVulnerability> = library_vulnerabilities(&st, &org).await?.into_iter().filter(|v| v.status == "open").collect();
    let findings: Vec<StaticFinding> = static_findings(&st, &org, None, false).await?;
    let iast = iast_vulnerabilities(&st, &org, None).await.unwrap_or_default();
    let mut s = CodeSecuritySummary {
        libraries: SeverityCounts::default(),
        code: SeverityCounts::default(),
        runtime_code: SeverityCounts::default(),
        secrets: SeverityCounts::default(),
        iac: SeverityCounts::default(),
        in_repositories: libs.iter().filter(|v| !v.repositories.is_empty()).count(),
        in_production: libs.iter().filter(|v| v.in_production).count(),
        fixable: libs.iter().filter(|v| v.fixed.is_some()).count(),
        repositories_analyzed: 0,
        services_analyzed: 0,
        emerging: vec![],
        by_service: group(libs.iter().flat_map(|v| v.services.iter().map(|x| (x.clone(), v.severity.clone())))),
        by_repository: group(libs.iter().flat_map(|v| v.repositories.iter().map(|x| (x.clone(), v.severity.clone()))).chain(
            findings.iter().filter(|f| f.status == "open").map(|f| (f.repository.clone(), f.severity.clone())),
        )),
        history: vec![],
    };
    for v in &libs {
        s.libraries.add(&v.severity);
    }
    for v in iast.iter().filter(|v| v.status == "open") {
        s.runtime_code.add(&v.vulnerability.severity);
    }
    for f in findings.iter().filter(|f| f.status == "open") {
        match f.kind.as_str() {
            "secret" => s.secrets.add(&f.severity),
            "iac" => s.iac.add(&f.severity),
            _ => s.code.add(&f.severity),
        }
    }
    let (services, repos): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(DISTINCT service) FROM cs_libraries WHERE org_id = $1 AND source = 'runtime'), \
         (SELECT count(DISTINCT repository) FROM cs_scans WHERE org_id = $1 AND repository <> '')",
    )
    .bind(&org)
    .fetch_one(&st.postgres)
    .await?;
    s.services_analyzed = services as usize;
    s.repositories_analyzed = repos as usize;
    // Open items per day of the last 30: those seen by then and not resolved before.
    let today = now_ms() / DAY_MS * DAY_MS;
    for d in (0..30).rev() {
        let day = today - d * DAY_MS;
        let end = day + DAY_MS;
        s.history.push(DayCount {
            day,
            libraries: libs.iter().filter(|v| v.first_seen < end).count(),
            code: findings.iter().filter(|f| f.kind != "secret" && f.first_seen < end && f.resolved_at.is_none_or(|r| r >= end)).count(),
            secrets: findings.iter().filter(|f| f.kind == "secret" && f.first_seen < end && f.resolved_at.is_none_or(|r| r >= end)).count(),
        });
    }
    // Emerging: recent advisories on packages the org uses.
    let impacted: HashSet<&str> = libs.iter().map(|v| v.advisory_id.as_str()).collect();
    let recent: Vec<AdvisoryListRow> = sqlx::query_as(
        "SELECT a.id, a.aliases, a.summary, a.severity, a.score, (EXTRACT(EPOCH FROM a.published) * 1000)::bigint, array_agg(DISTINCT p.package), array_agg(DISTINCT p.ecosystem) \
         FROM cs_advisories a JOIN cs_advisory_packages p ON p.advisory_id = a.id \
         WHERE a.withdrawn IS NULL AND a.published > now() - interval '30 days' AND a.severity IN ('critical', 'high') \
         AND EXISTS (SELECT 1 FROM cs_libraries l WHERE l.org_id = $1 AND l.ecosystem = p.ecosystem AND l.name = p.package) \
         GROUP BY a.id ORDER BY a.published DESC LIMIT 10",
    )
    .bind(&org)
    .fetch_all(&st.postgres)
    .await?;
    s.emerging = recent
        .into_iter()
        .map(|(id, aliases, summary, severity, score, published, packages, ecosystems)| AdvisorySummary {
            impacted: impacted.contains(id.as_str()),
            cve: model::cve_of(&id, &aliases),
            id,
            aliases,
            summary,
            severity,
            score: score.map(|x| (x as f64 * 10.0).round() / 10.0),
            packages,
            ecosystems,
            published,
        })
        .collect();
    Ok(Json(s))
}

// ================================================================ repositories, inventory, rules, PRs

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RepositorySummary {
    pub repository: String,
    pub code_vulnerabilities: usize,
    pub code_violations: usize,
    pub library_vulnerabilities: usize,
    pub libraries: usize,
    pub secrets: usize,
    pub iac_violations: usize,
    pub last_scan: Option<i64>,
    pub last_branch: String,
    pub last_commit: String,
    /// github | gitlab | bitbucket | git
    pub provider: String,
    /// The repository's page ('' when its name isn't a URL).
    pub url: String,
    /// Its results are imported from GitLab's Vulnerability Report.
    pub gitlab_import: bool,
}

/// The host of the org's GitLab connection (its self-managed instance).
async fn gitlab_hosts(st: &AppState, org: &str) -> Result<Vec<String>, ApiError> {
    let urls: Vec<String> = sqlx::query_scalar("SELECT base_url FROM gitlab_ci_connections WHERE org_id = $1").bind(org).fetch_all(&st.postgres).await?;
    Ok(urls.iter().map(|u| model::normalize_repo(u).to_ascii_lowercase()).collect())
}

#[utoipa::path(get, path = "/api/v1/code-security/repositories", responses((status = 200, body = Vec<RepositorySummary>)), tag = "code-security")]
pub async fn repositories(State(st): State<AppState>, OrgId(org): OrgId) -> ApiResult<Vec<RepositorySummary>> {
    let scans: Vec<(String, i64, String, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (repository) repository, (EXTRACT(EPOCH FROM received_at) * 1000)::bigint, branch, commit_sha FROM cs_scans \
         WHERE org_id = $1 AND repository <> '' AND pr_number = '' ORDER BY repository, received_at DESC",
    )
    .bind(&org)
    .fetch_all(&st.postgres)
    .await?;
    let libs: Vec<(String, i64)> = sqlx::query_as("SELECT repository, count(DISTINCT (ecosystem, name, version)) FROM cs_libraries WHERE org_id = $1 AND source <> 'runtime' GROUP BY repository").bind(&org).fetch_all(&st.postgres).await?;
    let libs: HashMap<String, i64> = libs.into_iter().collect();
    let vulns = library_vulnerabilities(&st, &org).await?;
    let findings = static_findings(&st, &org, None, false).await?;
    let imported: HashSet<String> = sqlx::query_scalar("SELECT DISTINCT repository FROM cs_scans WHERE org_id = $1 AND kind = 'gitlab'").bind(&org).fetch_all(&st.postgres).await?.into_iter().collect();
    let gitlab_hosts = gitlab_hosts(&st, &org).await?;
    let out = scans
        .into_iter()
        .map(|(repository, last, branch, commit)| {
            let (provider, url) = repository_link(&repository, &gitlab_hosts);
            let count = |kind: &str, keep: &dyn Fn(&StaticFinding) -> bool| findings.iter().filter(|f| f.repository == repository && f.kind == kind && f.status == "open" && keep(f)).count();
            let all = |_: &StaticFinding| true;
            RepositorySummary {
                code_vulnerabilities: count("sast", &|f| !f.cwes.is_empty()),
                code_violations: count("sast", &|f| f.cwes.is_empty()),
                library_vulnerabilities: vulns.iter().filter(|v| v.status == "open" && v.repositories.contains(&repository)).count(),
                libraries: libs.get(&repository).copied().unwrap_or(0) as usize,
                secrets: count("secret", &all),
                iac_violations: count("iac", &all),
                last_scan: Some(last),
                last_branch: branch,
                last_commit: commit,
                provider: provider.into(),
                url,
                gitlab_import: imported.contains(&repository),
                repository,
            }
        })
        .collect();
    Ok(Json(out))
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct InventoryRequest {
    /// static (repositories) | runtime (services)
    pub view: String,
    #[serde(flatten)]
    pub filter: CsFilter,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InventoryLibrary {
    pub ecosystem: String,
    pub language: String,
    pub name: String,
    pub version: String,
    pub licenses: Vec<String>,
    pub vulnerabilities: usize,
    pub worst_severity: String,
    pub locations: Vec<String>,
    pub files: Vec<String>,
    pub first_seen: i64,
    pub direct: Option<bool>,
}

/// ecosystem, language, name, version, licenses, service, repository, file, first seen, direct.
type InventoryRow = (String, String, String, String, Vec<String>, String, String, String, i64, Option<bool>);

#[derive(Serialize, ToSchema)]
pub struct InventoryPage {
    pub total: usize,
    pub libraries: Vec<InventoryLibrary>,
}

#[utoipa::path(post, path = "/api/v1/code-security/inventory/libraries", request_body = InventoryRequest, responses((status = 200, body = InventoryPage)), tag = "code-security")]
pub async fn inventory_libraries(State(st): State<AppState>, OrgId(org): OrgId, Json(req): Json<InventoryRequest>) -> ApiResult<InventoryPage> {
    let runtime = req.view == "runtime";
    let rows: Vec<InventoryRow> = sqlx::query_as(
        "SELECT ecosystem, language, name, version, licenses, service, repository, file, (EXTRACT(EPOCH FROM first_seen) * 1000)::bigint, direct \
         FROM cs_libraries WHERE org_id = $1 AND (source = 'runtime') = $2",
    )
    .bind(&org)
    .bind(runtime)
    .fetch_all(&st.postgres)
    .await?;
    let vulns = library_vulnerabilities(&st, &org).await?;
    let mut by: BTreeMap<(String, String, String), InventoryLibrary> = BTreeMap::new();
    for (ecosystem, language, name, version, licenses, service, repository, file, first, direct) in rows {
        let e = by.entry((ecosystem.clone(), name.clone(), version.clone())).or_insert_with(|| {
            let vs: Vec<&LibraryVulnerability> = vulns.iter().filter(|v| v.ecosystem == ecosystem && v.package == name && v.version == version && v.status == "open").collect();
            InventoryLibrary {
                worst_severity: vs.iter().map(|v| v.severity.as_str()).max_by_key(|s| model::severity_rank(s)).unwrap_or("").to_string(),
                vulnerabilities: vs.len(),
                language: if language.is_empty() { model::language_of_ecosystem(&ecosystem).into() } else { language },
                ecosystem,
                name,
                version,
                licenses,
                locations: vec![],
                files: vec![],
                first_seen: first,
                direct,
            }
        });
        let loc = if runtime { service } else { repository };
        if !loc.is_empty() && !e.locations.contains(&loc) {
            e.locations.push(loc);
        }
        if !file.is_empty() && !e.files.contains(&file) {
            e.files.push(file);
        }
        e.first_seen = e.first_seen.min(first);
    }
    let c = &req.filter;
    let mut list: Vec<InventoryLibrary> = by
        .into_values()
        .filter(|l| (c.language.is_empty() || l.language == c.language) && (c.severity.is_empty() || c.severity_ok(&l.worst_severity)) && c.text_ok(&[&l.name, &l.version, &l.licenses.join(" ")]))
        .collect();
    list.sort_by(|a, b| b.vulnerabilities.cmp(&a.vulnerabilities).then(a.name.cmp(&b.name)));
    let (total, libraries) = c.page(list);
    Ok(Json(InventoryPage { total, libraries }))
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InventoryService {
    pub service: String,
    pub language: String,
    pub envs: Vec<String>,
    pub libraries: usize,
    pub vulnerabilities: SeverityCounts,
    pub runtime_code_vulnerabilities: usize,
    pub last_seen: i64,
}

#[utoipa::path(get, path = "/api/v1/code-security/inventory/services", responses((status = 200, body = Vec<InventoryService>)), tag = "code-security")]
pub async fn inventory_services(State(st): State<AppState>, OrgId(org): OrgId) -> ApiResult<Vec<InventoryService>> {
    let rows: Vec<(String, String, Vec<String>, i64, i64)> = sqlx::query_as(
        "SELECT service, max(language), array_agg(DISTINCT env), count(DISTINCT (ecosystem, name, version)), (EXTRACT(EPOCH FROM max(last_seen)) * 1000)::bigint \
         FROM cs_libraries WHERE org_id = $1 AND source = 'runtime' GROUP BY service ORDER BY service",
    )
    .bind(&org)
    .fetch_all(&st.postgres)
    .await?;
    let vulns = library_vulnerabilities(&st, &org).await?;
    let iast = iast_vulnerabilities(&st, &org, None).await.unwrap_or_default();
    Ok(Json(
        rows.into_iter()
            .map(|(service, language, envs, libraries, last_seen)| {
                let mut counts = SeverityCounts::default();
                for v in vulns.iter().filter(|v| v.status == "open" && v.services.contains(&service)) {
                    counts.add(&v.severity);
                }
                InventoryService {
                    runtime_code_vulnerabilities: iast.iter().filter(|v| v.services.contains(&service)).count(),
                    envs: envs.into_iter().filter(|e| !e.is_empty()).collect(),
                    libraries: libraries as usize,
                    vulnerabilities: counts,
                    service,
                    language,
                    last_seen,
                }
            })
            .collect(),
    ))
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuleSummary {
    pub kind: String,
    pub tool: String,
    pub rule_id: String,
    pub name: String,
    pub description: String,
    pub severity: String,
    pub cwes: Vec<String>,
    pub help_uri: String,
    pub language: String,
    pub open_findings: usize,
    pub repositories: Vec<String>,
}

/// kind, tool, rule id, name, description, severity, CWEs, help URI, language.
type RuleRow = (String, String, String, String, String, String, Vec<String>, String, String);

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct RulesRequest {
    /// sast | iac | secret
    pub kind: String,
    #[serde(flatten)]
    pub filter: CsFilter,
}

#[utoipa::path(post, path = "/api/v1/code-security/rules", request_body = RulesRequest, responses((status = 200, body = Vec<RuleSummary>)), tag = "code-security")]
pub async fn rules(State(st): State<AppState>, OrgId(org): OrgId, Json(req): Json<RulesRequest>) -> ApiResult<Vec<RuleSummary>> {
    let rows: Vec<RuleRow> =
        sqlx::query_as("SELECT kind, tool, rule_id, name, description, severity, cwes, help_uri, language FROM cs_rules WHERE org_id = $1 AND ($2 = '' OR kind = $2) ORDER BY rule_id")
            .bind(&org)
            .bind(&req.kind)
            .fetch_all(&st.postgres)
            .await?;
    let findings = static_findings(&st, &org, if req.kind.is_empty() { None } else { Some(&req.kind) }, false).await?;
    let c = &req.filter;
    let mut out: Vec<RuleSummary> = rows
        .into_iter()
        .map(|(kind, tool, rule_id, name, description, severity, cwes, help_uri, language)| {
            let mine: Vec<&StaticFinding> = findings.iter().filter(|f| f.tool == tool && f.rule_id == rule_id && f.status == "open").collect();
            let mut repositories: Vec<String> = mine.iter().map(|f| f.repository.clone()).collect::<BTreeSet<_>>().into_iter().collect();
            repositories.retain(|r| !r.is_empty());
            RuleSummary { open_findings: mine.len(), repositories, kind, tool, rule_id, name, description, severity, cwes, help_uri, language }
        })
        .filter(|r| c.severity_ok(&r.severity) && (c.language.is_empty() || r.language == c.language) && c.text_ok(&[&r.rule_id, &r.name, &r.cwes.join(" ")]))
        .collect();
    out.sort_by(|a, b| model::severity_rank(&b.severity).cmp(&model::severity_rank(&a.severity)).then(b.open_findings.cmp(&a.open_findings)).then(a.rule_id.cmp(&b.rule_id)));
    Ok(Json(out))
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestScan {
    pub repository: String,
    pub pr_number: String,
    pub branch: String,
    pub base_branch: String,
    pub commit_sha: String,
    pub received_at: i64,
    pub tool: String,
    /// Findings the pull request would introduce (not on its base branch).
    pub findings: Vec<StaticFinding>,
}

#[utoipa::path(get, path = "/api/v1/code-security/pull-requests", responses((status = 200, body = Vec<PullRequestScan>)), tag = "code-security")]
pub async fn pull_requests(State(st): State<AppState>, OrgId(org): OrgId) -> ApiResult<Vec<PullRequestScan>> {
    let scans: Vec<(String, String, String, String, String, i64, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (repository, pr_number) repository, pr_number, branch, base_branch, commit_sha, (EXTRACT(EPOCH FROM received_at) * 1000)::bigint, tool \
         FROM cs_scans WHERE org_id = $1 AND pr_number <> '' ORDER BY repository, pr_number, received_at DESC",
    )
    .bind(&org)
    .fetch_all(&st.postgres)
    .await?;
    let mut findings = static_findings(&st, &org, None, true).await?;
    let mut out: Vec<PullRequestScan> = scans
        .into_iter()
        .map(|(repository, pr_number, branch, base_branch, commit_sha, received_at, tool)| {
            let (mine, rest): (Vec<StaticFinding>, Vec<StaticFinding>) = std::mem::take(&mut findings).into_iter().partition(|f| f.repository == repository && f.pr_number == pr_number);
            findings = rest;
            PullRequestScan { repository, pr_number, branch, base_branch, commit_sha, received_at, tool, findings: mine }
        })
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.received_at));
    Ok(Json(out))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TriageRequest {
    /// `vuln:<advisory>:<ecosystem>:<package>`, `finding:<id>`, `iast:<hash>`, `api-finding:…` (App & API
    /// Protection) or `workload-finding:<rule>:<resource>` (Workload Protection).
    pub key: String,
    /// open | muted
    pub status: String,
    #[serde(default)]
    pub reason: String,
}

#[utoipa::path(post, path = "/api/v1/code-security/triage", request_body = TriageRequest, responses((status = 204)), tag = "code-security")]
pub async fn triage(State(st): State<AppState>, Writer(ctx): Writer, Json(req): Json<TriageRequest>) -> Result<StatusCode, ApiError> {
    if !["open", "muted"].contains(&req.status.as_str()) {
        return Err(ApiError::BadRequest("status must be open or muted".into()));
    }
    // Cloud Security's account scan findings keep their mute on the finding (as Datadog's findings API does).
    if let Some(id) = req.key.strip_prefix("posture:") {
        let mute = (req.status == "muted").then_some(("OTHER", req.reason.as_str(), None));
        if crate::posture::store::set_mute(&st.postgres, &ctx.org_id, &[id.to_string()], mute, &ctx.name).await? == 0 {
            return Err(ApiError::NotFound("finding not found".into()));
        }
        return Ok(StatusCode::NO_CONTENT);
    }
    let known = ["vuln:", "finding:", "iast:", "api-finding:", "workload-finding:", "misconfig:"];
    if !known.iter().any(|p| req.key.starts_with(p)) || req.key.len() > 512 {
        return Err(ApiError::BadRequest("unknown key".into()));
    }
    sqlx::query(
        "INSERT INTO cs_triage (org_id, key, status, reason, updated_by) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (org_id, key) DO UPDATE SET status = EXCLUDED.status, reason = EXCLUDED.reason, updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(&ctx.org_id)
    .bind(&req.key)
    .bind(&req.status)
    .bind(&req.reason)
    .bind(&ctx.user_id)
    .execute(&st.postgres)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeSecuritySetup {
    pub runtime_services: usize,
    pub repositories_with_libraries: usize,
    pub repositories_with_code_scans: usize,
    pub iast_services: usize,
    pub advisories: usize,
    pub osv_enabled: bool,
    pub last_osv_check: Option<i64>,
}

#[utoipa::path(get, path = "/api/v1/code-security/setup", responses((status = 200, body = CodeSecuritySetup)), tag = "code-security")]
pub async fn setup(State(st): State<AppState>, OrgId(org): OrgId) -> ApiResult<CodeSecuritySetup> {
    let (runtime, static_repos, code_repos): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(DISTINCT service) FROM cs_libraries WHERE org_id = $1 AND source = 'runtime'), \
         (SELECT count(DISTINCT repository) FROM cs_libraries WHERE org_id = $1 AND source <> 'runtime'), \
         (SELECT count(*) FROM (SELECT repository FROM cs_scans WHERE org_id = $1 AND kind = 'sarif' UNION SELECT repository FROM cs_findings WHERE org_id = $1 AND source = 'gitlab') r)",
    )
    .bind(&org)
    .fetch_one(&st.postgres)
    .await?;
    let (advisories, last): (i64, Option<i64>) =
        sqlx::query_as("SELECT (SELECT count(*) FROM cs_advisories), (SELECT (EXTRACT(EPOCH FROM max(checked_at)) * 1000)::bigint FROM cs_osv_packages)").fetch_one(&st.postgres).await?;
    let iast = iast_vulnerabilities(&st, &org, None).await.unwrap_or_default();
    let iast_services: HashSet<&String> = iast.iter().flat_map(|v| v.services.iter()).collect();
    Ok(Json(CodeSecuritySetup {
        runtime_services: runtime as usize,
        repositories_with_libraries: static_repos as usize,
        repositories_with_code_scans: code_repos as usize,
        iast_services: iast_services.len(),
        advisories: advisories as usize,
        osv_enabled: st.config.osv_url.is_some(),
        last_osv_check: last,
    }))
}

/// Code Security's import from GitLab: whether the GitLab connection imports its scanners' results, and each
/// project's last import.
#[utoipa::path(get, path = "/api/v1/code-security/gitlab", responses((status = 200, body = crate::gitlab::security::GitlabImportStatus)), tag = "code-security")]
pub async fn gitlab_import(State(st): State<AppState>, OrgId(org): OrgId) -> ApiResult<crate::gitlab::security::GitlabImportStatus> {
    Ok(Json(crate::gitlab::security::status(&st, &org).await?))
}

// ================================================================ demo

/// A fictional advisory against a fictional package, for the demo: id, CVE, summary, CVSS vector,
/// CWE, ecosystem, package, introduced, fixed, days since published.
pub(crate) type DemoAdvisory<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, &'a str, &'a str, &'a str, &'a str, i64);

pub(crate) fn demo_advisory((id, cve, summary, vector, cwe, ecosystem, package, introduced, fixed, days_ago): DemoAdvisory) -> model::Advisory {
    let score = model::cvss3_score(vector);
    model::Advisory {
        id: id.into(),
        aliases: vec![cve.into()],
        summary: summary.into(),
        details: format!("{summary}. Versions from {introduced} up to (not including) {fixed} are affected; upgrade to {fixed} or later. This is a fictional advisory of the ObserveCraft demo."),
        severity: score.map(model::severity_of_score).unwrap_or("unknown").into(),
        score,
        vector: vector.into(),
        cwes: vec![cwe.into()],
        refs: vec![AdvisoryRef { kind: "ADVISORY".into(), url: format!("https://advisories.example.com/{id}") }],
        published: Some(now_ms() - days_ago * DAY_MS),
        modified: Some(now_ms() - days_ago * DAY_MS),
        withdrawn: None,
        packages: vec![model::AdvisoryPackage {
            ecosystem: ecosystem.into(),
            package: package.into(),
            ranges: vec![AffectedRange { introduced: introduced.into(), fixed: fixed.into(), ..Default::default() }],
            versions: vec![],
            fixed: fixed.into(),
        }],
    }
}

const DEMO_SARIF_REPO: &str = "github.com/example-org/storefront";

/// The demo org's Code Security data: libraries of the demo services and repositories, fictional
/// advisories on fictional packages, and SARIF scans of the demo repositories (one of them a pull
/// request). Idempotent.
pub async fn seed_demo(st: &AppState, org: &str) -> Result<(), ApiError> {
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM cs_scans WHERE org_id = $1").bind(org).fetch_one(&st.postgres).await?;
    if n > 0 {
        return Ok(());
    }
    let n3 = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H";
    let advisories = [
        demo_advisory(("OCSA-DEMO-2026-0001", "CVE-2026-90001", "example-http-server: Digest authenticator accepts unknown users", "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:N", "CWE-287", "Maven", "com.example.web:http-server-core", "11.0.0", "11.0.22", 160)),
        demo_advisory(("OCSA-DEMO-2026-0002", "CVE-2026-90002", "example-http-server: HTTP/2 request headers not validated", "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:N", "CWE-20", "Maven", "com.example.web:http-server-core", "11.0.0", "11.0.15", 90)),
        demo_advisory(("OCSA-DEMO-2026-0003", "CVE-2026-90003", "example-json: polymorphic type validator bypass allows arbitrary class instantiation", "CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:H/I:H/A:H", "CWE-502", "Maven", "com.example.json:json-databind", "2.0.0", "2.19.4", 21)),
        demo_advisory(("OCSA-DEMO-2026-0004", "CVE-2026-90004", "example-json: unbounded token growth in the data input parser", "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H", "CWE-400", "Maven", "com.example.json:json-core", "2.0.0", "2.19.3", 12)),
        demo_advisory(("OCSA-DEMO-2026-0005", "CVE-2026-90005", "@example/session: session fixation through crafted cookies", "CVSS:3.1/AV:N/AC:L/PR:N/UI:R/S:U/C:H/I:L/A:N", "CWE-384", "npm", "@example/session", "1.0.0", "1.4.2", 45)),
        demo_advisory(("OCSA-DEMO-2026-0006", "CVE-2026-90006", "example-yaml: arbitrary code execution when loading untrusted documents", n3, "CWE-94", "PyPI", "example-yaml", "5.0", "6.0.1", 6)),
        demo_advisory(("OCSA-DEMO-2026-0007", "CVE-2026-90007", "Example.Http.Client: response splitting via redirect headers", "CVSS:3.1/AV:N/AC:H/PR:N/UI:R/S:U/C:L/I:L/A:N", "CWE-113", "NuGet", "example.http.client", "3.0.0", "3.2.5", 70)),
        demo_advisory(("OCSA-DEMO-2026-0008", "CVE-2026-90008", "example.com/grpc-gateway: path traversal in static file handler", "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:N/A:N", "CWE-22", "Go", "example.com/grpc-gateway", "1.0.0", "1.8.3", 30)),
    ];
    for a in &advisories {
        store_advisory(&st.postgres, AdvisoryWrite(a, "demo")).await?;
    }
    let lib = |eco: &str, name: &str, version: &str, file: &str| Library { ecosystem: eco.into(), name: name.into(), version: version.into(), direct: Some(true), file: file.into(), ..Default::default() };
    let java = [lib("Maven", "com.example.web:http-server-core", "11.0.9", "pom.xml"), lib("Maven", "com.example.json:json-databind", "2.19.2", "pom.xml"), lib("Maven", "com.example.json:json-core", "2.19.2", "pom.xml"), lib("Maven", "com.example.logging:log-core", "3.4.1", "pom.xml")];
    let node = [lib("npm", "@example/session", "1.3.0", "package-lock.json"), lib("npm", "@example/router", "4.2.0", "package-lock.json")];
    let python = [lib("PyPI", "example-yaml", "5.4.1", "requirements.txt"), lib("PyPI", "example-http", "2.31.0", "requirements.txt")];
    let dotnet = [lib("NuGet", "example.http.client", "3.1.0", "Catalog.csproj")];
    let go = [lib("Go", "example.com/grpc-gateway", "1.7.0", "go.mod")];
    let runtime: [(&str, &str, &str, &[Library]); 5] =
        [("storefront-api", "prod", "java", &java), ("api-gateway", "prod", "nodejs", &node), ("billing", "prod", "python", &python), ("catalog-service", "prod", "dotnet", &dotnet), ("order-service", "staging", "go", &go)];
    for (service, env, lang, libs) in runtime {
        let ctx = ScanContext { service: service.into(), env: env.into(), ..Default::default() };
        store_libraries(st, org, "runtime", &ctx, lang, libs, false).await?;
    }
    let repos: [(&str, &[Library]); 4] = [
        (DEMO_SARIF_REPO, &java),
        ("github.com/example-org/api-gateway", &node),
        ("github.com/example-org/billing", &python),
        ("github.com/example-org/order-service", &go),
    ];
    for (repo, libs) in repos {
        let ctx = ScanContext { repository: repo.into(), branch: "main".into(), commit_sha: "4f2a9c1".into(), ..Default::default() };
        store_libraries(st, org, "static", &ctx, "", libs, false).await?;
        store_scan(st, org, &crate::auth::crypto::random_token("scan_"), "sbom", "datadog-ci", &ctx, libs.len()).await?;
    }
    let sarif = |results: Value, rules: Value, tool: &str| json!({ "version": "2.1.0", "runs": [{ "tool": { "driver": { "name": tool, "rules": rules } }, "results": results }] });
    let result = |rule: &str, file: &str, line: i64, msg: &str, snippet: &str| {
        json!({ "ruleId": rule, "message": { "text": msg }, "locations": [{ "physicalLocation": { "artifactLocation": { "uri": file }, "region": { "startLine": line, "snippet": { "text": snippet } } } }] })
    };
    let rule = |id: &str, name: &str, tags: &[&str], desc: &str| json!({ "id": id, "shortDescription": { "text": name }, "fullDescription": { "text": desc }, "properties": { "tags": tags } });
    let code = sarif(
        json!([
            result("python-security/variable-sql-statement-injection", "billing/coupons/validators.py", 138, "SQL statement built from user input", "admin_query = f\"SELECT * FROM coupons WHERE {custom_filter}\""),
            result("java-security/path-traversal", "src/main/java/com/example/storefront/AssetController.java", 61, "File path built from a request parameter", "Files.readAllBytes(Paths.get(baseDir, name))"),
            result("java-best-practices/avoid-printstacktrace", "src/main/java/com/example/storefront/CartService.java", 112, "Use a logger instead of printStackTrace", "e.printStackTrace();"),
        ]),
        json!([
            rule("python-security/variable-sql-statement-injection", "Potential SQL injection", &["DATADOG_RULE_TYPE:STATIC_ANALYSIS", "DATADOG_SEVERITY:CRITICAL", "CWE:89", "DATADOG_LANGUAGE:PYTHON"], "SQL built by string formatting from variables can be injected; use query parameters."),
            rule("java-security/path-traversal", "Path traversal", &["DATADOG_RULE_TYPE:STATIC_ANALYSIS", "DATADOG_SEVERITY:ERROR", "CWE:22", "DATADOG_LANGUAGE:JAVA"], "File paths built from request input can escape the intended directory."),
            rule("java-best-practices/avoid-printstacktrace", "Avoid printStackTrace", &["DATADOG_RULE_TYPE:STATIC_ANALYSIS", "DATADOG_SEVERITY:NOTICE", "DATADOG_LANGUAGE:JAVA"], "Stack traces printed to stderr bypass logging."),
        ]),
        "datadog-static-analyzer",
    );
    let secrets = sarif(
        json!([result("secrets/example-payments-api-key", "docs/README.md", 54, "Payments API key committed in the repository", "PAYMENTS_KEY=pk_live_EXAMPLE…")]),
        json!([rule("secrets/example-payments-api-key", "Payments API key", &["DATADOG_RULE_TYPE:SECRET", "DATADOG_SEVERITY:CRITICAL"], "Matches an API key of the example payments provider.")]),
        "datadog-static-analyzer",
    );
    let iac = sarif(
        json!([
            result("CKV_AWS_28", "infra/dynamodb.tf", 139, "aws_dynamodb_table.orders has no point-in-time recovery", "resource \"aws_dynamodb_table\" \"orders\" {"),
            result("CKV_AWS_20", "infra/s3.tf", 12, "aws_s3_bucket.assets allows public read", "acl = \"public-read\""),
        ]),
        json!([
            {"id": "CKV_AWS_28", "shortDescription": {"text": "DynamoDB point-in-time recovery disabled"}, "defaultConfiguration": {"level": "warning"}, "properties": {"tags": ["CWE:693"]}},
            {"id": "CKV_AWS_20", "shortDescription": {"text": "S3 bucket is publicly readable"}, "defaultConfiguration": {"level": "error"}, "properties": {"security-severity": "9.1", "tags": ["CWE:284"]}}
        ]),
        "Checkov",
    );
    let main = ScanContext { repository: DEMO_SARIF_REPO.into(), branch: "main".into(), commit_sha: "4f2a9c1".into(), ..Default::default() };
    for report in [&code, &secrets, &iac] {
        store_sarif(st, org, &main, report).await?;
    }
    let pr = ScanContext { pr_number: "418".into(), branch: "feature/gift-cards".into(), base_branch: "main".into(), commit_sha: "b71e0d3".into(), ..main.clone() };
    let pr_code = sarif(
        json!([result("java-security/sql-injection", "src/main/java/com/example/storefront/GiftCardDao.java", 37, "SQL statement built from user input", "\"SELECT * FROM gift_cards WHERE code = '\" + code + \"'\"")]),
        json!([rule("java-security/sql-injection", "SQL injection", &["DATADOG_RULE_TYPE:STATIC_ANALYSIS", "DATADOG_SEVERITY:CRITICAL", "CWE:89", "DATADOG_LANGUAGE:JAVA"], "Concatenated SQL can be injected.")]),
        "datadog-static-analyzer",
    );
    store_sarif(st, org, &pr, &pr_code).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iast_spans_are_found_through_the_attribute_key_index() {
        assert!(IAST_SPANS.contains("WHERE mapContains(SpanAttributes, '_dd.iast.json')"));
        // The index lets through granules without the key (its false positives repeat: many granules have the same keys),
        // so the keys alone are read first, not every attribute's value.
        assert!(IAST_SPANS.starts_with("PREWHERE has(SpanAttributes.keys, '_dd.iast.json')"));
    }

    /// The spans' vulnerabilities are read, and the default week only once for the pages that show it. Live.
    #[tokio::test]
    async fn iast_vulnerabilities_are_read_from_spans_and_cached() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "iast").await;
        let insert = |span: &'static str, hash: u32| {
            let json = serde_json::json!({"sources": [], "vulnerabilities": [{"type": "SQL_INJECTION", "hash": hash, "evidence": {"value": "SELECT 1"}, "location": {"path": "orders.js", "line": 7}}]}).to_string();
            let sql = "INSERT INTO otel.otel_traces (Timestamp, TraceId, SpanId, SpanName, ServiceName, ResourceAttributes, SpanAttributes) \
                       SELECT now64(9) - INTERVAL 1 MINUTE, ?, ?, 'POST /orders', 'order-service', map('oc.org_id', ?, 'deployment.environment', 'prod'), map('_dd.iast.json', ?)";
            st.clickhouse.query(sql).bind(format!("{org}-{span}")).bind(span).bind(&org).bind(json).execute()
        };
        insert("a", 1001).await.unwrap();
        let read = iast_vulnerabilities(st, &org, None).await.unwrap();
        assert_eq!(read.iter().map(|v| (v.services.clone(), v.count)).collect::<Vec<_>>(), [(vec!["order-service".to_string()], 1)]);
        insert("b", 1002).await.unwrap();
        assert_eq!(iast_vulnerabilities(st, &org, None).await.unwrap().len(), 1, "cached");
        let now = now_ms();
        assert_eq!(iast_vulnerabilities(st, &org, Some(TimeRange { from: now - DAY_MS, to: now })).await.unwrap().len(), 2, "a chosen range is read");
    }

    /// A version nobody uses any more isn't due again every day forever: its match is dropped, so the pass goes quiet.
    #[tokio::test]
    async fn matches_of_versions_no_longer_used_are_dropped() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let pg = &states[0].postgres;
        let version = crate::test_support::org("9.9");
        sqlx::query("INSERT INTO cs_matched_versions (ecosystem, package, version, matched_at) VALUES ('npm', 'example-gone', $1, now() - interval '30 days')").bind(&version).execute(pg).await.unwrap();
        while match_due_versions(pg).await.unwrap() > 0 {}
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM cs_matched_versions WHERE version = $1").bind(&version).fetch_one(pg).await.unwrap();
        assert_eq!(left, 0);
    }

    /// The matching pass skips its scan of every package while no package came or went, no match was dropped
    /// (an advisory changed) and no match is due again. Live: skipped unless OC_TEST_POSTGRES_URL and
    /// OC_TEST_CLICKHOUSE_URL are set.
    #[tokio::test]
    async fn the_matching_scan_runs_only_when_its_inputs_changed() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "matchsig").await;
        while match_due_versions(&st.postgres).await.unwrap() > 0 {}
        let before = match_inputs(&st.postgres).await.unwrap();
        assert!(!matching_due(Some(before), before));
        sqlx::query("INSERT INTO csm_packages (org_id, entity_id, ecosystem, name, version) VALUES ($1, 'sha256:abc', 'Alpine:v3.19', 'example-musl', '1.2.4-r2')")
            .bind(&org)
            .execute(&st.postgres)
            .await
            .unwrap();
        // The statistics counters are flushed when the inserting session goes idle.
        let mut after = match_inputs(&st.postgres).await.unwrap();
        for _ in 0..50 {
            if after != before {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            after = match_inputs(&st.postgres).await.unwrap();
        }
        assert!(matching_due(Some(before), after));
        assert!(matching_due(None, after), "the first pass always runs");
    }

    #[test]
    fn filters_page_and_match_text() {
        let f = CsFilter { query: "json core".into(), severity: vec!["HIGH".into()], limit: 2, offset: 1, ..Default::default() };
        assert!(f.text_ok(&["com.example.json:json-core", "x"]));
        assert!(!f.text_ok(&["com.example.json:json-databind"]));
        assert!(f.severity_ok("high") && !f.severity_ok("low"));
        assert_eq!(f.page(vec![1, 2, 3, 4]), (4, vec![2, 3]));
        assert!(status_ok(&CsFilter::default(), "open") && !status_ok(&CsFilter::default(), "muted"));
    }

    #[test]
    fn production_envs() {
        assert!(is_production("prod") && is_production("Production") && !is_production("staging"));
    }

    #[test]
    fn groups_rank_by_critical_then_high() {
        let g = group([("a", "high"), ("b", "critical"), ("a", "high"), ("", "critical")].into_iter().map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(g.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["b", "a"]);
    }

    /// The datadog-ci SBOM upload, an advisory and two SARIF scans, end to end against Postgres and
    /// the Datadog-compatible route (skipped without a live database).
    #[tokio::test]
    async fn sbom_and_sarif_uploads_become_vulnerabilities_and_findings() {
        use crate::routes::datadog_api::replay::TestServer;
        let Some(s) = TestServer::start("code-security").await else { return };
        let http = reqwest::Client::new();
        let sbom = json!({ "data": { "type": "scarequests", "attributes": {
            "commit": { "sha": "abc1234", "branch": "main" }, "repository": { "url": "git@github.com:example-org/shop.git" }, "tags": {},
            "dependencies": [{ "name": "core", "group": "org.example", "version": "1.1.0", "language": "jvm", "purl": "pkg:maven/org.example/core@1.1.0" }]
        } } });
        let res = http.post(format!("{}/api/v2/static-analysis-sca/dependencies", s.base)).header("dd-api-key", &s.api_key).header("dd-application-key", &s.app_key).json(&sbom).send().await.unwrap();
        assert_eq!(res.status(), 202, "{}", res.text().await.unwrap_or_default());
        let adv = demo_advisory(("OCSA-TEST-0001", "CVE-2026-99999", "core: flaw", "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H", "CWE-20", "Maven", "org.example:core", "1.0.0", "1.2.0", 3));
        store_advisory(&s.st.postgres, AdvisoryWrite(&adv, "demo")).await.unwrap();
        while match_due_versions(&s.st.postgres).await.unwrap() > 0 {}
        let vulns: Vec<LibraryVulnerability> = library_vulnerabilities(&s.st, &s.org).await.unwrap().into_iter().filter(|v| v.advisory_id == "OCSA-TEST-0001").collect();
        assert_eq!(vulns.len(), 1);
        assert_eq!((vulns[0].repositories[0].as_str(), vulns[0].fixed.as_deref(), vulns[0].severity.as_str()), ("github.com/example-org/shop", Some("1.2.0"), "critical"));

        let ctx = ScanContext { repository: "github.com/example-org/shop".into(), branch: "main".into(), ..Default::default() };
        let report = |rule: &str| json!({ "runs": [{ "tool": { "driver": { "name": "semgrep" } }, "results": [{ "ruleId": rule, "level": "error", "message": { "text": "x" },
            "locations": [{ "physicalLocation": { "artifactLocation": { "uri": "a.py" }, "region": { "startLine": 3 } } }] }] }] });
        store_sarif(&s.st, &s.org, &ctx, &report("rule-a")).await.unwrap();
        store_sarif(&s.st, &s.org, &ctx, &report("rule-b")).await.unwrap();
        let open: Vec<StaticFinding> = static_findings(&s.st, &s.org, Some("sast"), false).await.unwrap();
        let state = |rule: &str| open.iter().find(|f| f.rule_id == rule).map(|f| f.status.clone());
        // The second scan of the branch no longer reports rule-a: resolved.
        assert_eq!((state("rule-a").as_deref(), state("rule-b").as_deref()), (Some("resolved"), Some("open")));
        // A pull request scan records only what it would add.
        let pr = ScanContext { pr_number: "7".into(), branch: "feature".into(), ..ctx.clone() };
        store_sarif(&s.st, &s.org, &pr, &report("rule-b")).await.unwrap();
        store_sarif(&s.st, &s.org, &pr, &report("rule-c")).await.unwrap();
        let prs = static_findings(&s.st, &s.org, None, true).await.unwrap();
        assert_eq!(prs.iter().map(|f| f.rule_id.as_str()).collect::<Vec<_>>(), vec!["rule-c"]);
        // Read again with another severity, its matches stand; with other ranges, they are computed again.
        let matches = || async { sqlx::query_scalar::<_, i64>("SELECT count(*) FROM cs_version_matches WHERE advisory_id = 'OCSA-TEST-0001'").fetch_one(&s.st.postgres).await.unwrap() };
        let mut again = adv.clone();
        again.severity = "low".into();
        store_advisory(&s.st.postgres, AdvisoryWrite(&again, "demo")).await.unwrap();
        assert_eq!(matches().await, 1);
        again.packages[0].ranges[0].fixed = "1.3.0".into();
        store_advisory(&s.st.postgres, AdvisoryWrite(&again, "demo")).await.unwrap();
        assert_eq!(matches().await, 0);
        // Advisories are shared by every org of the database: leave none behind.
        sqlx::query("DELETE FROM cs_advisories WHERE id = 'OCSA-TEST-0001'").execute(&s.st.postgres).await.unwrap();
    }

    #[test]
    fn databases_records_of_one_vulnerability_are_merged() {
        let v = |id: &str, severity: &str, repository: &str| LibraryVulnerability {
            key: id.into(), advisory_id: id.into(), cve: Some("CVE-2026-1001".into()), aliases: vec!["CVE-2026-1001".into()], title: id.into(), severity: severity.into(), score: None, cwes: vec![],
            ecosystem: "Go".into(), language: "go".into(), package: "example.com/mux".into(), version: "1.0.0".into(), fixed: None, services: vec![], repositories: vec![repository.into()], envs: vec![],
            in_production: false, direct: None, first_seen: 5, last_seen: 9, status: "open".into(), status_reason: String::new(), sources: vec![], url: String::new(),
            occurrences: vec![Occurrence { source: "gitlab".into(), service: String::new(), env: String::new(), repository: repository.into(), branch: "main".into(), file: "go.mod".into(), dev: false, resolved: false, first_seen: 5, last_seen: 9 }],
        };
        let other = LibraryVulnerability { version: "1.1.0".into(), ..v("GHSA-1", "high", "example-org/shop") };
        let merged = merge_same_vulnerability(vec![v("GO-2026-1", "unknown", "example-org/shop"), v("GHSA-1", "high", "example-org/storefront"), other]);
        assert_eq!(merged.len(), 2, "another version is another one");
        assert_eq!((merged[0].advisory_id.as_str(), merged[0].severity.as_str(), merged[0].occurrences.len()), ("GHSA-1", "high", 2));
        assert_eq!(merged[0].aliases, ["CVE-2026-1001", "GO-2026-1"]);
        assert_eq!(merged[0].repositories, ["example-org/storefront", "example-org/shop"]);
    }

    fn finding(id: &str, source: &str, rule: &str, line: i32) -> StaticFinding {
        StaticFinding {
            id: id.into(),
            kind: "sast".into(),
            tool: if source == "gitlab" { "semgrep".into() } else { "datadog-static-analyzer".into() },
            rule_id: rule.into(),
            severity: "high".into(),
            repository: "gitlab.example.com/example-org/storefront-api".into(),
            file: "app/orders/views.py".into(),
            line,
            cwes: vec!["CWE-89".into()],
            source: source.into(),
            first_seen: 10,
            last_seen: 20,
            ..Default::default()
        }
    }

    #[test]
    fn the_same_finding_from_an_upload_and_gitlab_is_listed_once_with_both_sources() {
        let upload = finding("up1", "upload", "python-security/variable-sql-statement-injection", 41);
        let gitlab = StaticFinding { url: "https://gitlab.example.com/v/7001".into(), upstream_state: "dismissed".into(), status_reason: "False positive".into(), first_seen: 5, ..finding("gl1", "gitlab", "semgrep-sqli", 41) };
        let elsewhere = finding("gl2", "gitlab", "semgrep-sqli", 90);
        let merged = merge_static_findings(vec![upload, gitlab, elsewhere], &HashMap::new());
        assert_eq!(merged.len(), 2);
        let one = merged.iter().find(|f| f.id == "up1").unwrap();
        assert_eq!(one.sources, vec!["upload", "gitlab"]);
        assert_eq!((one.url.as_str(), one.status.as_str(), one.status_reason.as_str(), one.first_seen), ("https://gitlab.example.com/v/7001", "muted", "False positive", 5));
        let other = merged.iter().find(|f| f.id == "gl2").unwrap();
        assert_eq!((other.sources.clone(), other.status.as_str()), (vec!["gitlab".to_string()], "open"));
    }

    #[test]
    fn our_triage_wins_over_gitlabs_state_and_a_rule_named_by_gitlab_matches_without_a_cwe() {
        let upload = StaticFinding { cwes: vec![], ..finding("up1", "upload", "semgrep-sqli", 41) };
        let gitlab = StaticFinding { identifiers: vec!["semgrep-sqli".into()], cwes: vec![], upstream_state: "dismissed".into(), ..finding("gl1", "gitlab", "x", 41) };
        let triage = HashMap::from([("finding:up1".to_string(), "open".to_string())]);
        let merged = merge_static_findings(vec![upload.clone(), gitlab.clone()], &triage);
        assert_eq!((merged.len(), merged[0].status.as_str()), (1, "open"));
        // Resolved upstream, open in the upload: still open.
        let resolved = StaticFinding { resolved_at: Some(30), upstream_state: "resolved".into(), ..gitlab };
        let merged = merge_static_findings(vec![upload, resolved], &HashMap::new());
        assert_eq!((merged[0].status.as_str(), merged[0].resolved_at), ("open", None));
    }

    #[test]
    fn repositories_name_their_source_control_and_link_to_it() {
        let gitlab_hosts = vec!["gitlab.internal.example.com".to_string()];
        assert_eq!(repository_link("github.com/example-org/storefront", &gitlab_hosts), ("github", "https://github.com/example-org/storefront".to_string()));
        assert_eq!(repository_link("gitlab.com/example-org/billing", &gitlab_hosts).0, "gitlab");
        assert_eq!(repository_link("gitlab.internal.example.com/example-org/billing", &gitlab_hosts).0, "gitlab");
        assert_eq!(repository_link("bitbucket.org/example-org/billing", &gitlab_hosts).0, "bitbucket");
        assert_eq!(repository_link("git.example.com/example-org/billing", &gitlab_hosts), ("git", "https://git.example.com/example-org/billing".to_string()));
        assert_eq!(repository_link("shop", &gitlab_hosts), ("git", String::new()));
    }

    #[test]
    fn demo_advisories_are_scored() {
        let a = demo_advisory(("OCSA-DEMO-1", "CVE-1", "x", "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H", "CWE-1", "npm", "p", "1.0.0", "1.2.0", 1));
        assert_eq!((a.severity.as_str(), a.score), ("critical", Some(9.8)));
    }
}
