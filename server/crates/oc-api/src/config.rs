use std::env;

/// Process configuration, read from `OC_*` environment variables (see `.env.example`).
#[derive(Clone, Debug)]
pub struct Config {
    pub http_addr: String,
    pub clickhouse_url: String,
    pub clickhouse_user: String,
    pub clickhouse_password: String,
    /// ClickHouse cluster to create replicated, sharded tables on (unset: a single server).
    pub clickhouse_cluster: Option<String>,
    /// Replace a pre-0001_schema ClickHouse schema (deletes its telemetry).
    pub clickhouse_drop_legacy: bool,
    /// Apply migrations at startup (off when a deploy step runs `observecraft-server migrate`).
    pub run_migrations: bool,
    /// Limits on the queries an org runs, so one org can't starve the others (`OC_ORG_QUERY_*`).
    pub org_query: crate::org_limits::OrgQueryLimits,
    pub postgres_url: String,
    /// `OC_KAFKA_BROKERS`: the Kafka the intake writes to; the server reads live tail from it.
    pub kafka_brokers: Option<String>,
    /// Built web app to serve (e.g. `../web/dist`); unset in development (Vite serves it).
    pub web_dist: Option<String>,
    pub cors_origins: Vec<String>,
    /// The organization created at install time (instance admin's home org, bootstrap admin, demo data).
    pub dev_org: String,
    /// The first admin (seeded by migration 0002). Gets a one-time set-password link while nobody can sign in.
    pub dev_user: String,
    /// Account that administers the install (creates and manages organizations). Lowercased.
    pub instance_admin_email: Option<String>,
    /// Encrypts secrets at rest (TOTP seeds, OIDC client secrets). Required in production.
    pub secret_key: String,
    /// `OC_AWS_PRINCIPAL_ARN`: the AWS IAM role (or user) this install assumes customers' integration roles
    /// with; customers trust it in their role's trust policy.
    pub aws_principal_arn: Option<String>,
    /// `OC_GCP_PRINCIPAL_EMAIL`: the GCP service account this install impersonates customers' service
    /// accounts with (the STS delegate); customers grant it the Service Account Token Creator role.
    pub gcp_principal_email: Option<String>,
    /// `OC_SLACK_CLIENT_ID` / `OC_SLACK_CLIENT_SECRET`: this install's Slack app, for "Add to Slack"
    /// (OAuth). Without them workspaces are connected with the bot token of their own Slack app.
    pub slack_client_id: Option<String>,
    pub slack_client_secret: Option<String>,
    /// `OC_SLACK_SIGNING_SECRET`: verifies the interactive buttons (mute) Slack posts for this install's app.
    pub slack_signing_secret: Option<String>,
    /// `OC_SLACK_API_URL` (default `https://slack.com/api`): Slack's Web API (tests point it elsewhere).
    pub slack_api_url: String,
    /// `OC_SLACK_PUBLIC_URL` (default `OC_PUBLIC_URL`): where Slack reaches this install (commands, buttons, events,
    /// OAuth), when the UI isn't reachable from the internet and only `/api/v1/public/slack` is published.
    pub slack_public_url: String,
    /// `OC_SLACK_HOOKS_URL` (default `https://hooks.slack.com/`): the only place a Slack `response_url` may point to
    /// (tests point it elsewhere).
    pub slack_hooks_url: String,
    /// `OC_CLOUD_CRAWLERS` (default `aws,azure,gcp`): the cloud integrations whose metrics this server
    /// crawls (they publish to Kafka, so they need it) and whose bills it imports (Cloud Cost
    /// Management's `cost_bill_configs`); empty turns them off.
    pub cloud_crawlers: Vec<String>,
    /// `OC_CLOUD_CRAWL_INTERVAL_SECS` (default 600, at least 60): how often each account's region,
    /// subscription or project is read.
    pub cloud_crawl_interval_secs: i64,
    /// `OC_CLOUD_CRAWL_CONCURRENCY` (default 8): jobs one server runs at a time, per cloud.
    pub cloud_crawl_concurrency: i64,
    /// Origin users reach the web app on (SSO redirect URLs, emailed links). No trailing slash.
    pub public_url: String,
    /// `Secure` cookie flag: enable whenever the app is served over HTTPS.
    pub cookie_secure: bool,
    /// Idle session lifetime; sessions also expire 7 days after sign-in.
    pub session_hours: i64,
    /// Trust `X-Forwarded-For` for client addresses (only behind your own reverse proxy).
    pub trust_proxy: bool,
    /// Install demo users, teams and incidents into an empty org (development only).
    pub seed_demo: bool,
    /// With `seed_demo`: an ingest key of the install's org for the local data generators.
    pub demo_ingest_key: Option<String>,
    /// With `seed_demo`: an application key of the install's dev user, for generators that call the
    /// management API as an SDK would (AI Guard's evaluate endpoint).
    pub demo_app_key: Option<String>,
    /// With `seed_demo`: a local S3-compatible store (RustFS) the install's org archives logs to.
    pub demo_archive: Option<DemoArchive>,
    /// Local working files (archive download cache, search scratch space).
    pub data_dir: String,
    /// Days telemetry stays in ClickHouse (applied as table TTLs at startup).
    pub retention: Retention,
    /// Internal listener of the log indexer (Vector posts every log there).
    pub logproc_addr: String,
    /// `OC_LOG_INGEST=kafka` (the default): the server reads the log topics itself (`log_ingest`); `vector`: the
    /// earlier path, Vector posting normalized logs to the indexer.
    pub log_ingest_kafka: bool,
    /// Optional bearer token Vector must send to the log indexer.
    pub internal_token: Option<String>,
    /// Bearer token of the Cloud Security scanners (`OC_SCANNER_TOKEN`, docs/adr/0006): they claim account scans on
    /// the internal listener and receive the accounts' short-lived credentials, so scans run only when it is set.
    pub scanner_token: Option<String>,
    /// Hours between two posture scans of an account (`OC_POSTURE_SCAN_INTERVAL_HOURS`, default 24).
    pub posture_scan_interval_hours: i64,
    /// SMTP server for monitor notification emails (`smtps://user:pass@host:465`, `smtp://host:25?tls=required`).
    pub smtp_url: Option<String>,
    /// Assist's model (`OC_ASSIST_*`, see `assist::provider_from`): `Ok(None)` when not set up, `Err`
    /// when set up wrongly (the server then doesn't start).
    pub assist: Result<Option<crate::assist::llm::Provider>, String>,
    /// `OC_ASSIST_MAX_TOKENS`: the most a model turn writes (default 64000 for Anthropic, 4096 for
    /// OpenAI-compatible servers, whose context is often smaller).
    pub assist_max_tokens: Option<u32>,
    /// Organizations may point Assist at private addresses (`OC_ASSIST_ALLOW_PRIVATE`): self-hosted
    /// models on the install's network. Off for multi-tenant installs.
    pub assist_allow_private: bool,
    /// `OC_OSV_URL`: the OSV.dev API Code Security looks advisories up in (`off` or empty: no lookups,
    /// for instances without internet access).
    pub osv_url: Option<String>,
    /// `OC_KEV_URL`: CISA's Known Exploited Vulnerabilities catalog (JSON) the Security research feed
    /// reads (`off` or empty: no downloads).
    pub kev_url: Option<String>,
    /// Sender address of notification emails.
    pub smtp_from: String,
    /// Synthetic tests may reach loopback, private, link-local and other internal addresses
    /// (`OC_SYNTHETICS_ALLOW_PRIVATE`; off by default: user-chosen targets are an SSRF risk).
    pub synthetics_allow_private: bool,
    /// The browser runner for browser tests and AI Testing (`OC_BROWSER_URL`, `OC_BROWSER_TOKEN`); `None`
    /// when not deployed (browser tests can't be created then).
    pub browser: Option<crate::browser::client::BrowserSettings>,
    /// Developer Portal connectors may call GitHub, GitLab, Jira or Linear servers on internal
    /// addresses, over http too (`OC_PORTAL_ALLOW_PRIVATE`; off by default, for self-hosted
    /// instances inside the network).
    pub portal_allow_private: bool,
    /// Custom destinations may forward logs to private or loopback addresses (`OC_LOG_FORWARD_ALLOW_PRIVATE`).
    pub log_forward_allow_private: bool,
    /// The Datadog-compatible API may create application keys when the caller is itself an
    /// application key (`OC_DATADOG_API_ALLOW_APP_KEY_CREATION`, off by default): Terraform's
    /// `datadog_application_key` needs it, but a leaked key could then mint keys that outlive its
    /// revocation. Our own API only creates keys from a signed-in browser session.
    pub datadog_api_allow_app_key_creation: bool,
    /// The shared cache (Valkey) every replica uses; required by the server.
    pub cache: CacheSettings,
    /// Kubernetes objects kept in the in-process inventory cache over all orgs
    /// (`OC_INVENTORY_CACHE_MAX_OBJECTS`; least recently used orgs go first).
    pub inventory_cache_max_objects: usize,
    /// Seconds after a 5-minute bucket ends before the rollup job rolls it up (late points still count).
    pub metrics_rollup_lateness_secs: i64,
    /// Hours of samples a new org's rollups start from (`metric_rollups`).
    pub metrics_rollup_backfill_hours: i64,
}

#[derive(Clone, Debug)]
pub struct CacheSettings {
    /// `OC_CACHE_URL`: `redis://[user:password@]host:6379/0`, or `rediss://…` for TLS.
    pub url: Option<String>,
    /// `OC_CACHE_MAX_VALUE_BYTES`: larger values (after compression) are served but not stored.
    pub max_value_bytes: usize,
    /// `OC_CACHE_LOAD_TIMEOUT_SECONDS`: how long other replicas wait for one replica's load.
    pub load_timeout_secs: u64,
}

impl CacheSettings {
    pub fn require_url(&self) -> anyhow::Result<&str> {
        self.url
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("OC_CACHE_URL is required: the URL of the shared cache (Valkey) every server replica uses, e.g. redis://localhost:6379/0 (`make up` starts one)"))
    }

    pub fn options(&self) -> crate::cache::CacheOptions {
        crate::cache::CacheOptions { max_value_bytes: self.max_value_bytes, load_timeout: std::time::Duration::from_secs(self.load_timeout_secs) }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Retention {
    /// Retention of a new org's first log index.
    pub logs_days: u32,
    /// Span retention of orgs that haven't chosen one.
    pub traces_days: u32,
    /// Ceilings the instance admin can grant orgs (log indexes / spans).
    pub logs_max_days: u32,
    pub traces_max_days: u32,
    /// Continuous profiles (large: a service sends megabytes an hour).
    pub profiles_days: u32,
    /// Raw metric samples, and the 5-minute and 1-hour rollups, of orgs that haven't chosen.
    pub metrics_days: u32,
    pub metrics_5m_days: u32,
    pub metrics_1h_days: u32,
    pub ci_days: u32,
    /// Hours every ingested log stays in the raw table (archive source).
    pub raw_logs_hours: u32,
    /// Days after which metric samples and rollups move to cold (object) storage; 0 = off.
    pub metrics_cold_after_days: u32,
}

fn days(key: &str, default: u32) -> u32 {
    var(key, &default.to_string()).parse::<u32>().unwrap_or(default).clamp(1, 3650)
}

#[derive(Clone, Debug)]
pub struct DemoArchive {
    pub endpoint: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

fn var(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            http_addr: var("OC_HTTP_ADDR", "0.0.0.0:8080"),
            clickhouse_url: var("OC_CLICKHOUSE_URL", "http://localhost:8123"),
            clickhouse_user: var("OC_CLICKHOUSE_USER", "observecraft"),
            clickhouse_password: var("OC_CLICKHOUSE_PASSWORD", "observecraft"),
            clickhouse_cluster: env::var("OC_CLICKHOUSE_CLUSTER").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            clickhouse_drop_legacy: var("OC_CLICKHOUSE_DROP_LEGACY_SCHEMA", "false") == "true",
            run_migrations: var("OC_RUN_MIGRATIONS", "true") != "false",
            org_query: crate::org_limits::OrgQueryLimits::from_env(),
            postgres_url: var("OC_POSTGRES_URL", "postgres://observecraft:observecraft@localhost:5432/observecraft"),
            kafka_brokers: Some(var("OC_KAFKA_BROKERS", "localhost:19092")).filter(|s| !s.trim().is_empty()),
            web_dist: env::var("OC_WEB_DIST").ok().filter(|s| !s.is_empty()),
            cors_origins: var("OC_CORS_ORIGINS", "http://localhost:5173")
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            dev_org: var("OC_DEV_ORG", "default"),
            dev_user: var("OC_DEV_USER", "00000000-0000-0000-0000-000000000001"),
            instance_admin_email: env::var("OC_INSTANCE_ADMIN_EMAIL").ok().map(|s| s.trim().to_lowercase()).filter(|s| s.contains('@')),
            secret_key: env::var("OC_SECRET_KEY").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| {
                tracing::warn!("OC_SECRET_KEY is not set: using an insecure development key. Set it in production.");
                "observecraft-insecure-development-key".into()
            }),
            slack_client_id: env::var("OC_SLACK_CLIENT_ID").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            slack_client_secret: env::var("OC_SLACK_CLIENT_SECRET").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            slack_signing_secret: env::var("OC_SLACK_SIGNING_SECRET").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            slack_api_url: var("OC_SLACK_API_URL", "https://slack.com/api").trim_end_matches('/').to_string(),
            slack_public_url: env::var("OC_SLACK_PUBLIC_URL").ok().map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| var("OC_PUBLIC_URL", "http://localhost:5173").trim_end_matches('/').to_string()),
            slack_hooks_url: var("OC_SLACK_HOOKS_URL", "https://hooks.slack.com/"),
            gcp_principal_email: env::var("OC_GCP_PRINCIPAL_EMAIL").ok().map(|s| s.trim().to_string()).filter(|s| s.contains('@')),
            cloud_crawlers: var("OC_CLOUD_CRAWLERS", "aws,azure,gcp").split(',').map(|c| c.trim().to_ascii_lowercase()).filter(|c| !c.is_empty()).collect(),
            cloud_crawl_interval_secs: var("OC_CLOUD_CRAWL_INTERVAL_SECS", "600").parse().unwrap_or(600).max(60),
            cloud_crawl_concurrency: var("OC_CLOUD_CRAWL_CONCURRENCY", "8").parse().unwrap_or(8).clamp(1, 64),
            aws_principal_arn: env::var("OC_AWS_PRINCIPAL_ARN").ok().map(|s| s.trim().to_string()).filter(|s| s.starts_with("arn:")),
            public_url: var("OC_PUBLIC_URL", "http://localhost:5173").trim_end_matches('/').to_string(),
            cookie_secure: var("OC_COOKIE_SECURE", "false") == "true",
            session_hours: var("OC_SESSION_HOURS", "12").parse().unwrap_or(12).clamp(1, 168),
            trust_proxy: var("OC_TRUST_PROXY", "false") == "true",
            seed_demo: var("OC_SEED_DEMO", "true") == "true",
            demo_archive: env::var("OC_DEMO_ARCHIVE_ENDPOINT").ok().filter(|e| !e.is_empty() && var("OC_SEED_DEMO", "true") == "true").map(|endpoint| DemoArchive {
                endpoint,
                bucket: var("OC_DEMO_ARCHIVE_BUCKET", "oc-archives"),
                access_key: var("OC_DEMO_ARCHIVE_ACCESS_KEY", "observecraft"),
                secret_key: var("OC_DEMO_ARCHIVE_SECRET_KEY", "observecraft-archive-dev"),
            }),
            data_dir: var("OC_DATA_DIR", ".oc-data"),
            logproc_addr: var("OC_LOGPROC_ADDR", "0.0.0.0:8090"),
            log_ingest_kafka: var("OC_LOG_INGEST", "kafka") == "kafka",
            internal_token: env::var("OC_INTERNAL_TOKEN").ok().filter(|s| !s.is_empty()),
            scanner_token: env::var("OC_SCANNER_TOKEN").ok().filter(|s| s.len() >= 16),
            posture_scan_interval_hours: var("OC_POSTURE_SCAN_INTERVAL_HOURS", "24").parse().unwrap_or(24).clamp(1, 24 * 7),
            smtp_url: env::var("OC_SMTP_URL").ok().filter(|s| !s.is_empty()),
            assist: crate::assist::provider_from(|k| env::var(k).ok()),
            assist_max_tokens: env::var("OC_ASSIST_MAX_TOKENS").ok().and_then(|v| v.trim().parse().ok()),
            assist_allow_private: var("OC_ASSIST_ALLOW_PRIVATE", "false") == "true",
            osv_url: Some(var("OC_OSV_URL", "https://api.osv.dev")).filter(|s| !s.is_empty() && s != "off").map(|s| s.trim_end_matches('/').to_string()),
            kev_url: Some(var("OC_KEV_URL", "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json")).filter(|s| !s.is_empty() && s != "off"),
            smtp_from: var("OC_SMTP_FROM", "ObserveCraft <alerts@observecraft.local>"),
            synthetics_allow_private: var("OC_SYNTHETICS_ALLOW_PRIVATE", "false") == "true",
            browser: crate::browser::client::BrowserSettings::from_env(|k| env::var(k).ok()).unwrap_or_else(|e| panic!("{e}")),
            portal_allow_private: var("OC_PORTAL_ALLOW_PRIVATE", "false") == "true",
            log_forward_allow_private: var("OC_LOG_FORWARD_ALLOW_PRIVATE", "false") == "true",
            datadog_api_allow_app_key_creation: var("OC_DATADOG_API_ALLOW_APP_KEY_CREATION", "false") == "true",
            cache: CacheSettings {
                url: env::var("OC_CACHE_URL").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                max_value_bytes: var("OC_CACHE_MAX_VALUE_BYTES", "8388608").parse().unwrap_or(8 << 20),
                load_timeout_secs: var("OC_CACHE_LOAD_TIMEOUT_SECONDS", "30").parse().unwrap_or(30).clamp(1, 600),
            },
            inventory_cache_max_objects: var("OC_INVENTORY_CACHE_MAX_OBJECTS", "500000").parse().unwrap_or(500_000),
            metrics_rollup_lateness_secs: var("OC_METRICS_ROLLUP_LATENESS_SECONDS", "120").parse().unwrap_or(120).clamp(0, 3600),
            metrics_rollup_backfill_hours: var("OC_METRICS_ROLLUP_BACKFILL_HOURS", "24").parse().unwrap_or(24).clamp(0, 24 * 400),
            retention: Retention {
                logs_days: days("OC_RETENTION_LOGS_DAYS", 15),
                traces_days: days("OC_RETENTION_TRACES_DAYS", 15),
                metrics_days: days("OC_RETENTION_METRICS_DAYS", 30),
                metrics_5m_days: days("OC_RETENTION_METRICS_5M_DAYS", 90),
                metrics_1h_days: days("OC_RETENTION_METRICS_1H_DAYS", 395),
                profiles_days: days("OC_RETENTION_PROFILES_DAYS", 3),
                ci_days: days("OC_RETENTION_CI_DAYS", 30),
                logs_max_days: days("OC_RETENTION_LOGS_MAX_DAYS", 365),
                traces_max_days: days("OC_RETENTION_TRACES_MAX_DAYS", 90),
                raw_logs_hours: var("OC_RAW_LOGS_HOURS", "72").parse::<u32>().unwrap_or(72).clamp(2, 24 * 30),
                metrics_cold_after_days: var("OC_METRICS_COLD_AFTER_DAYS", "0").parse().unwrap_or(0),
            },
            demo_ingest_key: env::var("OC_DEMO_INGEST_KEY").ok().filter(|k| k.starts_with("ocik_") && k.len() >= 20 && var("OC_SEED_DEMO", "true") == "true"),
            demo_app_key: env::var("OC_DEMO_APP_KEY").ok().filter(|k| k.starts_with("ocak_") && k.len() >= 20 && var("OC_SEED_DEMO", "true") == "true"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_cache_url_is_required_with_a_clear_message() {
        let missing = CacheSettings { url: None, max_value_bytes: 8 << 20, load_timeout_secs: 30 };
        let msg = missing.require_url().unwrap_err().to_string();
        assert!(msg.contains("OC_CACHE_URL") && msg.contains("Valkey") && msg.contains("redis://"), "{msg}");
        let set = CacheSettings { url: Some("redis://observecraft-valkey:6379/0".into()), ..missing };
        assert_eq!(set.require_url().unwrap(), "redis://observecraft-valkey:6379/0");
        assert_eq!(set.options().load_timeout, std::time::Duration::from_secs(30));
    }
}
