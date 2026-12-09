//! Status pages (Incident Response → Status Pages): the state of an org's components for its users
//! and the notices posted while an incident affects them. Anyone in the org reads them; standard
//! users and admins create and edit pages and post notices.
//!
//! A page's slug is unique across the instance: `/status/<slug>` (the web app) reads it through
//! `GET /api/v1/public/status-pages/{slug}`, which needs no sign-in. That route answers for public
//! pages to anyone and for internal pages only to signed-in members of the page's org; everyone
//! else gets the same 404 as for a slug that doesn't exist.
//!
//! A component's current status is the worst of the status set on the page, the impacts of the
//! notices still open on it and the state of the monitors it follows (an alert makes it its
//! `alert_impact`, a warning degraded); the page's overall status is the worst of its components.
//! Its uptime bars add its monitors' degraded and outage periods (`monitor_events`) to the notices';
//! saving a page with `prefill_days` replays younger monitors over their data so the bars start
//! with real history. A followed monitor's alert declares an incident ([`after_evaluation`], after
//! every evaluation), kept open for its responders; pages with `auto_notice` also open a notice.

use std::collections::{HashMap, HashSet};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::monitor_engine::MonitorStatus;
use crate::auth::{AuthContext, Writer};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const MAX_PAGES: i64 = 100;
const MAX_COMPONENTS: usize = 100;
const MAX_COMPONENT_MONITORS: usize = 20;
const MAX_NAME_CHARS: usize = 100;
const MAX_SLUG_CHARS: usize = 64;
const MAX_DESCRIPTION_CHARS: usize = 1000;
const MAX_TITLE_CHARS: usize = 200;
const MAX_MESSAGE_CHARS: usize = 10_000;
/// Notices resolved longer ago than this aren't returned (the uptime bars cover as many days).
const HISTORY_DAYS: i32 = 60;
const MAX_NOTICES: i64 = 500;
const MAX_URL_CHARS: usize = 2048;

/// Ordered from best to worst.
#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ComponentStatus {
    Operational,
    DegradedPerformance,
    PartialOutage,
    MajorOutage,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusPageVisibility {
    /// Anyone with the link sees it at `/status/<slug>`.
    Public,
    /// Only signed-in members of the org see it.
    Internal,
}

/// How the page shows its components.
#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StatusPageVisualization {
    /// Uptime bars and the uptime percentage.
    #[default]
    BarsAndUptime,
    /// Uptime bars only.
    Bars,
    /// Component names and statuses only.
    Names,
}

impl StatusPageVisualization {
    fn as_str(self) -> &'static str {
        match self {
            StatusPageVisualization::BarsAndUptime => "bars_and_uptime",
            StatusPageVisualization::Bars => "bars",
            StatusPageVisualization::Names => "names",
        }
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

fn visualization(s: &str) -> StatusPageVisualization {
    serde_json::from_value(Value::String(s.to_string())).unwrap_or_default()
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NoticeStatus {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
}

impl StatusPageVisibility {
    fn as_str(self) -> &'static str {
        match self {
            StatusPageVisibility::Public => "public",
            StatusPageVisibility::Internal => "internal",
        }
    }
}

impl NoticeStatus {
    fn as_str(self) -> &'static str {
        match self {
            NoticeStatus::Investigating => "investigating",
            NoticeStatus::Identified => "identified",
            NoticeStatus::Monitoring => "monitoring",
            NoticeStatus::Resolved => "resolved",
        }
    }
}

/// A component as stored in `status_pages.components`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct StoredComponent {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    status: ComponentStatus,
    /// When the component was added (epoch ms); its uptime bars start there. Absent on older pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    created_at: Option<i64>,
    /// Monitors whose state the component follows; none for a component set by hand only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    monitors: Vec<i64>,
    /// What an alert of one of its monitors makes the component (a warning makes it degraded).
    #[serde(default = "major_outage", skip_serializing_if = "is_major_outage")]
    alert_impact: ComponentStatus,
}

fn major_outage() -> ComponentStatus {
    ComponentStatus::MajorOutage
}

fn is_major_outage(s: &ComponentStatus) -> bool {
    *s == ComponentStatus::MajorOutage
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageComponentInput {
    /// The id of an existing component to keep (and its notice history); omit for a new one.
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    /// Components with the same group are shown together under it.
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default = "operational")]
    pub status: ComponentStatus,
    /// Monitors (ids) the component follows: an alert makes it `alertImpact`, a warning degraded, and an alert
    /// declares an incident.
    #[serde(default)]
    pub monitors: Vec<i64>,
    /// Degraded performance, partial outage or major outage (the default).
    #[serde(default = "major_outage")]
    pub alert_impact: ComponentStatus,
}

fn operational() -> ComponentStatus {
    ComponentStatus::Operational
}

#[derive(Serialize, ToSchema, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageComponent {
    pub id: String,
    pub name: String,
    pub group: Option<String>,
    /// The status set on the page.
    pub status: ComponentStatus,
    /// The worst of `status`, the impacts of the open notices and the state of its monitors.
    pub current_status: ComponentStatus,
    /// When the component was added (epoch ms), if known: days before it have no uptime data.
    pub created_at: Option<i64>,
    /// The monitors it follows (none on the public page).
    pub monitors: Vec<ComponentMonitor>,
    pub alert_impact: ComponentStatus,
    /// Its monitors' degraded and outage periods over the uptime bars' days, oldest first.
    pub history: Vec<HistorySegment>,
    /// Since when its monitors have history (epoch ms), if earlier than the component: the bars start there.
    pub history_since: Option<i64>,
}

/// A monitor a component follows.
#[derive(Serialize, ToSchema, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ComponentMonitor {
    pub id: i64,
    pub name: String,
    pub status: MonitorStatus,
}

/// A period the component's monitors made it degraded or out (epoch ms).
#[derive(Serialize, ToSchema, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistorySegment {
    pub from: i64,
    pub to: i64,
    pub impact: ComponentStatus,
}

/// A monitor linked to components, as the status computations need it.
#[derive(Clone, Debug)]
struct LinkedMonitor {
    name: String,
    status: MonitorStatus,
    draft: bool,
    /// Each group's status over time: `(since, status)` steps, the first since `i64::MIN`.
    groups: Vec<Vec<(i64, MonitorStatus)>>,
    /// Its earliest history (epoch ms): its first transition or its creation.
    since: Option<i64>,
}

/// A monitor transition (`monitor_events`).
#[derive(Clone, Debug)]
struct MonitorTransition {
    group: String,
    at: i64,
    from: MonitorStatus,
    to: MonitorStatus,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NoticeImpact {
    pub component_id: String,
    /// Degraded performance, partial outage or major outage.
    pub impact: ComponentStatus,
}

#[derive(Serialize, ToSchema, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NoticeUpdate {
    pub id: i64,
    pub status: NoticeStatus,
    /// Markdown.
    pub message: String,
    /// The impacts from this update on.
    pub impacts: Vec<NoticeImpact>,
    pub created_by: Option<String>,
    /// Epoch milliseconds.
    pub created_at: i64,
}

#[derive(Serialize, ToSchema, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageNotice {
    pub id: String,
    pub title: String,
    /// The status of the latest update.
    pub status: NoticeStatus,
    /// The impacts of the latest update.
    pub impacts: Vec<NoticeImpact>,
    /// The linked incident's IR number.
    pub incident_id: Option<i32>,
    pub created_by: Option<String>,
    /// Epoch milliseconds.
    pub started_at: i64,
    pub resolved_at: Option<i64>,
    /// Newest first; the last one opened the notice.
    pub updates: Vec<NoticeUpdate>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageSummary {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub visibility: StatusPageVisibility,
    pub component_count: i64,
    pub overall_status: ComponentStatus,
    /// Notices not resolved yet.
    pub open_notices: i64,
    pub updated_by: Option<String>,
    /// Epoch milliseconds.
    pub updated_at: i64,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageDetail {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub visibility: StatusPageVisibility,
    pub description: String,
    /// Shown in the page's header instead of its name; empty for none.
    pub logo_url: String,
    /// The page offers to subscribe to its updates by email / in Slack.
    pub email_subscriptions: bool,
    pub slack_subscriptions: bool,
    pub visualization: StatusPageVisualization,
    pub components: Vec<StatusPageComponent>,
    pub overall_status: ComponentStatus,
    /// An incident a linked monitor declares also opens a notice on this page.
    pub auto_notice: bool,
    /// Open notices and those resolved in the last 60 days, newest first.
    pub notices: Vec<StatusPageNotice>,
    pub created_by: Option<String>,
    pub updated_by: Option<String>,
    /// Epoch milliseconds.
    pub created_at: i64,
    pub updated_at: i64,
}

/// The read-only rendering at `/status/<slug>`: no ids of users, incidents or the org.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatusPage {
    pub name: String,
    pub slug: String,
    pub visibility: StatusPageVisibility,
    pub description: String,
    pub logo_url: String,
    pub email_subscriptions: bool,
    pub slack_subscriptions: bool,
    pub visualization: StatusPageVisualization,
    pub components: Vec<StatusPageComponent>,
    pub overall_status: ComponentStatus,
    /// Open notices and those resolved in the last 60 days, newest first, without authors or incident links.
    pub notices: Vec<StatusPageNotice>,
    /// Epoch milliseconds.
    pub updated_at: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageInput {
    pub name: String,
    /// 1–64 lowercase letters, digits and dashes (not first or last); unique across the instance.
    pub slug: String,
    pub visibility: StatusPageVisibility,
    #[serde(default)]
    pub description: String,
    /// An http(s) image URL shown in the header instead of the name; empty for none.
    #[serde(default)]
    pub logo_url: String,
    /// Show a subscribe button offering email / Slack updates (subscriptions aren't delivered yet).
    #[serde(default)]
    pub email_subscriptions: bool,
    #[serde(default)]
    pub slack_subscriptions: bool,
    #[serde(default)]
    pub visualization: StatusPageVisualization,
    /// In display order.
    #[serde(default)]
    pub components: Vec<StatusPageComponentInput>,
    /// An incident a linked monitor declares also opens an `investigating` notice on this page.
    #[serde(default)]
    pub auto_notice: bool,
    /// Fill this many days (at most 60) of history of linked monitors that are younger, by replaying them over
    /// their data, so a new page shows its past; not stored.
    #[serde(default)]
    pub prefill_days: u16,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NoticeInput {
    pub title: String,
    /// Markdown: the first update.
    pub message: String,
    pub status: NoticeStatus,
    #[serde(default)]
    pub impacts: Vec<NoticeImpact>,
    /// IR number of an incident of the org.
    #[serde(default)]
    pub incident_id: Option<i32>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NoticeUpdateInput {
    /// Markdown.
    pub message: String,
    /// `resolved` resolves the notice; no update can follow.
    pub status: NoticeStatus,
    /// New impacts; omit to keep the current ones.
    #[serde(default)]
    pub impacts: Option<Vec<NoticeImpact>>,
}

// ================================================================ status

/// The worst status of the list (operational for none).
fn worst(statuses: impl IntoIterator<Item = ComponentStatus>) -> ComponentStatus {
    statuses.into_iter().max().unwrap_or(ComponentStatus::Operational)
}

/// What a monitor's state makes a component that follows it.
fn monitor_impact(status: MonitorStatus, alert_impact: ComponentStatus) -> ComponentStatus {
    match status {
        MonitorStatus::Alert => alert_impact,
        MonitorStatus::Warn => ComponentStatus::DegradedPerformance,
        MonitorStatus::Ok | MonitorStatus::NoData => ComponentStatus::Operational,
    }
}

/// Each group's `(since, status)` steps from its transitions (oldest first) and current status: a group starts in
/// the state its first transition left (else its current one).
fn group_steps(transitions: &[MonitorTransition], current: &[(String, MonitorStatus)]) -> Vec<Vec<(i64, MonitorStatus)>> {
    let mut keys: Vec<&str> = Vec::new();
    for k in transitions.iter().map(|t| t.group.as_str()).chain(current.iter().map(|(g, _)| g.as_str())) {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys.into_iter()
        .map(|key| {
            let mine: Vec<&MonitorTransition> = transitions.iter().filter(|t| t.group == key).collect();
            let initial = mine.first().map(|t| t.from).or_else(|| current.iter().find(|(g, _)| g == key).map(|(_, s)| *s)).unwrap_or(MonitorStatus::Ok);
            std::iter::once((i64::MIN, initial)).chain(mine.iter().map(|t| (t.at, t.to))).collect()
        })
        .collect()
}

/// The periods in `[from, to)` the groups (of every monitor of a component) made it degraded or out: at each
/// moment the worst of them, adjacent periods of the same impact merged.
fn component_history(groups: &[Vec<(i64, MonitorStatus)>], alert_impact: ComponentStatus, from: i64, to: i64) -> Vec<HistorySegment> {
    let mut cuts: Vec<i64> = groups.iter().flatten().map(|(at, _)| *at).filter(|at| *at > from && *at < to).collect();
    cuts.extend([from, to]);
    cuts.sort_unstable();
    cuts.dedup();
    let status_at = |steps: &[(i64, MonitorStatus)], t: i64| steps.iter().take_while(|(at, _)| *at <= t).last().map(|(_, s)| *s).unwrap_or(MonitorStatus::Ok);
    let mut out: Vec<HistorySegment> = Vec::new();
    for w in cuts.windows(2) {
        let impact = worst(groups.iter().map(|g| monitor_impact(status_at(g, w[0]), alert_impact)));
        if impact == ComponentStatus::Operational {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.to == w[0] && last.impact == impact => last.to = w[1],
            _ => out.push(HistorySegment { from: w[0], to: w[1], impact }),
        }
    }
    out
}

/// Components with their current status: the worst of the one set, the open notices' impacts (`open` holds the
/// impacts of every open notice) and the state of their monitors, and their monitors' history over `range`.
fn current_components(components: &[StoredComponent], open: &[&[NoticeImpact]], monitors: &HashMap<i64, LinkedMonitor>, range: (i64, i64)) -> Vec<StatusPageComponent> {
    let mut impacts: HashMap<&str, ComponentStatus> = HashMap::new();
    for i in open.iter().flat_map(|n| n.iter()) {
        let e = impacts.entry(i.component_id.as_str()).or_insert(ComponentStatus::Operational);
        *e = (*e).max(i.impact);
    }
    components
        .iter()
        .map(|c| {
            // A deleted monitor no longer counts.
            let linked: Vec<(i64, &LinkedMonitor)> = c.monitors.iter().filter_map(|id| monitors.get(id).map(|m| (*id, m))).collect();
            let from_monitors = worst(linked.iter().map(|(_, m)| monitor_impact(m.status, c.alert_impact)));
            let groups: Vec<Vec<(i64, MonitorStatus)>> = linked.iter().flat_map(|(_, m)| m.groups.iter().cloned()).collect();
            StatusPageComponent {
                id: c.id.clone(),
                name: c.name.clone(),
                group: c.group.clone(),
                status: c.status,
                current_status: worst([c.status, impacts.get(c.id.as_str()).copied().unwrap_or(ComponentStatus::Operational), from_monitors]),
                created_at: c.created_at,
                monitors: linked.iter().map(|(id, m)| ComponentMonitor { id: *id, name: m.name.clone(), status: m.status }).collect(),
                alert_impact: c.alert_impact,
                history: component_history(&groups, c.alert_impact, range.0, range.1),
                history_since: linked.iter().filter_map(|(_, m)| m.since).min(),
            }
        })
        .collect()
}

/// Components as the public page shows them: their status and history, not the monitors behind them.
fn public_components(components: Vec<StatusPageComponent>) -> Vec<StatusPageComponent> {
    components.into_iter().map(|c| StatusPageComponent { monitors: Vec::new(), ..c }).collect()
}

// ================================================================ incidents of linked monitors

/// A status page component that follows a monitor.
#[derive(Serialize, ToSchema, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FollowingComponent {
    pub page_id: String,
    pub page_name: String,
    pub component_id: String,
    pub component_name: String,
    /// What the monitor's alert makes the component.
    pub alert_impact: ComponentStatus,
    #[serde(skip)]
    auto_notice: bool,
}

/// The components following `monitor` on the pages `(id, name, components)`, in page order.
fn components_following(pages: &[(String, String, Value)], monitor: i64) -> Vec<FollowingComponent> {
    pages
        .iter()
        .flat_map(|(id, name, components)| {
            stored_components(components.clone()).into_iter().filter(|c| c.monitors.contains(&monitor)).map(move |c| FollowingComponent {
                page_id: id.clone(),
                page_name: name.clone(),
                component_id: c.id,
                component_name: c.name,
                alert_impact: c.alert_impact,
                auto_notice: false,
            })
        })
        .collect()
}

/// The pages whose components follow `monitor`: `(id, name, components, auto_notice)`.
async fn pages_following(st: &AppState, org: &str, monitor: i64) -> Result<Vec<(String, String, Value, bool)>, ApiError> {
    Ok(sqlx::query_as("SELECT id::text, name, components, auto_notice FROM status_pages WHERE org_id = $1 AND components @> $2 ORDER BY lower(name)")
        .bind(org)
        .bind(serde_json::json!([{ "monitors": [monitor] }]))
        .fetch_all(&st.postgres)
        .await?)
}

/// The components following `monitor` with their pages' `auto_notice`.
async fn following(st: &AppState, org: &str, monitor: i64) -> Result<Vec<FollowingComponent>, ApiError> {
    let pages = pages_following(st, org, monitor).await?;
    let auto: HashMap<String, bool> = pages.iter().map(|p| (p.0.clone(), p.3)).collect();
    let pages: Vec<(String, String, Value)> = pages.into_iter().map(|p| (p.0, p.1, p.2)).collect();
    Ok(components_following(&pages, monitor).into_iter().map(|c| FollowingComponent { auto_notice: auto[&c.page_id], ..c }).collect())
}

/// The status page components that follow the monitor (its alerts make them out and declare incidents).
#[utoipa::path(get, path = "/api/v1/monitors/{id}/status-page-components", operation_id = "list_monitor_status_page_components", params(("id" = i64, Path)),
    responses((status = 200, body = Vec<FollowingComponent>)), tag = "incidents")]
pub async fn monitor_components(State(st): State<AppState>, ctx: AuthContext, Path(id): Path<i64>) -> ApiResult<Vec<FollowingComponent>> {
    Ok(Json(following(&st, &ctx.org_id, id).await?))
}

/// What an evaluation of a monitor linked to components does to its incidents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IncidentAction {
    Nothing,
    /// Declare an incident.
    Declare,
    /// Note on its open incident that it alerts again.
    AlertingAgain,
    /// Note on its open incident that it recovered; the incident stays open for its responders.
    Recovered,
}

/// The incident the monitor declared last.
#[derive(Clone, Copy, Debug)]
struct LatestLink {
    incident_open: bool,
    recovered: bool,
}

/// An alert declares an incident unless the monitor's last one is still open; `silenced` (muted or draft)
/// monitors declare nothing.
fn incident_action(status: MonitorStatus, silenced: bool, latest: Option<LatestLink>) -> IncidentAction {
    let open = latest.filter(|l| l.incident_open);
    match status {
        MonitorStatus::Alert if silenced => IncidentAction::Nothing,
        MonitorStatus::Alert => match open {
            None => IncidentAction::Declare,
            Some(l) if l.recovered => IncidentAction::AlertingAgain,
            Some(_) => IncidentAction::Nothing,
        },
        MonitorStatus::Ok if open.is_some_and(|l| !l.recovered) => IncidentAction::Recovered,
        _ => IncidentAction::Nothing,
    }
}

/// A monitor's priority (P1–P5) as an incident severity; SEV-3 without one.
fn severity_of(priority: Option<i16>) -> String {
    match priority {
        Some(p @ 1..=5) => format!("SEV-{p}"),
        _ => "SEV-3".into(),
    }
}

/// After a monitor's evaluation: if components follow it, its alert declares an incident (impacting them, and
/// opening a notice on pages with `auto_notice`), and recovery or a new alert is noted on that incident. Called
/// after every evaluation, so a missed one is made up at the next.
pub(crate) async fn after_evaluation(st: &AppState, monitor: i64) -> Result<(), ApiError> {
    let Some((org, name, status, priority, draft)): Option<(String, String, String, Option<i16>, bool)> =
        sqlx::query_as("SELECT org_id, name, status, priority, draft FROM monitors WHERE id = $1").bind(monitor).fetch_optional(&st.postgres).await?
    else {
        return Ok(());
    };
    let affected = following(st, &org, monitor).await?;
    if affected.is_empty() {
        return Ok(());
    }
    let status = MonitorStatus::parse(&status);
    let mut tx = st.postgres.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))").bind(format!("status-page-monitor:{monitor}")).execute(&mut *tx).await?;
    let (muted,): (bool,) = sqlx::query_as("SELECT COALESCE((SELECT muted FROM monitor_events WHERE monitor_id = $1 AND to_status = 'alert' ORDER BY created_at DESC, id DESC LIMIT 1), false)")
        .bind(monitor)
        .fetch_one(&mut *tx)
        .await?;
    let latest: Option<(i64, bool, bool)> = sqlx::query_as(
        "SELECT l.incident_id, i.status <> 'resolved', l.recovered_at IS NOT NULL FROM status_page_monitor_incidents l JOIN incidents i ON i.id = l.incident_id \
         WHERE l.monitor_id = $1 ORDER BY l.declared_at DESC LIMIT 1",
    )
    .bind(monitor)
    .fetch_optional(&mut *tx)
    .await?;
    let action = incident_action(status, muted || draft, latest.map(|(_, open, recovered)| LatestLink { incident_open: open, recovered }));
    let mut declared = None;
    match (action, latest) {
        (IncidentAction::Nothing, _) => return Ok(()),
        (IncidentAction::Recovered, Some((incident, ..))) => {
            super::incidents::monitor_note(&mut tx, incident, &format!("Monitor '{name}' recovered.")).await?;
            sqlx::query("UPDATE status_page_monitor_incidents SET recovered_at = now() WHERE monitor_id = $1 AND incident_id = $2").bind(monitor).bind(incident).execute(&mut *tx).await?;
        }
        (IncidentAction::AlertingAgain, Some((incident, ..))) => {
            super::incidents::monitor_note(&mut tx, incident, &format!("Monitor '{name}' is alerting again.")).await?;
            sqlx::query("UPDATE status_page_monitor_incidents SET recovered_at = NULL WHERE monitor_id = $1 AND incident_id = $2").bind(monitor).bind(incident).execute(&mut *tx).await?;
        }
        (IncidentAction::Declare, _) => {
            let names: Vec<String> = affected.iter().map(|c| format!("{} ({})", c.component_name, c.page_name)).collect();
            let summary = format!("Declared because monitor '{name}' (#{monitor}) is alerting. Status page components following it: {}.", names.join(", "));
            let (ir, incident) = super::incidents::declare_from_monitor(&mut tx, &org, &format!("{name} is alerting"), &severity_of(priority), &summary).await?;
            sqlx::query("INSERT INTO status_page_monitor_incidents (org_id, monitor_id, incident_id) VALUES ($1, $2, $3)").bind(&org).bind(monitor).bind(incident).execute(&mut *tx).await?;
            for c in &affected {
                sqlx::query("INSERT INTO incident_impacts (incident_id, description, start_at) VALUES ($1, $2, now())")
                    .bind(incident)
                    .bind(format!("Status page '{}': {} — {}", c.page_name, c.component_name, serde_json::to_value(c.alert_impact).ok().and_then(|v| v.as_str().map(|s| s.replace('_', " "))).unwrap_or_default()))
                    .execute(&mut *tx)
                    .await?;
            }
            // One notice per page that asks for it, on all of its components that follow the monitor.
            let mut noticed: HashSet<&str> = HashSet::new();
            for page in &affected {
                let page_id = page.page_id.as_str();
                if !page.auto_notice || !noticed.insert(page_id) {
                    continue;
                }
                let impacts: Vec<NoticeImpact> =
                    affected.iter().filter(|c| c.page_id == page_id).map(|c| NoticeImpact { component_id: c.component_id.clone(), impact: c.alert_impact }).collect();
                let (notice,): (String,) = sqlx::query_as(
                    "INSERT INTO status_page_notices (org_id, page_id, title, status, impacts, incident_id) VALUES ($1, $2::uuid, $3, 'investigating', $4, $5) RETURNING id::text",
                )
                .bind(&org)
                .bind(page_id)
                .bind(format!("{name} is alerting"))
                .bind(json(&impacts))
                .bind(ir)
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query("INSERT INTO status_page_notice_updates (org_id, notice_id, status, message, impacts) VALUES ($1, $2::uuid, 'investigating', $3, $4)")
                    .bind(&org)
                    .bind(&notice)
                    .bind("We're investigating an issue affecting this service.")
                    .bind(json(&impacts))
                    .execute(&mut *tx)
                    .await?;
            }
            declared = Some(ir);
        }
        _ => return Ok(()),
    }
    tx.commit().await?;
    if let Some(ir) = declared {
        super::incidents::declared(st, &org, ir).await?;
    }
    Ok(())
}

// ================================================================ validation

/// Trims a required text and checks its length.
fn required(value: &str, what: &str, max: usize) -> Result<String, String> {
    let v = value.trim();
    if v.is_empty() {
        return Err(format!("{what} is required"));
    }
    if v.chars().count() > max {
        return Err(format!("{what} is at most {max} characters"));
    }
    Ok(v.to_string())
}

fn check_slug(slug: &str) -> Result<(), String> {
    let b = slug.as_bytes();
    let valid = (1..=MAX_SLUG_CHARS).contains(&b.len()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-') && b[0] != b'-' && b[b.len() - 1] != b'-';
    if valid {
        Ok(())
    } else {
        Err(format!("The slug must be 1–{MAX_SLUG_CHARS} characters: lowercase letters, digits and dashes, not starting or ending with a dash"))
    }
}

/// A new random component id (`c_` and 12 lowercase letters or digits).
fn new_component_id() -> String {
    use rand::RngExt;
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::rng();
    let tail: String = (0..12).map(|_| CHARS[rng.random_range(0..CHARS.len())] as char).collect();
    format!("c_{tail}")
}

/// Checks the page's fields and turns its components into stored ones: names trimmed and unique,
/// ids (and creation times) of components in `existing` kept, every other component given a new id
/// and `now` (epoch ms) as its creation time.
fn check_page(input: &mut StatusPageInput, existing: &[StoredComponent], now: i64, monitors: &HashMap<i64, LinkedMonitor>) -> Result<Vec<StoredComponent>, String> {
    input.name = required(&input.name, "The name", MAX_NAME_CHARS)?;
    input.slug = input.slug.trim().to_string();
    check_slug(&input.slug)?;
    input.description = input.description.trim().to_string();
    if input.description.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(format!("The description is at most {MAX_DESCRIPTION_CHARS} characters"));
    }
    input.logo_url = input.logo_url.trim().to_string();
    if !input.logo_url.is_empty() {
        if input.logo_url.chars().count() > MAX_URL_CHARS {
            return Err(format!("The logo URL is at most {MAX_URL_CHARS} characters"));
        }
        if !url::Url::parse(&input.logo_url).is_ok_and(|u| matches!(u.scheme(), "http" | "https")) {
            return Err("The logo must be an http or https URL".into());
        }
    }
    if input.components.len() > MAX_COMPONENTS {
        return Err(format!("A status page has at most {MAX_COMPONENTS} components"));
    }
    if i32::from(input.prefill_days) > HISTORY_DAYS {
        return Err(format!("History can be filled for at most {HISTORY_DAYS} days"));
    }
    let known: HashMap<&str, Option<i64>> = existing.iter().map(|c| (c.id.as_str(), c.created_at)).collect();
    let mut names = HashSet::new();
    let mut ids = HashSet::new();
    let mut out = Vec::with_capacity(MAX_COMPONENTS);
    for c in &input.components {
        let name = required(&c.name, "The component name", MAX_NAME_CHARS)?;
        if !names.insert(name.to_lowercase()) {
            return Err(format!("Component '{}' appears twice", name.to_lowercase()));
        }
        let group = c.group.as_deref().map(str::trim).filter(|g| !g.is_empty()).map(str::to_string);
        if group.as_ref().is_some_and(|g| g.chars().count() > MAX_NAME_CHARS) {
            return Err(format!("Group names are at most {MAX_NAME_CHARS} characters"));
        }
        let (id, created_at) = match c.id.as_deref() {
            Some(id) if known.contains_key(id) && !ids.contains(id) => (id.to_string(), known[id]),
            _ => (new_component_id(), Some(now)),
        };
        ids.insert(id.clone());
        let mut linked: Vec<i64> = Vec::new();
        for m in &c.monitors {
            if !linked.contains(m) {
                linked.push(*m);
            }
        }
        if linked.len() > MAX_COMPONENT_MONITORS {
            return Err(format!("A component follows at most {MAX_COMPONENT_MONITORS} monitors"));
        }
        for m in &linked {
            match monitors.get(m) {
                None => return Err(format!("Monitor {m} doesn't exist")),
                Some(l) if l.draft => return Err(format!("Monitor '{}' is a draft: publish it before linking it to a status page", l.name)),
                Some(_) => {}
            }
        }
        if c.alert_impact == ComponentStatus::Operational {
            return Err(format!("A monitor's alert must make '{name}' degraded, partially or majorly out"));
        }
        out.push(StoredComponent { id, name, group, status: c.status, created_at, monitors: linked, alert_impact: c.alert_impact });
    }
    Ok(out)
}

/// Impacts on components of the page, each component once, none of them `operational`.
fn check_impacts(impacts: &[NoticeImpact], components: &[StoredComponent]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for i in impacts {
        let Some(c) = components.iter().find(|c| c.id == i.component_id) else {
            return Err(format!("Component '{}' is not on this status page", i.component_id));
        };
        if !seen.insert(c.id.as_str()) {
            return Err(format!("Component '{}' is impacted twice", c.name));
        }
        if i.impact == ComponentStatus::Operational {
            return Err(format!("The impact on '{}' must be degraded performance, partial outage or major outage", c.name));
        }
    }
    Ok(())
}

/// Path ids are UUIDs; anything else can't name a page or notice.
fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

fn page_not_found() -> ApiError {
    ApiError::NotFound("Status page not found".into())
}

fn notice_not_found() -> ApiError {
    ApiError::NotFound("Notice not found".into())
}

// ================================================================ storage

#[derive(sqlx::FromRow)]
struct PageRow {
    id: String,
    name: String,
    slug: String,
    visibility: String,
    description: String,
    logo_url: String,
    email_subscriptions: bool,
    slack_subscriptions: bool,
    visualization: String,
    components: Value,
    auto_notice: bool,
    created_by: Option<String>,
    updated_by: Option<String>,
    created_at: i64,
    updated_at: i64,
}

#[derive(sqlx::FromRow)]
struct NoticeRow {
    id: String,
    title: String,
    status: String,
    impacts: Value,
    incident_id: Option<i32>,
    created_by: Option<String>,
    started_at: i64,
    resolved_at: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct UpdateRow {
    id: i64,
    notice_id: String,
    status: String,
    message: String,
    impacts: Value,
    created_by: Option<String>,
    created_at: i64,
}

fn visibility(s: &str) -> StatusPageVisibility {
    if s == "public" {
        StatusPageVisibility::Public
    } else {
        StatusPageVisibility::Internal
    }
}

fn notice_status(s: &str) -> NoticeStatus {
    serde_json::from_value(Value::String(s.to_string())).unwrap_or(NoticeStatus::Investigating)
}

fn stored_components(v: Value) -> Vec<StoredComponent> {
    serde_json::from_value(v).unwrap_or_default()
}

fn impacts(v: Value) -> Vec<NoticeImpact> {
    serde_json::from_value(v).unwrap_or_default()
}

fn json<T: Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}

/// A timestamp column as epoch milliseconds.
fn ms(column: &str) -> String {
    format!("(extract(epoch FROM {column}) * 1000)::bigint")
}

fn page_select() -> String {
    format!(
        "SELECT p.id::text AS id, p.name, p.slug, p.visibility, p.description, p.logo_url, p.email_subscriptions, p.slack_subscriptions, p.visualization, p.components, p.auto_notice, c.name AS created_by, u.name AS updated_by, \
         {} AS created_at, {} AS updated_at FROM status_pages p LEFT JOIN users c ON c.id = p.created_by LEFT JOIN users u ON u.id = p.updated_by",
        ms("p.created_at"),
        ms("p.updated_at")
    )
}

async fn page_row(st: &AppState, org: &str, id: &str) -> Result<PageRow, ApiError> {
    if !is_uuid(id) {
        return Err(page_not_found());
    }
    let row: Option<PageRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{} WHERE p.org_id = $1 AND p.id = $2::uuid", page_select()))).bind(org).bind(id).fetch_optional(&st.postgres).await?;
    row.ok_or_else(page_not_found)
}

/// The page's open notices and those resolved in the last 60 days, newest first, with their updates.
async fn notices(st: &AppState, org: &str, page_id: &str) -> Result<Vec<StatusPageNotice>, ApiError> {
    let rows: Vec<NoticeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT n.id::text AS id, n.title, n.status, n.impacts, n.incident_id, u.name AS created_by, {} AS started_at, {} AS resolved_at \
         FROM status_page_notices n LEFT JOIN users u ON u.id = n.created_by \
         WHERE n.org_id = $1 AND n.page_id = $2::uuid AND (n.resolved_at IS NULL OR n.resolved_at > now() - make_interval(days => $3)) \
         ORDER BY n.started_at DESC LIMIT $4",
        ms("n.started_at"),
        ms("n.resolved_at")
    )))
    .bind(org)
    .bind(page_id)
    .bind(HISTORY_DAYS)
    .bind(MAX_NOTICES)
    .fetch_all(&st.postgres)
    .await?;
    let ids: Vec<String> = rows.iter().map(|n| n.id.clone()).collect();
    let updates: Vec<UpdateRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT x.id, x.notice_id::text AS notice_id, x.status, x.message, x.impacts, u.name AS created_by, {} AS created_at \
         FROM status_page_notice_updates x LEFT JOIN users u ON u.id = x.created_by \
         WHERE x.org_id = $1 AND x.notice_id = ANY($2::text[]::uuid[]) ORDER BY x.created_at DESC, x.id DESC",
        ms("x.created_at")
    )))
    .bind(org)
    .bind(&ids)
    .fetch_all(&st.postgres)
    .await?;
    let mut by_notice: HashMap<String, Vec<NoticeUpdate>> = HashMap::new();
    for u in updates {
        by_notice.entry(u.notice_id).or_default().push(NoticeUpdate {
            id: u.id,
            status: notice_status(&u.status),
            message: u.message,
            impacts: impacts(u.impacts),
            created_by: u.created_by,
            created_at: u.created_at,
        });
    }
    Ok(rows
        .into_iter()
        .map(|n| StatusPageNotice {
            updates: by_notice.remove(&n.id).unwrap_or_default(),
            id: n.id,
            title: n.title,
            status: notice_status(&n.status),
            impacts: impacts(n.impacts),
            incident_id: n.incident_id,
            created_by: n.created_by,
            started_at: n.started_at,
            resolved_at: n.resolved_at,
        })
        .collect())
}

/// The uptime bars' days: from midnight UTC `HISTORY_DAYS - 1` days ago to now.
fn history_range(now: i64) -> (i64, i64) {
    const DAY: i64 = 86_400_000;
    (now.div_euclid(DAY) * DAY - (HISTORY_DAYS as i64 - 1) * DAY, now)
}

/// The monitors of `org` among `ids`, with their groups' steps since `from` (epoch ms).
async fn linked_monitors(st: &AppState, org: &str, ids: &[i64], from: i64) -> Result<HashMap<i64, LinkedMonitor>, ApiError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, String, String, bool, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, name, status, draft, {} FROM monitors WHERE org_id = $1 AND id = ANY($2)",
        ms("created_at")
    )))
    .bind(org)
    .bind(ids)
    .fetch_all(&st.postgres)
    .await?;
    // Only the org's monitors from here on.
    let ids: Vec<i64> = rows.iter().map(|r| r.0).collect();
    let current: Vec<(i64, String, String)> = sqlx::query_as("SELECT monitor_id, group_key, status FROM monitor_groups WHERE monitor_id = ANY($1)").bind(&ids).fetch_all(&st.postgres).await?;
    let events: Vec<(i64, String, String, String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT monitor_id, group_key, from_status, to_status, {} FROM monitor_events WHERE monitor_id = ANY($1) AND created_at >= to_timestamp($2) ORDER BY created_at, id LIMIT 50000",
        ms("created_at")
    )))
    .bind(&ids)
    .bind(from as f64 / 1000.0)
    .fetch_all(&st.postgres)
    .await?;
    let first: Vec<(i64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT monitor_id, {} FROM monitor_events WHERE monitor_id = ANY($1) GROUP BY monitor_id", ms("min(created_at)"))))
        .bind(&ids)
        .fetch_all(&st.postgres)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, status, draft, created_at)| {
            let transitions: Vec<MonitorTransition> = events
                .iter()
                .filter(|e| e.0 == id)
                .map(|e| MonitorTransition { group: e.1.clone(), from: MonitorStatus::parse(&e.2), to: MonitorStatus::parse(&e.3), at: e.4 })
                .collect();
            let now: Vec<(String, MonitorStatus)> = current.iter().filter(|g| g.0 == id).map(|g| (g.1.clone(), MonitorStatus::parse(&g.2))).collect();
            let since = first.iter().find(|f| f.0 == id).map_or(created_at, |f| f.1.min(created_at));
            (id, LinkedMonitor { name, status: MonitorStatus::parse(&status), draft, groups: group_steps(&transitions, &now), since: Some(since) })
        })
        .collect())
}

/// Fills `days` of history of the page's monitors that are younger, in the background: replaying a monitor over
/// weeks of data takes longer than a request should.
fn prefill(st: &AppState, org: &str, components: &[StoredComponent], days: u16) {
    if days == 0 {
        return;
    }
    let (st, org, ids) = (st.clone(), org.to_string(), monitor_ids(components));
    let from = now_ms() - i64::from(days) * 86_400_000;
    tokio::spawn(async move {
        for id in ids {
            match super::monitors::replay_before(&st, &org, id, from).await {
                Ok(n) => tracing::info!(org = %org, monitor = id, transitions = n, "status page history filled from the monitor's data"),
                Err(e) => tracing::warn!(org = %org, monitor = id, error = %e, "filling a status page's history from a monitor failed"),
            }
        }
    });
}

fn input_monitor_ids(input: &StatusPageInput) -> Vec<i64> {
    let mut ids: Vec<i64> = input.components.iter().flat_map(|c| c.monitors.iter().copied()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn monitor_ids<'a>(components: impl IntoIterator<Item = &'a StoredComponent>) -> Vec<i64> {
    let mut ids: Vec<i64> = components.into_iter().flat_map(|c| c.monitors.iter().copied()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn detail(page: PageRow, notices: Vec<StatusPageNotice>, monitors: &HashMap<i64, LinkedMonitor>, range: (i64, i64)) -> StatusPageDetail {
    let open: Vec<&[NoticeImpact]> = notices.iter().filter(|n| n.resolved_at.is_none()).map(|n| n.impacts.as_slice()).collect();
    let components = current_components(&stored_components(page.components), &open, monitors, range);
    StatusPageDetail {
        overall_status: worst(components.iter().map(|c| c.current_status)),
        components,
        notices,
        id: page.id,
        name: page.name,
        slug: page.slug,
        visibility: visibility(&page.visibility),
        description: page.description,
        logo_url: page.logo_url,
        email_subscriptions: page.email_subscriptions,
        slack_subscriptions: page.slack_subscriptions,
        visualization: visualization(&page.visualization),
        auto_notice: page.auto_notice,
        created_by: page.created_by,
        updated_by: page.updated_by,
        created_at: page.created_at,
        updated_at: page.updated_at,
    }
}

async fn load(st: &AppState, org: &str, id: &str) -> Result<StatusPageDetail, ApiError> {
    let page = page_row(st, org, id).await?;
    let notices = notices(st, org, &page.id).await?;
    let range = history_range(now_ms());
    let monitors = linked_monitors(st, org, &monitor_ids(&stored_components(page.components.clone())), range.0).await?;
    Ok(detail(page, notices, &monitors, range))
}

/// The detail as `/status/<slug>` shows it: authors and incident links left out.
fn public(d: StatusPageDetail) -> PublicStatusPage {
    let notices = d
        .notices
        .into_iter()
        .map(|n| StatusPageNotice { incident_id: None, created_by: None, updates: n.updates.into_iter().map(|u| NoticeUpdate { created_by: None, ..u }).collect(), ..n })
        .collect();
    PublicStatusPage {
        name: d.name,
        slug: d.slug,
        visibility: d.visibility,
        description: d.description,
        logo_url: d.logo_url,
        email_subscriptions: d.email_subscriptions,
        slack_subscriptions: d.slack_subscriptions,
        visualization: d.visualization,
        components: public_components(d.components),
        overall_status: d.overall_status,
        notices,
        updated_at: d.updated_at,
    }
}

fn slug_taken(e: sqlx::Error, slug: &str) -> ApiError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => ApiError::BadRequest(format!("The slug '{slug}' is already taken")),
        _ => e.into(),
    }
}

/// The page's components, locked for the rest of the transaction.
async fn lock_components(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, org: &str, id: &str) -> Result<Vec<StoredComponent>, ApiError> {
    if !is_uuid(id) {
        return Err(page_not_found());
    }
    let row: Option<(Value,)> = sqlx::query_as("SELECT components FROM status_pages WHERE org_id = $1 AND id = $2::uuid FOR UPDATE").bind(org).bind(id).fetch_optional(&mut **tx).await?;
    row.map(|(c,)| stored_components(c)).ok_or_else(page_not_found)
}

/// Notice activity counts as an update of the page.
async fn touch(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, ctx: &AuthContext, id: &str) -> Result<(), ApiError> {
    sqlx::query("UPDATE status_pages SET updated_at = now(), updated_by = $3::uuid WHERE org_id = $1 AND id = $2::uuid").bind(&ctx.org_id).bind(id).bind(&ctx.user_id).execute(&mut **tx).await?;
    Ok(())
}

// ================================================================ handlers

#[utoipa::path(get, path = "/api/v1/status-pages", operation_id = "list_status_pages", responses((status = 200, body = Vec<StatusPageSummary>)), tag = "incidents")]
pub async fn list(State(st): State<AppState>, ctx: AuthContext) -> ApiResult<Vec<StatusPageSummary>> {
    let pages: Vec<PageRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{} WHERE p.org_id = $1 ORDER BY lower(p.name), p.slug", page_select()))).bind(&ctx.org_id).fetch_all(&st.postgres).await?;
    let open: Vec<(String, Value)> =
        sqlx::query_as("SELECT page_id::text, impacts FROM status_page_notices WHERE org_id = $1 AND resolved_at IS NULL").bind(&ctx.org_id).fetch_all(&st.postgres).await?;
    let mut by_page: HashMap<String, Vec<Vec<NoticeImpact>>> = HashMap::new();
    for (page, i) in open {
        by_page.entry(page).or_default().push(impacts(i));
    }
    // Current statuses only: no history needed.
    let now = now_ms();
    let all: Vec<StoredComponent> = pages.iter().flat_map(|p| stored_components(p.components.clone())).collect();
    let monitors = linked_monitors(&st, &ctx.org_id, &monitor_ids(&all), now).await?;
    Ok(Json(
        pages
            .into_iter()
            .map(|p| {
                let notices = by_page.remove(&p.id).unwrap_or_default();
                let open: Vec<&[NoticeImpact]> = notices.iter().map(Vec::as_slice).collect();
                let components = current_components(&stored_components(p.components), &open, &monitors, (now, now));
                StatusPageSummary {
                    component_count: components.len() as i64,
                    overall_status: worst(components.iter().map(|c| c.current_status)),
                    open_notices: notices.len() as i64,
                    id: p.id,
                    name: p.name,
                    slug: p.slug,
                    visibility: visibility(&p.visibility),
                    updated_by: p.updated_by,
                    updated_at: p.updated_at,
                }
            })
            .collect(),
    ))
}

#[utoipa::path(post, path = "/api/v1/status-pages", operation_id = "create_status_page", request_body = StatusPageInput,
    responses((status = 200, body = StatusPageDetail), (status = 400, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn create(State(st): State<AppState>, Writer(ctx): Writer, Json(mut input): Json<StatusPageInput>) -> ApiResult<StatusPageDetail> {
    let monitors = linked_monitors(&st, &ctx.org_id, &input_monitor_ids(&input), now_ms()).await?;
    let components = check_page(&mut input, &[], now_ms(), &monitors).map_err(ApiError::BadRequest)?;
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM status_pages WHERE org_id = $1").bind(&ctx.org_id).fetch_one(&st.postgres).await?;
    if count >= MAX_PAGES {
        return Err(ApiError::BadRequest(format!("An organization can have at most {MAX_PAGES} status pages")));
    }
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO status_pages (org_id, name, slug, visibility, description, components, created_by, updated_by, logo_url, email_subscriptions, slack_subscriptions, visualization, auto_notice) \
         VALUES ($1, $2, $3, $4, $5, $6, $7::uuid, $7::uuid, $8, $9, $10, $11, $12) RETURNING id::text",
    )
    .bind(&ctx.org_id)
    .bind(&input.name)
    .bind(&input.slug)
    .bind(input.visibility.as_str())
    .bind(&input.description)
    .bind(json(&components))
    .bind(&ctx.user_id)
    .bind(&input.logo_url)
    .bind(input.email_subscriptions)
    .bind(input.slack_subscriptions)
    .bind(input.visualization.as_str())
    .bind(input.auto_notice)
    .fetch_one(&st.postgres)
    .await
    .map_err(|e| slug_taken(e, &input.slug))?;
    prefill(&st, &ctx.org_id, &components, input.prefill_days);
    ctx.audit(&st, "status_page.created", &input.slug, &format!("{} ({}, {} components)", input.name, input.visibility.as_str(), components.len())).await;
    Ok(Json(load(&st, &ctx.org_id, &id).await?))
}

#[utoipa::path(get, path = "/api/v1/status-pages/{id}", operation_id = "get_status_page", params(("id" = String, Path)),
    responses((status = 200, body = StatusPageDetail), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn get_one(State(st): State<AppState>, ctx: AuthContext, Path(id): Path<String>) -> ApiResult<StatusPageDetail> {
    Ok(Json(load(&st, &ctx.org_id, &id).await?))
}

/// Replaces the page's fields and components. Components sent with the id of an existing one keep
/// it (and its notice history); the others get new ids.
#[utoipa::path(put, path = "/api/v1/status-pages/{id}", operation_id = "update_status_page", params(("id" = String, Path)), request_body = StatusPageInput,
    responses((status = 200, body = StatusPageDetail), (status = 400, body = crate::error::ErrorBody), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn update(State(st): State<AppState>, Writer(ctx): Writer, Path(id): Path<String>, Json(mut input): Json<StatusPageInput>) -> ApiResult<StatusPageDetail> {
    let mut tx = st.postgres.begin().await?;
    let existing = lock_components(&mut tx, &ctx.org_id, &id).await?;
    let monitors = linked_monitors(&st, &ctx.org_id, &input_monitor_ids(&input), now_ms()).await?;
    let components = check_page(&mut input, &existing, now_ms(), &monitors).map_err(ApiError::BadRequest)?;
    sqlx::query(
        "UPDATE status_pages SET name = $3, slug = $4, visibility = $5, description = $6, components = $7, updated_by = $8::uuid, updated_at = now(), \
         logo_url = $9, email_subscriptions = $10, slack_subscriptions = $11, visualization = $12, auto_notice = $13 WHERE org_id = $1 AND id = $2::uuid",
    )
    .bind(&ctx.org_id)
    .bind(&id)
    .bind(&input.name)
    .bind(&input.slug)
    .bind(input.visibility.as_str())
    .bind(&input.description)
    .bind(json(&components))
    .bind(&ctx.user_id)
    .bind(&input.logo_url)
    .bind(input.email_subscriptions)
    .bind(input.slack_subscriptions)
    .bind(input.visualization.as_str())
    .bind(input.auto_notice)
    .execute(&mut *tx)
    .await
    .map_err(|e| slug_taken(e, &input.slug))?;
    tx.commit().await?;
    prefill(&st, &ctx.org_id, &components, input.prefill_days);
    ctx.audit(&st, "status_page.updated", &input.slug, &format!("{} ({}, {} components)", input.name, input.visibility.as_str(), components.len())).await;
    Ok(Json(load(&st, &ctx.org_id, &id).await?))
}

#[utoipa::path(delete, path = "/api/v1/status-pages/{id}", operation_id = "delete_status_page", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn delete(State(st): State<AppState>, Writer(ctx): Writer, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    if !is_uuid(&id) {
        return Err(page_not_found());
    }
    let row: Option<(String, String)> =
        sqlx::query_as("DELETE FROM status_pages WHERE org_id = $1 AND id = $2::uuid RETURNING slug, name").bind(&ctx.org_id).bind(&id).fetch_optional(&st.postgres).await?;
    let Some((slug, name)) = row else { return Err(page_not_found()) };
    ctx.audit(&st, "status_page.deleted", &slug, &name).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Opens a notice with its first update.
#[utoipa::path(post, path = "/api/v1/status-pages/{id}/notices", operation_id = "create_status_page_notice", params(("id" = String, Path)), request_body = NoticeInput,
    responses((status = 200, body = StatusPageDetail), (status = 400, body = crate::error::ErrorBody), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn create_notice(State(st): State<AppState>, Writer(ctx): Writer, Path(id): Path<String>, Json(input): Json<NoticeInput>) -> ApiResult<StatusPageDetail> {
    let title = required(&input.title, "The title", MAX_TITLE_CHARS).map_err(ApiError::BadRequest)?;
    let message = required(&input.message, "The message", MAX_MESSAGE_CHARS).map_err(ApiError::BadRequest)?;
    let mut tx = st.postgres.begin().await?;
    let components = lock_components(&mut tx, &ctx.org_id, &id).await?;
    check_impacts(&input.impacts, &components).map_err(ApiError::BadRequest)?;
    if let Some(ir) = input.incident_id {
        let found: Option<(i32,)> = sqlx::query_as("SELECT public_id FROM incidents WHERE org_id = $1 AND public_id = $2").bind(&ctx.org_id).bind(ir).fetch_optional(&mut *tx).await?;
        if found.is_none() {
            return Err(ApiError::BadRequest(format!("Incident IR-{ir} not found")));
        }
    }
    let resolved = input.status == NoticeStatus::Resolved;
    let (notice,): (String,) = sqlx::query_as(
        "INSERT INTO status_page_notices (org_id, page_id, title, status, impacts, incident_id, created_by, resolved_at) \
         VALUES ($1, $2::uuid, $3, $4, $5, $6, $7::uuid, CASE WHEN $8 THEN now() END) RETURNING id::text",
    )
    .bind(&ctx.org_id)
    .bind(&id)
    .bind(&title)
    .bind(input.status.as_str())
    .bind(json(&input.impacts))
    .bind(input.incident_id)
    .bind(&ctx.user_id)
    .bind(resolved)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO status_page_notice_updates (org_id, notice_id, status, message, impacts, created_by) VALUES ($1, $2::uuid, $3, $4, $5, $6::uuid)")
        .bind(&ctx.org_id)
        .bind(&notice)
        .bind(input.status.as_str())
        .bind(&message)
        .bind(json(&input.impacts))
        .bind(&ctx.user_id)
        .execute(&mut *tx)
        .await?;
    touch(&mut tx, &ctx, &id).await?;
    tx.commit().await?;
    ctx.audit(&st, "status_page.notice_created", &notice, &format!("{title} ({})", input.status.as_str())).await;
    Ok(Json(load(&st, &ctx.org_id, &id).await?))
}

/// Posts an update to an open notice; `resolved` resolves it.
#[utoipa::path(post, path = "/api/v1/status-pages/{id}/notices/{notice_id}/updates", operation_id = "update_status_page_notice", params(("id" = String, Path), ("notice_id" = String, Path)),
    request_body = NoticeUpdateInput,
    responses((status = 200, body = StatusPageDetail), (status = 400, body = crate::error::ErrorBody), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn update_notice(State(st): State<AppState>, Writer(ctx): Writer, Path((id, notice_id)): Path<(String, String)>, Json(input): Json<NoticeUpdateInput>) -> ApiResult<StatusPageDetail> {
    let message = required(&input.message, "The message", MAX_MESSAGE_CHARS).map_err(ApiError::BadRequest)?;
    if !is_uuid(&notice_id) {
        return Err(notice_not_found());
    }
    let mut tx = st.postgres.begin().await?;
    let components = lock_components(&mut tx, &ctx.org_id, &id).await?;
    let current: Option<(String, Value, bool)> =
        sqlx::query_as("SELECT title, impacts, resolved_at IS NOT NULL FROM status_page_notices WHERE org_id = $1 AND page_id = $2::uuid AND id = $3::uuid FOR UPDATE")
            .bind(&ctx.org_id)
            .bind(&id)
            .bind(&notice_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((title, current_impacts, resolved)) = current else { return Err(notice_not_found()) };
    if resolved {
        return Err(ApiError::BadRequest("The notice is resolved; open a new one instead".into()));
    }
    let new_impacts = match input.impacts {
        Some(i) => {
            check_impacts(&i, &components).map_err(ApiError::BadRequest)?;
            json(&i)
        }
        None => current_impacts,
    };
    let resolves = input.status == NoticeStatus::Resolved;
    sqlx::query("INSERT INTO status_page_notice_updates (org_id, notice_id, status, message, impacts, created_by) VALUES ($1, $2::uuid, $3, $4, $5, $6::uuid)")
        .bind(&ctx.org_id)
        .bind(&notice_id)
        .bind(input.status.as_str())
        .bind(&message)
        .bind(&new_impacts)
        .bind(&ctx.user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE status_page_notices SET status = $3, impacts = $4, resolved_at = CASE WHEN $5 THEN now() END WHERE org_id = $1 AND id = $2::uuid")
        .bind(&ctx.org_id)
        .bind(&notice_id)
        .bind(input.status.as_str())
        .bind(&new_impacts)
        .bind(resolves)
        .execute(&mut *tx)
        .await?;
    touch(&mut tx, &ctx, &id).await?;
    tx.commit().await?;
    let action = if resolves { "status_page.notice_resolved" } else { "status_page.notice_updated" };
    ctx.audit(&st, action, &notice_id, &format!("{title} ({})", input.status.as_str())).await;
    Ok(Json(load(&st, &ctx.org_id, &id).await?))
}

/// Deletes a notice posted by mistake, with its updates; it no longer counts in the uptime bars.
#[utoipa::path(delete, path = "/api/v1/status-pages/{id}/notices/{notice_id}", operation_id = "delete_status_page_notice", params(("id" = String, Path), ("notice_id" = String, Path)),
    responses((status = 204), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn delete_notice(State(st): State<AppState>, Writer(ctx): Writer, Path((id, notice_id)): Path<(String, String)>) -> Result<StatusCode, ApiError> {
    if !is_uuid(&id) || !is_uuid(&notice_id) {
        return Err(notice_not_found());
    }
    let row: Option<(String,)> = sqlx::query_as("DELETE FROM status_page_notices WHERE org_id = $1 AND page_id = $2::uuid AND id = $3::uuid RETURNING title")
        .bind(&ctx.org_id)
        .bind(&id)
        .bind(&notice_id)
        .fetch_optional(&st.postgres)
        .await?;
    let Some((title,)) = row else { return Err(notice_not_found()) };
    ctx.audit(&st, "status_page.notice_deleted", &notice_id, &title).await;
    Ok(StatusCode::NO_CONTENT)
}

/// The read-only page at `/status/<slug>`, without sign-in. Public pages answer to anyone; internal
/// pages only to signed-in members of the page's org. Everyone else gets 404, as for an unknown slug.
#[utoipa::path(get, path = "/api/v1/public/status-pages/{slug}", operation_id = "get_public_status_page", params(("slug" = String, Path)),
    responses((status = 200, body = PublicStatusPage), (status = 404, body = crate::error::ErrorBody)), tag = "incidents")]
pub async fn get_public(State(st): State<AppState>, ctx: Option<AuthContext>, Path(slug): Path<String>) -> ApiResult<PublicStatusPage> {
    // The slug is unique across the instance; the org comes from the page it names, never from the request.
    let row: Option<(String, String, String)> = sqlx::query_as("SELECT org_id, id::text, visibility FROM status_pages WHERE slug = $1").bind(&slug).fetch_optional(&st.postgres).await?;
    let Some((org, id, vis)) = row else { return Err(page_not_found()) };
    let member = ctx.is_some_and(|c| c.org_id == org);
    if visibility(&vis) != StatusPageVisibility::Public && !member {
        return Err(page_not_found());
    }
    Ok(Json(public(load(&st, &org, &id).await?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ComponentStatus::*;

    fn component(id: &str, status: ComponentStatus) -> StoredComponent {
        StoredComponent { id: id.into(), name: id.to_uppercase(), group: None, status, created_at: Some(1_000), monitors: vec![], alert_impact: MajorOutage }
    }

    fn impact(id: &str, impact: ComponentStatus) -> NoticeImpact {
        NoticeImpact { component_id: id.into(), impact }
    }

    fn input(components: &[(&str, Option<&str>, Option<&str>)]) -> StatusPageInput {
        StatusPageInput {
            name: " Storefront status ".into(),
            slug: "storefront".into(),
            visibility: StatusPageVisibility::Public,
            description: "".into(),
            logo_url: "".into(),
            email_subscriptions: false,
            slack_subscriptions: false,
            visualization: StatusPageVisualization::BarsAndUptime,
            auto_notice: false,
            prefill_days: 0,
            components: components
                .iter()
                .map(|(name, group, id)| StatusPageComponentInput { id: id.map(Into::into), name: name.to_string(), group: group.map(Into::into), status: Operational, monitors: vec![], alert_impact: MajorOutage })
                .collect(),
        }
    }

    #[test]
    fn statuses_are_ordered_from_best_to_worst() {
        assert_eq!(worst([]), Operational);
        assert_eq!(worst([DegradedPerformance, MajorOutage, PartialOutage]), MajorOutage);
        assert_eq!(worst([Operational, DegradedPerformance]), DegradedPerformance);
        assert_eq!(serde_json::to_value(DegradedPerformance).unwrap(), "degraded_performance");
    }

    #[test]
    fn open_notices_make_components_worse_but_never_better() {
        let components = [component("checkout", Operational), component("search", PartialOutage), component("cart", Operational)];
        let first = [impact("checkout", DegradedPerformance), impact("search", DegradedPerformance)];
        let second = [impact("checkout", MajorOutage), impact("gone", MajorOutage)];
        let current = current_components(&components, &[&first, &second], &HashMap::new(), (0, 100));
        let statuses: Vec<_> = current.iter().map(|c| (c.id.as_str(), c.status, c.current_status)).collect();
        assert_eq!(statuses, [("checkout", Operational, MajorOutage), ("search", PartialOutage, PartialOutage), ("cart", Operational, Operational)]);
    }

    #[test]
    fn slugs_are_lowercase_letters_digits_and_inner_dashes() {
        for ok in ["status", "shop-status-2", "a", "9"] {
            assert_eq!(check_slug(ok), Ok(()), "{ok}");
        }
        for bad in ["", "Status", "-status", "status-", "with space", "with_underscore", "é", &"x".repeat(MAX_SLUG_CHARS + 1)] {
            assert!(check_slug(bad).unwrap_err().contains("lowercase letters, digits and dashes"), "{bad}");
        }
    }

    #[test]
    fn required_texts_are_trimmed_and_bounded() {
        assert_eq!(required("  Checkout  ", "The name", 10), Ok("Checkout".into()));
        assert_eq!(required("   ", "The name", 10), Err("The name is required".into()));
        assert_eq!(required("abcdefghijk", "The name", 10), Err("The name is at most 10 characters".into()));
    }

    #[test]
    fn component_ids_are_random_and_prefixed() {
        let (a, b) = (new_component_id(), new_component_id());
        assert_ne!(a, b);
        assert!(a.starts_with("c_") && a.len() == 14 && a[2..].bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()), "{a}");
    }

    #[test]
    fn pages_keep_known_component_ids_and_give_new_ones_random_ids() {
        let existing = [component("c_checkout", MajorOutage)];
        let mut page = input(&[(" Checkout ", Some(" Storefront "), Some("c_checkout")), ("Search", Some(" "), Some("c_forged")), ("Cart", None, None)]);
        let stored = check_page(&mut page, &existing, 2_000, &HashMap::new()).unwrap();
        assert_eq!(page.name, "Storefront status");
        // A kept component keeps the time it was added; new ones are stamped now.
        assert_eq!(stored[0], StoredComponent { monitors: vec![], alert_impact: MajorOutage, id: "c_checkout".into(), name: "Checkout".into(), group: Some("Storefront".into()), status: Operational, created_at: Some(1_000) });
        assert_eq!((stored[1].created_at, stored[2].created_at), (Some(2_000), Some(2_000)));
        assert_eq!((stored[1].name.as_str(), stored[1].group.as_deref()), ("Search", None));
        assert!(stored[1].id.starts_with("c_") && stored[1].id != "c_forged");
        assert!(stored[2].id.starts_with("c_") && stored[2].id != stored[1].id);
    }

    #[test]
    fn pages_are_rejected_with_clear_errors() {
        let check = |mut page: StatusPageInput| check_page(&mut page, &[], 0, &HashMap::new()).unwrap_err();
        let mut nameless = input(&[]);
        nameless.name = " ".into();
        assert_eq!(check(nameless), "The name is required");
        let mut bad_slug = input(&[]);
        bad_slug.slug = "Shop".into();
        assert!(check(bad_slug).contains("dashes"));
        let mut long = input(&[]);
        long.description = "x".repeat(MAX_DESCRIPTION_CHARS + 1);
        assert_eq!(check(long), "The description is at most 1000 characters");
        assert_eq!(check(input(&[("Checkout", None, None), (" checkout", None, None)])), "Component 'checkout' appears twice");
        assert_eq!(check(input(&[("", None, None)])), "The component name is required");
        let many: Vec<String> = (0..=MAX_COMPONENTS).map(|i| format!("c{i}")).collect();
        let many: Vec<(&str, Option<&str>, Option<&str>)> = many.iter().map(|n| (n.as_str(), None, None)).collect();
        assert_eq!(check(input(&many)), "A status page has at most 100 components");
        let mut long_prefill = input(&[]);
        long_prefill.prefill_days = HISTORY_DAYS as u16 + 1;
        assert_eq!(check(long_prefill), "History can be filled for at most 60 days");
    }

    #[test]
    fn logos_are_http_or_https_urls() {
        let check = |url: &str| {
            let mut page = input(&[]);
            page.logo_url = url.into();
            check_page(&mut page, &[], 0, &HashMap::new()).map(|_| page.logo_url)
        };
        assert_eq!(check(""), Ok("".into()));
        assert_eq!(check(" https://cdn.example.com/logo.png "), Ok("https://cdn.example.com/logo.png".into()));
        for bad in ["javascript:alert(1)", "data:image/png;base64,AAAA", "ftp://example.com/logo.png", "logo.png"] {
            assert_eq!(check(bad), Err("The logo must be an http or https URL".into()), "{bad}");
        }
        assert_eq!(check(&format!("https://example.com/{}", "x".repeat(MAX_URL_CHARS))), Err("The logo URL is at most 2048 characters".into()));
    }

    #[test]
    fn visualization_defaults_to_bars_and_uptime() {
        let page: StatusPageInput = serde_json::from_value(serde_json::json!({"name": "Shop", "slug": "shop", "visibility": "public"})).unwrap();
        assert_eq!(page.visualization, StatusPageVisualization::BarsAndUptime);
        assert_eq!(visualization("bars"), StatusPageVisualization::Bars);
        assert_eq!(visualization("names"), StatusPageVisualization::Names);
        assert_eq!(StatusPageVisualization::Names.as_str(), "names");
    }

    #[test]
    fn impacts_name_components_of_the_page_once() {
        let components = [component("checkout", Operational), component("search", Operational)];
        assert_eq!(check_impacts(&[impact("checkout", MajorOutage), impact("search", DegradedPerformance)], &components), Ok(()));
        assert_eq!(check_impacts(&[impact("cart", MajorOutage)], &components), Err("Component 'cart' is not on this status page".into()));
        assert_eq!(check_impacts(&[impact("checkout", MajorOutage), impact("checkout", PartialOutage)], &components), Err("Component 'CHECKOUT' is impacted twice".into()));
        assert_eq!(check_impacts(&[impact("checkout", Operational)], &components), Err("The impact on 'CHECKOUT' must be degraded performance, partial outage or major outage".into()));
    }

    fn linked(name: &str, status: MonitorStatus, draft: bool) -> LinkedMonitor {
        LinkedMonitor { name: name.into(), status, draft, groups: vec![], since: None }
    }

    #[test]
    fn monitors_map_alert_to_the_components_alert_impact_and_warn_to_degraded() {
        assert_eq!(monitor_impact(MonitorStatus::Alert, PartialOutage), PartialOutage);
        assert_eq!(monitor_impact(MonitorStatus::Alert, MajorOutage), MajorOutage);
        assert_eq!(monitor_impact(MonitorStatus::Warn, MajorOutage), DegradedPerformance);
        assert_eq!(monitor_impact(MonitorStatus::Ok, MajorOutage), Operational);
        assert_eq!(monitor_impact(MonitorStatus::NoData, MajorOutage), Operational, "no data says nothing about the component");
    }

    #[test]
    fn a_component_follows_the_worst_of_its_monitors_its_status_and_open_notices() {
        let mut api = component("api", Operational);
        api.monitors = vec![1, 2, 99];
        api.alert_impact = PartialOutage;
        let mut db = component("db", Operational);
        db.monitors = vec![1];
        let monitors = HashMap::from([(1, linked("API latency", MonitorStatus::Warn, false)), (2, linked("API errors", MonitorStatus::Alert, false))]);
        let current = current_components(&[api, db], &[&[impact("db", MajorOutage)]], &monitors, (0, 100));
        assert_eq!(current.iter().map(|c| (c.id.as_str(), c.current_status)).collect::<Vec<_>>(), [("api", PartialOutage), ("db", MajorOutage)]);
        let refs: Vec<_> = current[0].monitors.iter().map(|m| (m.id, m.name.as_str(), m.status)).collect();
        assert_eq!(refs, [(1, "API latency", MonitorStatus::Warn), (2, "API errors", MonitorStatus::Alert)], "a deleted monitor (99) is left out");
    }

    #[test]
    fn components_link_existing_monitors_that_arent_drafts() {
        let monitors = HashMap::from([(1, linked("API latency", MonitorStatus::Ok, false)), (2, linked("Draft", MonitorStatus::Ok, true))]);
        let with = |ids: Vec<i64>, alert_impact: ComponentStatus| {
            let mut page = input(&[("API", Some("app1"), None)]);
            page.components[0].monitors = ids;
            page.components[0].alert_impact = alert_impact;
            check_page(&mut page, &[], 0, &monitors)
        };
        let stored = with(vec![1, 1], PartialOutage).unwrap();
        assert_eq!((stored[0].monitors.clone(), stored[0].alert_impact), (vec![1], PartialOutage), "duplicates are dropped");
        assert_eq!(with(vec![42], MajorOutage).unwrap_err(), "Monitor 42 doesn't exist");
        assert_eq!(with(vec![2], MajorOutage).unwrap_err(), "Monitor 'Draft' is a draft: publish it before linking it to a status page");
        assert_eq!(with(vec![1], Operational).unwrap_err(), "A monitor's alert must make 'API' degraded, partially or majorly out");
        assert_eq!(with((0..=MAX_COMPONENT_MONITORS as i64).collect(), MajorOutage).unwrap_err(), format!("A component follows at most {MAX_COMPONENT_MONITORS} monitors"));
        let stored_json = serde_json::to_value(&with(vec![], MajorOutage).unwrap()[0]).unwrap();
        assert!(stored_json.get("monitors").is_none(), "components without monitors are stored as before: {stored_json}");
    }

    #[test]
    fn a_monitors_groups_become_steps_from_their_transitions() {
        let t = |group: &str, at, from, to| MonitorTransition { group: group.into(), at, from, to };
        let steps = group_steps(&[t("a", 100, MonitorStatus::Ok, MonitorStatus::Alert), t("a", 200, MonitorStatus::Alert, MonitorStatus::Ok)], &[("a".into(), MonitorStatus::Ok), ("b".into(), MonitorStatus::Warn)]);
        assert_eq!(steps, vec![vec![(i64::MIN, MonitorStatus::Ok), (100, MonitorStatus::Alert), (200, MonitorStatus::Ok)], vec![(i64::MIN, MonitorStatus::Warn)]]);
    }

    #[test]
    fn history_is_the_worst_of_every_group_of_every_monitor_over_time() {
        use MonitorStatus as M;
        // Monitor 1, group a: alert 100–200. Group b: warn 150–300. Monitor 2: alert from 250 on.
        let groups = vec![vec![(i64::MIN, M::Ok), (100, M::Alert), (200, M::Ok)], vec![(i64::MIN, M::Ok), (150, M::Warn), (300, M::Ok)], vec![(i64::MIN, M::Ok), (250, M::Alert)]];
        let seg = |from, to, impact| HistorySegment { from, to, impact };
        assert_eq!(component_history(&groups, MajorOutage, 0, 400), vec![seg(100, 200, MajorOutage), seg(200, 250, DegradedPerformance), seg(250, 400, MajorOutage)]);
        assert_eq!(component_history(&groups, PartialOutage, 120, 180), vec![seg(120, 180, PartialOutage)], "clipped to the range");
        assert!(component_history(&[vec![(i64::MIN, M::NoData)]], MajorOutage, 0, 400).is_empty());
    }

    #[test]
    fn the_public_page_names_no_monitors() {
        let mut api = component("api", Operational);
        api.monitors = vec![1];
        let mut m = linked("API errors", MonitorStatus::Alert, false);
        m.groups = vec![vec![(i64::MIN, MonitorStatus::Ok), (10, MonitorStatus::Alert), (20, MonitorStatus::Ok)]];
        let components = current_components(&[api], &[], &HashMap::from([(1, m)]), (0, 100));
        let page = public_components(components);
        assert!(page[0].monitors.is_empty());
        assert_eq!((page[0].current_status, page[0].history.len()), (MajorOutage, 1), "its status and history stay");
    }

    #[test]
    fn a_linked_monitors_alert_declares_one_incident_until_it_is_resolved() {
        use IncidentAction::*;
        let open = |recovered| Some(LatestLink { incident_open: true, recovered });
        let resolved = Some(LatestLink { incident_open: false, recovered: true });
        assert_eq!(incident_action(MonitorStatus::Alert, false, None), Declare);
        assert_eq!(incident_action(MonitorStatus::Alert, false, open(false)), Nothing, "still alerting: same incident");
        assert_eq!(incident_action(MonitorStatus::Alert, false, open(true)), AlertingAgain, "alerts again while its incident is open");
        assert_eq!(incident_action(MonitorStatus::Alert, false, resolved), Declare, "a new alert after the incident was resolved");
        assert_eq!(incident_action(MonitorStatus::Alert, true, None), Nothing, "muted or draft monitors declare nothing");
        assert_eq!(incident_action(MonitorStatus::Warn, false, None), Nothing, "warnings only degrade the component");
        assert_eq!(incident_action(MonitorStatus::Ok, false, open(false)), Recovered, "noted, the incident stays open");
        assert_eq!(incident_action(MonitorStatus::Ok, false, open(true)), Nothing);
        assert_eq!(incident_action(MonitorStatus::NoData, false, open(false)), Nothing, "no data isn't a recovery");
    }

    #[test]
    fn incidents_take_their_severity_from_the_monitors_priority() {
        assert_eq!(severity_of(Some(1)), "SEV-1");
        assert_eq!(severity_of(Some(5)), "SEV-5");
        assert_eq!(severity_of(None), "SEV-3");
        assert_eq!(severity_of(Some(9)), "SEV-3");
    }

    /// The whole flow on Postgres: a linked monitor's alert declares an incident (with a notice on pages that ask
    /// for one), evaluating again adds nothing, recovery and a new alert are noted on it, and after it's resolved
    /// the next alert declares a new one. Needs OC_TEST_POSTGRES_URL and OC_TEST_CLICKHOUSE_URL.
    #[tokio::test]
    async fn linked_monitors_declare_incidents_and_open_notices() {
        let Some((_, states)) = crate::test_support::replicas(1).await else { return };
        let st = &states[0];
        let org = crate::test_support::new_org(st, "stp-incidents").await;
        let monitor = |name: &str| {
            sqlx::query_scalar::<_, i64>("INSERT INTO monitors (org_id, name, type, query, definition, status, priority, tags, draft) VALUES ($1, $2, 'metric', 'avg:system.cpu.user{*}', '{}'::jsonb, 'ok', 1, '{}', false) RETURNING id")
                .bind(&org)
                .bind(name.to_string())
                .fetch_one(&st.postgres)
        };
        let (api, unlinked) = (monitor("API errors").await.unwrap(), monitor("Unlinked").await.unwrap());
        let components = serde_json::json!([{"id": "c_api", "name": "API", "group": "app1", "status": "operational", "monitors": [api], "alert_impact": "partial_outage"}]);
        for (slug, auto) in [("app1-public", false), ("app1-internal", true)] {
            sqlx::query("INSERT INTO status_pages (org_id, name, slug, visibility, components, auto_notice) VALUES ($1, $2, $3, 'internal', $4, $5)")
                .bind(&org)
                .bind(slug)
                .bind(format!("{slug}-{}", crate::routes::metrics::now_ms()))
                .bind(&components)
                .bind(auto)
                .execute(&st.postgres)
                .await
                .unwrap();
        }
        let set = |id: i64, status: &str| sqlx::query("UPDATE monitors SET status = $2 WHERE id = $1").bind(id).bind(status.to_string()).execute(&st.postgres);
        let count = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql).bind(&org).fetch_one(&st.postgres);
        let incidents = || count("SELECT count(*) FROM incidents WHERE org_id = $1");
        let notes = || count("SELECT count(*) FROM incident_events e JOIN incidents i ON i.id = e.incident_id WHERE i.org_id = $1 AND e.kind = 'note'");

        set(api, "alert").await.unwrap();
        set(unlinked, "alert").await.unwrap();
        for _ in 0..2 {
            after_evaluation(st, api).await.unwrap();
            after_evaluation(st, unlinked).await.unwrap();
        }
        assert_eq!(incidents().await.unwrap(), 1, "one incident, for the linked monitor only");
        let (severity, detection, title): (String, String, String) =
            sqlx::query_as("SELECT severity, detection_method, title FROM incidents WHERE org_id = $1").bind(&org).fetch_one(&st.postgres).await.unwrap();
        assert_eq!((severity.as_str(), detection.as_str(), title.as_str()), ("SEV-1", "monitor", "API errors is alerting"));
        let notices: Vec<(String, Value)> =
            sqlx::query_as("SELECT n.status, n.impacts FROM status_page_notices n WHERE n.org_id = $1 AND n.incident_id IS NOT NULL").bind(&org).fetch_all(&st.postgres).await.unwrap();
        assert_eq!(notices, vec![("investigating".to_string(), serde_json::json!([{"componentId": "c_api", "impact": "partial_outage"}]))], "only the page that asks for it");

        set(api, "ok").await.unwrap();
        after_evaluation(st, api).await.unwrap();
        set(api, "alert").await.unwrap();
        after_evaluation(st, api).await.unwrap();
        assert_eq!((incidents().await.unwrap(), notes().await.unwrap()), (1, 2), "recovery and the new alert are noted on the open incident");

        sqlx::query("UPDATE incidents SET status = 'resolved' WHERE org_id = $1").bind(&org).execute(&st.postgres).await.unwrap();
        after_evaluation(st, api).await.unwrap();
        assert_eq!(incidents().await.unwrap(), 2, "an alert after the incident was resolved declares a new one");
        sqlx::query("DELETE FROM orgs WHERE id = $1").bind(&org).execute(&st.postgres).await.unwrap();
    }

    #[test]
    fn a_monitor_lists_the_components_following_it_on_every_page() {
        let mut api = component("c_api", Operational);
        api.monitors = vec![7];
        let ui = component("c_ui", Operational);
        let pages = vec![("p1".to_string(), "App1".to_string(), json(&vec![api.clone(), ui])), ("p2".to_string(), "Internal".to_string(), json(&vec![api]))];
        let got: Vec<_> = components_following(&pages, 7).into_iter().map(|c| (c.page_id, c.page_name, c.component_id)).collect();
        assert_eq!(got, [("p1".to_string(), "App1".to_string(), "c_api".to_string()), ("p2".to_string(), "Internal".to_string(), "c_api".to_string())]);
        assert!(components_following(&pages, 8).is_empty());
    }
}
