//! ObserveCraft API server.
//!
//! `observecraft-server`          run the server (config from OC_* env vars)
//! `observecraft-server migrate`  apply migrations and built-in content, then exit (a deploy step;
//!                                set OC_RUN_MIGRATIONS=false on the servers then)
//! `observecraft-server openapi`  print the OpenAPI document (used to generate the web app's types)

mod assist;
mod auth;
mod aws;
mod bills;
mod browser;
mod azure;
mod entra;
mod cloud;
mod gcp;
mod authentik;
mod connectors;
mod fleetdm;
mod gitlab;
mod gitlab_audit;
mod google_workspace;
mod vanta;
mod cache;
mod config;
mod demo;
mod email;
mod error;
mod ingest_stats;
mod live_feed;
mod log_access;
mod log_forwarding;
mod log_ingest;
mod log_metric_outbox;
mod log_metrics;
mod log_normalize;
mod log_records;
mod log_stack;
mod logproc;
mod mcp;
mod metric_rollups;
mod org_limits;
mod pipelines;
mod posture;
mod routes;
mod s3;
mod sds;
mod spa;
mod self_monitoring;
mod spl;
mod standard_attributes;
mod state;
mod ttl_cache;
#[cfg(test)]
mod test_support;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::http::{header, HeaderValue, Method};
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;
use utoipa::OpenApi;

use crate::config::Config;
use crate::state::{AppState, Inner};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("openapi") {
        println!("{}", routes::ApiDoc::openapi().to_pretty_json()?);
        return Ok(());
    }

    // Colors only on a terminal: in a container they'd hide the level from log collectors.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")),
        )
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
        .init();

    let cfg = Config::from_env();
    if let Err(e) = &cfg.assist {
        anyhow::bail!("Assist is set up wrongly: {e}");
    }
    let migrate_only = std::env::args().nth(1).as_deref() == Some("migrate");
    // Required by the server (not by `migrate`): fail at once when it is missing or unreachable.
    let cache = if migrate_only {
        None
    } else {
        let url = cfg.cache.require_url()?;
        Some(cache::SharedCache::connect(url, cfg.cache.options(), CACHE_STARTUP_WAIT).await?)
    };
    let ch_cfg = oc_store::ClickHouseConfig {
        url: cfg.clickhouse_url.clone(),
        user: cfg.clickhouse_user.clone(),
        password: cfg.clickhouse_password.clone(),
        database: "oc".into(),
        cluster: cfg.clickhouse_cluster.clone(),
    };
    let postgres = oc_store::postgres(&cfg.postgres_url, STARTUP_WAIT).await?;
    // Several servers may start at once (replicas, a rolling upgrade): one at a time migrates and
    // seeds, the others wait here and then find nothing left to do.
    let mut setup_lock = postgres.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock(7300)")
        .execute(&mut *setup_lock)
        .await?;
    if cfg.run_migrations || migrate_only {
        // Retried while the databases settle (e.g. a new ClickHouse cluster before Keeper has a quorum).
        let start = std::time::Instant::now();
        while let Err(e) = migrate(&cfg, &ch_cfg, &postgres).await {
            if start.elapsed() > STARTUP_WAIT {
                return Err(e);
            }
            tracing::warn!(error = format!("{e:#}"), "migrations failed, retrying");
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
    if migrate_only {
        tracing::info!("migrations applied");
        return Ok(());
    }
    // Live tail only (docs/adr/0004): connects on the first live tail session.
    let live = cfg.kafka_brokers.as_deref().map(|b| Arc::new(live_feed::LiveFeed::new(b)));

    let secrets = auth::crypto::SecretBox::new(&cfg.secret_key);
    let state = AppState(Arc::new(Inner {
        ingest_http: reqwest::Client::new(),
        clickhouse: oc_store::clickhouse(&ch_cfg),
        org_clients: org_limits::OrgClients::new(&ch_cfg, cfg.org_query.clone()),
        tables: ch_cfg,
        postgres,
        live,
        secrets,
        log_restrictions: Default::default(),
        kube_inventory: ttl_cache::TtlCache::new(routes::kubernetes::INVENTORY_TTL).with_max_weight(cfg.inventory_cache_max_objects, Vec::len),
        cache: cache.context("shared cache")?,
        config: cfg.clone(),
    }));
    routes::auth::ensure_instance_admin(&state)
        .await
        .context("instance admin")?;
    routes::auth::bootstrap_admin(&state)
        .await
        .context("bootstrap admin")?;
    routes::auth::retire_seeded_admin(&state)
        .await
        .context("retire the seeded admin")?;
    routes::ingest_keys::ensure_demo_key(&state)
        .await
        .context("demo ingest key")?;
    routes::ingest_keys::ensure_demo_app_key(&state)
        .await
        .context("demo application key")?;
    routes::rum::ensure_demo_application(&state)
        .await
        .context("demo RUM application")?;

    // Expired sessions, one-time links, SSO requests and replay records; SBOMs of hosts and images long gone.
    let pg = state.postgres.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(600));
        loop {
            tick.tick().await;
            auth::sweep(&pg).await;
            if let Err(e) = routes::cloud_security::prune_stale_sboms(&pg).await {
                tracing::warn!(error = %e, "pruning stale SBOMs failed");
            }
        }
    });

    if state.config.seed_demo {
        demo::install_monitors(&state, &state.config.dev_org)
            .await
            .context("install demo monitors")?;
    }
    // Background jobs don't take the orgs' query slots (org_limits.rs).
    tokio::spawn(org_limits::background(routes::monitors::run_evaluator(state.clone())));
    tokio::spawn(org_limits::background(routes::assist_runs::run_worker(state.clone())));
    routes::archives::ensure_demo_archive(&state)
        .await
        .context("demo log archive")?;
    sqlx::query("SELECT pg_advisory_unlock(7300)")
        .execute(&mut *setup_lock)
        .await?;
    drop(setup_lock);
    tokio::spawn(org_limits::background(routes::archives::run_archiver(state.clone())));
    tokio::spawn(org_limits::background(routes::notifications::run_notifier(state.clone())));
    tokio::spawn(org_limits::background(routes::dashboard_reports::run_scheduler(state.clone())));
    tokio::spawn(org_limits::background(routes::on_call::run_escalations(state.clone())));
    tokio::spawn(org_limits::background(routes::synthetics::run_scheduler(state.clone())));
    tokio::spawn(org_limits::background(routes::scorecards::run_scheduler(state.clone())));
    tokio::spawn(org_limits::background(routes::resource_policies::run_snapshots(state.clone())));
    tokio::spawn(org_limits::background(routes::tagging_policies::run_snapshots(state.clone())));
    tokio::spawn(org_limits::background(routes::resource_changes::run(state.clone())));
    if state.config.seed_demo {
        tokio::spawn(org_limits::background(routes::cloud_cost::run_demo(state.clone(), state.config.dev_org.clone())));
        if let Err(e) = routes::code_security::seed_demo(&state, &state.config.dev_org).await {
            tracing::warn!(error = %e, "seeding demo Code Security data failed");
        }
        if let Err(e) = routes::appsec::seed_demo(&state, &state.config.dev_org).await {
            tracing::warn!(error = %e, "seeding demo App & API Protection data failed");
        }
        if let Err(e) = routes::ai_guard::seed_demo(&state, &state.config.dev_org).await {
            tracing::warn!(error = %e, "seeding demo AI Guard settings failed");
        }
        if let Err(e) = routes::cloud_security::seed_demo_advisories(&state).await {
            tracing::warn!(error = %e, "seeding demo Cloud Security advisories failed");
        }
    }
    tokio::spawn(org_limits::background(routes::code_security::run_osv_sync(state.clone())));
    tokio::spawn(org_limits::background(routes::code_security::run_vulnerability_matching(state.clone())));
    tokio::spawn(org_limits::background(routes::security_engine::run(state.clone())));
    tokio::spawn(org_limits::background(routes::apm_settings::run_spans_metrics(state.clone())));
    tokio::spawn(org_limits::background(routes::security_feed::run_kev_sync(state.clone())));
    tokio::spawn(org_limits::background(posture::run(state.clone())));
    tokio::spawn(org_limits::background(routes::workflows::run_executor(state.clone())));
    tokio::spawn(org_limits::background(metric_rollups::run(state.clone())));
    if cfg.run_migrations {
        tokio::spawn(follow_span_retention(state.clone()));
    }
    // ObserveCraft measuring itself into the operator's org; recommended monitors; the heartbeat.
    tokio::spawn(org_limits::background(self_monitoring::run(state.clone())));
    // The cloud integrations' crawlers publish to Kafka (docs/adr/0004), so they need it.
    if let Some(brokers) = state.config.kafka_brokers.clone() {
        let sink: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, cloud::kafka::TOPIC));
        let (interval, concurrency) = (state.config.cloud_crawl_interval_secs, state.config.cloud_crawl_concurrency);
        for name in state.config.cloud_crawlers.clone() {
            let crawler: Arc<dyn cloud::jobs::Crawler> = match name.as_str() {
                "aws" => Arc::new(aws::crawler::AwsCrawler { api: aws::api::Sdk::from_env().await, sink: sink.clone(), interval_secs: interval }),
                "azure" => Arc::new(azure::crawler::AzureCrawler { api: Arc::new(azure::api::Rest::new(reqwest::Client::new(), Default::default())), sink: sink.clone(), interval_secs: interval }),
                "gcp" => match gcp::api::Adc::new().await {
                    Ok(identity) => Arc::new(gcp::crawler::GcpCrawler { api: Arc::new(gcp::api::Rest::new(reqwest::Client::new(), Default::default(), Arc::new(identity))), sink: sink.clone(), interval_secs: interval }),
                    Err(e) => {
                        tracing::warn!(error = %e, "GCP crawler off: this install has no Google credentials (Application Default Credentials)");
                        continue;
                    }
                },
                other => {
                    tracing::warn!(crawler = other, "OC_CLOUD_CRAWLERS: unknown cloud");
                    continue;
                }
            };
            tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), crawler, interval, concurrency)));
        }
        // Software Delivery's GitLab CI poller: finished pipelines as CI/CD traces (OTLP JSON traces).
        let traces: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, gitlab::crawler::TRACES_TOPIC));
        let poller: Arc<dyn cloud::jobs::Crawler> = Arc::new(gitlab::crawler::GitlabCrawler { api: Arc::new(gitlab::api::Rest { allow_private: state.config.portal_allow_private }), sink: traces });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), poller, gitlab::crawler::INTERVAL_SECS, concurrency)));
        // Code Security from GitLab: the connections' projects' Vulnerability Reports, imported into Postgres.
        let importer: Arc<dyn cloud::jobs::Crawler> = Arc::new(gitlab::security::GitlabSecurityCrawler { api: Arc::new(gitlab::api::Rest { allow_private: state.config.portal_allow_private }) });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), importer, gitlab::security::INTERVAL_SECS, concurrency)));
        // The authentik integration's poller: the instances' events as logs (JSON logs).
        let logs: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, authentik::crawler::LOGS_TOPIC));
        let poller: Arc<dyn cloud::jobs::Crawler> = Arc::new(authentik::crawler::AuthentikCrawler { api: Arc::new(authentik::api::Rest { allow_private: state.config.portal_allow_private }), sink: logs });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), poller, authentik::crawler::INTERVAL_SECS, concurrency)));
        // The Vanta sync: each org's compliance evidence to its private Vanta app, hourly.
        let sync: Arc<dyn cloud::jobs::Crawler> = Arc::new(vanta::sync::VantaCrawler { api: Arc::new(vanta::api::Rest) });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), sync, vanta::sync::INTERVAL_SECS, concurrency)));
        // The Microsoft Entra ID logs' poller: the Azure app registrations' tenants' sign-ins, audits and risk
        // detections from Microsoft Graph, as logs (JSON logs).
        let logs: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, entra::crawler::LOGS_TOPIC));
        let poller: Arc<dyn cloud::jobs::Crawler> = Arc::new(entra::crawler::EntraCrawler { api: Arc::new(azure::api::Rest::new(reqwest::Client::new(), Default::default())), sink: logs });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), poller, entra::crawler::INTERVAL_SECS, concurrency)));
        // Connector packages (integrations/connectors, OC_CONNECTORS_DIR): one loop over every package's streams; logs,
        // metrics and events to their topics.
        let sinks = connectors::runner::Sinks {
            logs: Arc::new(cloud::kafka::KafkaSink::new(&brokers, connectors::runner::LOGS_TOPIC)),
            metrics: Arc::new(cloud::kafka::KafkaSink::new(&brokers, connectors::runner::METRICS_TOPIC)),
            events: Arc::new(cloud::kafka::KafkaSink::new(&brokers, connectors::runner::EVENTS_TOPIC)),
        };
        let transport: Arc<dyn oc_connectors::http::Transport> = Arc::new(connectors::net::Net { allow_private: state.config.portal_allow_private });
        let runner = Arc::new(connectors::runner::Runner { rt: Arc::new(oc_connectors::engine::Runtime::new(transport, true)), sinks });
        tokio::spawn(org_limits::background(connectors::runner::run(state.clone(), runner, concurrency)));
        // Native sources (CrowdStrike FDR's queue, Proofpoint On-Demand's WebSocket): long sessions of their own.
        let logs: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, connectors::runner::LOGS_TOPIC));
        tokio::spawn(org_limits::background(connectors::sources::run(state.clone(), logs, concurrency)));
        // The FleetDM integration's poller: the Fleet servers' activities as logs, their hosts and policies as metrics.
        let logs: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, fleetdm::crawler::LOGS_TOPIC));
        let metrics: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, cloud::kafka::TOPIC));
        let poller: Arc<dyn cloud::jobs::Crawler> = Arc::new(fleetdm::crawler::FleetCrawler { api: Arc::new(fleetdm::api::Rest { allow_private: state.config.portal_allow_private }), logs, metrics });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), poller, fleetdm::crawler::INTERVAL_SECS, concurrency)));
        // The GitLab Audit Events integration's poller: the instances' (groups', projects') audit events as logs.
        let logs: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, gitlab_audit::crawler::LOGS_TOPIC));
        let poller: Arc<dyn cloud::jobs::Crawler> = Arc::new(gitlab_audit::crawler::GitlabAuditCrawler { api: Arc::new(gitlab::api::Rest { allow_private: state.config.portal_allow_private }), sink: logs });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), poller, gitlab_audit::crawler::INTERVAL_SECS, concurrency)));
        // The Google Workspace integration's poller: the Reports API's activities as logs, one job per application.
        let logs: Arc<dyn cloud::jobs::MetricSink> = Arc::new(cloud::kafka::KafkaSink::new(&brokers, google_workspace::crawler::LOGS_TOPIC));
        let poller: Arc<dyn cloud::jobs::Crawler> = Arc::new(google_workspace::crawler::WorkspaceCrawler { api: Arc::new(google_workspace::api::Rest::default()), sink: logs });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), poller, google_workspace::crawler::INTERVAL_SECS, concurrency)));
    }
    // Cloud Cost Management's provider bills (`cost_bill_configs`), for the same clouds; written to ClickHouse directly.
    if state.config.cloud_crawlers.iter().any(|c| c == "aws") {
        let importer: Arc<dyn cloud::jobs::Crawler> = Arc::new(bills::import::AwsBills { store: aws::api::Sdk::from_env().await });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), importer, bills::import::INTERVAL_SECS, 2)));
    }
    if state.config.cloud_crawlers.iter().any(|c| c == "azure") {
        let importer: Arc<dyn cloud::jobs::Crawler> = Arc::new(bills::import::AzureBills { store: Arc::new(azure::api::Rest::new(reqwest::Client::new(), Default::default())) });
        tokio::spawn(org_limits::background(cloud::jobs::run(state.clone(), importer, bills::import::INTERVAL_SECS, 2)));
    }
    logproc::serve(state.clone()).await.context("log indexer")?;

    let cors = CorsLayer::new()
        .allow_origin(
            cfg.cors_origins
                .iter()
                .filter_map(|o| o.parse::<HeaderValue>().ok())
                .collect::<Vec<_>>(),
        )
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
        .allow_credentials(true);

    let mut app = routes::app(state.clone()).with_state(state);
    if let Some(dist) = &cfg.web_dist {
        // Serve the built SPA; unknown paths fall back to index.html for client-side routing.
        app = app.fallback_service(spa::router(dist));
    }
    let app = app
        .layer(cors)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&cfg.http_addr)
        .await
        .with_context(|| format!("bind {}", cfg.http_addr))?;
    tracing::info!(addr = %cfg.http_addr, "observecraft-server listening");
    // Peer addresses feed the audit trail and session list.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

/// How long startup waits for Postgres and ClickHouse to become reachable.
const STARTUP_WAIT: Duration = Duration::from_secs(300);
/// How long startup waits for the shared cache (Valkey) to answer before giving up.
const CACHE_STARTUP_WAIT: Duration = Duration::from_secs(30);

/// Schema migrations (ClickHouse, Postgres), table retention and built-in content. Idempotent (safe
/// to retry after a partial run); the caller holds the setup lock.
async fn migrate(
    cfg: &Config,
    ch_cfg: &oc_store::ClickHouseConfig,
    postgres: &sqlx::PgPool,
) -> anyhow::Result<()> {
    oc_store::wait_clickhouse(ch_cfg, STARTUP_WAIT).await?;
    oc_store::migrate_clickhouse(ch_cfg, cfg.clickhouse_drop_legacy)
        .await
        .context("clickhouse migrations")?;
    oc_store::migrate_postgres(postgres).await?;
    let longest_spans = longest_span_retention(postgres, cfg).await?;
    oc_store::apply_retention(ch_cfg, retention_days(cfg, longest_spans)).await.context("retention")?;
    // A ClickHouse user that may not drop system tables keeps them: not a reason not to start.
    match oc_store::drop_renamed_system_logs(ch_cfg).await {
        Ok(dropped) if dropped.is_empty() => {}
        Ok(dropped) => tracing::info!(tables = ?dropped, "dropped system logs ClickHouse had set aside"),
        Err(e) => tracing::warn!(error = format!("{e:#}"), "dropping the system logs ClickHouse set aside failed"),
    }
    routes::dashboards::install_seeds(postgres, &cfg.dev_org, &cfg.dev_user)
        .await
        .context("install built-in dashboards")?;
    // Other orgs get the same refreshed integration dashboards (custom seeds are only added once).
    let others: Vec<(String, String)> = sqlx::query_as(
        "SELECT o.id, (SELECT u.id::text FROM users u WHERE u.org_id = o.id ORDER BY u.created_at LIMIT 1) FROM orgs o \
         WHERE o.id <> $1 AND EXISTS (SELECT 1 FROM users u WHERE u.org_id = o.id)",
    )
    .bind(&cfg.dev_org)
    .fetch_all(postgres)
    .await?;
    for (org, user) in others {
        routes::dashboards::install_seeds(postgres, &org, &user)
            .await
            .with_context(|| format!("install built-in dashboards for {org}"))?;
    }
    if cfg.seed_demo {
        demo::install(postgres, &cfg.dev_org)
            .await
            .context("install demo data")?;
    }
    Ok(())
}

fn retention_days(cfg: &Config, longest_spans: u32) -> oc_store::RetentionDays {
    let r = cfg.retention;
    oc_store::RetentionDays {
        traces: r.traces_days,
        traces_max: longest_spans,
        metrics: r.metrics_days,
        metrics_5m: r.metrics_5m_days,
        metrics_1h: r.metrics_1h_days,
        ci: r.ci_days,
        profiles: r.profiles_days,
        raw_logs_hours: r.raw_logs_hours,
        metrics_cold_after_days: r.metrics_cold_after_days,
    }
}

/// The longest span retention an org has (the install's default without a choice): the trace-id lookup is of no use
/// after the spans.
async fn longest_span_retention(postgres: &sqlx::PgPool, cfg: &Config) -> Result<u32, sqlx::Error> {
    let chosen: Option<i32> = sqlx::query_scalar("SELECT max(span_retention_days) FROM org_data_settings").fetch_one(postgres).await?;
    Ok(cfg.retention.traces_days.max(chosen.unwrap_or(0).max(0) as u32))
}

/// Keeps the trace-id lookup as long as the longest span retention, which orgs change at runtime. Hourly is enough: spans
/// already stored keep the retention they were written with, a day or more.
async fn follow_span_retention(state: AppState) {
    let mut applied: Option<u32> = None;
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tick.tick().await;
        match longest_span_retention(&state.postgres, &state.config).await {
            Ok(days) if applied == Some(days) => {}
            Ok(days) => {
                // The first pass only takes note: startup applied it.
                if applied.is_some() {
                    if let Err(e) = oc_store::apply_retention(&state.tables, retention_days(&state.config, days)).await {
                        tracing::warn!(error = format!("{e:#}"), "applying the longest span retention failed");
                        continue;
                    }
                }
                applied = Some(days);
            }
            Err(e) => tracing::warn!(error = %e, "reading the longest span retention failed"),
        }
    }
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("shutting down");
}
