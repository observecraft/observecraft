//! Kubernetes and ECS Explorers (Datadog's orchestrator explorer), built from what the collectors send:
//! - objects: `otel.k8s_resources` (latest state of each object, refreshed every minute by the
//!   k8sobjects receiver; objects not seen for [`STALE_MINUTES`] are gone),
//! - events: `otel.k8s_events`,
//! - usage: kubeletstats pod / container / node gauges (or the Datadog Agent's kubelet check:
//!   kubernetes.cpu.usage.total, kubernetes.memory.working_set), averaged over the last 15 minutes like
//!   Datadog's resource utilization columns. Requests and limits come from the pod specs.
//!
//! - ECS tasks and containers: the awsecscontainermetrics receiver's task metadata metrics;
//!   containers and container images are derived from pod specs and ECS containers.
//!
//! Objects are read from `otel.k8s_inventory`: typed metadata columns plus a trimmed document of the
//! spec and status fields the columns are built from; the full object (`k8s_resources.Body`) is only
//! read for the detail panel. Rows depend on each other (owner chains, rollups, the clusters,
//! containers and images derived from pods) and on usage metrics, so an org's inventory is built
//! whole, at most once per [`INVENTORY_TTL`] (concurrent requests share one build), and explorers
//! filter, facet, group and sort it in memory.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::Json;
use oc_query::{glob, parse_query, Term};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::metrics::{name_list, now_ms, points_subquery, with_window, OPEN_END_MS};
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, OrgId};

/// Objects are pulled every minute; one not seen for this long has been deleted.
const STALE_MINUTES: u32 = 3;
/// Usage gauges: OpenTelemetry (kubeletstats; the `usage` names are the newer spellings), the
/// Datadog Agent's kubelet check, and ECS.
const K8S_USAGE: &[&str] = &[
    "k8s.pod.cpu.utilization",
    "k8s.pod.cpu.usage",
    "container.cpu.utilization",
    "container.cpu.usage",
    "k8s.node.cpu.utilization",
    "k8s.node.cpu.usage",
    "k8s.pod.memory.working_set",
    "container.memory.working_set",
    "k8s.node.memory.working_set",
];
const DD_USAGE: &[&str] = &["kubernetes.cpu.usage.total", "kubernetes.memory.working_set"];
/// What the Datadog Agent reports per live container (datadog_process.rs in the intake).
const AGENT_CONTAINER_METRICS: &[&str] = &["container.cpu.usage", "container.memory.usage", "container.memory.rss", "container.net.rcvd", "container.net.sent"];
const ECS_USAGE: &[&str] = &[
    "ecs.task.cpu.reserved",
    "container.cpu.reserved",
    "ecs.task.memory.reserved",
    "container.memory.reserved",
    "ecs.task.cpu.usage.vcpu",
    "container.cpu.usage.vcpu",
    "ecs.task.memory.usage",
    "container.memory.usage",
];
const MAX_OBJECTS: u64 = 50_000;
/// How long an org's built inventory is reused (objects are refreshed every minute).
pub const INVENTORY_TTL: Duration = Duration::from_secs(15);

/// The resource types of the explorer's "Select Resources" menu.
#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "lowercase")]
pub enum KubeKind {
    /// Processes of every host (process.* metrics: the Datadog Agent's live processes, or the
    /// OpenTelemetry hostmetrics process scraper).
    Processes,
    Clusters,
    Nodes,
    Namespaces,
    Pods,
    Deployments,
    ReplicaSets,
    DaemonSets,
    StatefulSets,
    Jobs,
    CronJobs,
    Services,
    Ingresses,
    PersistentVolumeClaims,
    PersistentVolumes,
    HorizontalPodAutoscalers,
    NetworkPolicies,
    PodDisruptionBudgets,
    LimitRanges,
    ResourceQuotas,
    ServiceAccounts,
    Roles,
    RoleBindings,
    ClusterRoles,
    ClusterRoleBindings,
    StorageClasses,
    CustomResourceDefinitions,
    /// Every container of every pod (and of ECS tasks).
    Containers,
    #[serde(rename = "container_images")]
    ContainerImages,
    #[serde(rename = "ecs_tasks")]
    EcsTasks,
    #[serde(rename = "ecs_task_definitions")]
    EcsTaskDefinitions,
    #[serde(rename = "ecs_services")]
    EcsServices,
    #[serde(rename = "ecs_clusters")]
    EcsClusters,
}

impl KubeKind {
    const ALL: [KubeKind; 33] = [
        KubeKind::Clusters,
        KubeKind::Nodes,
        KubeKind::Namespaces,
        KubeKind::Pods,
        KubeKind::Deployments,
        KubeKind::ReplicaSets,
        KubeKind::DaemonSets,
        KubeKind::StatefulSets,
        KubeKind::Jobs,
        KubeKind::CronJobs,
        KubeKind::Services,
        KubeKind::Ingresses,
        KubeKind::PersistentVolumeClaims,
        KubeKind::PersistentVolumes,
        KubeKind::HorizontalPodAutoscalers,
        KubeKind::NetworkPolicies,
        KubeKind::PodDisruptionBudgets,
        KubeKind::LimitRanges,
        KubeKind::ResourceQuotas,
        KubeKind::ServiceAccounts,
        KubeKind::Roles,
        KubeKind::RoleBindings,
        KubeKind::ClusterRoles,
        KubeKind::ClusterRoleBindings,
        KubeKind::StorageClasses,
        KubeKind::CustomResourceDefinitions,
        KubeKind::Containers,
        KubeKind::ContainerImages,
        KubeKind::EcsTasks,
        KubeKind::EcsTaskDefinitions,
        KubeKind::EcsServices,
        KubeKind::EcsClusters,
        KubeKind::Processes,
    ];

    /// The Kubernetes `kind` (None for resources derived from other data).
    pub(crate) fn api_kind(self) -> Option<&'static str> {
        Some(match self {
            KubeKind::Clusters
            | KubeKind::Containers
            | KubeKind::ContainerImages
            | KubeKind::EcsTasks
            | KubeKind::EcsTaskDefinitions
            | KubeKind::EcsServices
            | KubeKind::EcsClusters
            | KubeKind::Processes => return None,
            KubeKind::Nodes => "Node",
            KubeKind::Namespaces => "Namespace",
            KubeKind::Pods => "Pod",
            KubeKind::Deployments => "Deployment",
            KubeKind::ReplicaSets => "ReplicaSet",
            KubeKind::DaemonSets => "DaemonSet",
            KubeKind::StatefulSets => "StatefulSet",
            KubeKind::Jobs => "Job",
            KubeKind::CronJobs => "CronJob",
            KubeKind::Services => "Service",
            KubeKind::Ingresses => "Ingress",
            KubeKind::PersistentVolumeClaims => "PersistentVolumeClaim",
            KubeKind::PersistentVolumes => "PersistentVolume",
            KubeKind::HorizontalPodAutoscalers => "HorizontalPodAutoscaler",
            KubeKind::NetworkPolicies => "NetworkPolicy",
            KubeKind::PodDisruptionBudgets => "PodDisruptionBudget",
            KubeKind::LimitRanges => "LimitRange",
            KubeKind::ResourceQuotas => "ResourceQuota",
            KubeKind::ServiceAccounts => "ServiceAccount",
            KubeKind::Roles => "Role",
            KubeKind::RoleBindings => "RoleBinding",
            KubeKind::ClusterRoles => "ClusterRole",
            KubeKind::ClusterRoleBindings => "ClusterRoleBinding",
            KubeKind::StorageClasses => "StorageClass",
            KubeKind::CustomResourceDefinitions => "CustomResourceDefinition",
        })
    }

    fn from_api(kind: &str) -> Option<KubeKind> {
        KubeKind::ALL.into_iter().find(|k| k.api_kind() == Some(kind))
    }

    /// Facets shown on the left of the explorer, after cluster / namespace / status.
    fn facets(self) -> &'static [&'static str] {
        match self {
            KubeKind::Pods => &["kube_node", "kube_ownerref_kind", "kube_deployment", "kube_daemon_set", "kube_stateful_set", "kube_job", "kube_qos", "service", "env", "short_image"],
            KubeKind::Nodes => &["kube_node_role", "kubelet_version", "os"],
            KubeKind::Deployments | KubeKind::DaemonSets | KubeKind::StatefulSets | KubeKind::ReplicaSets => &["service", "env", "short_image"],
            KubeKind::Jobs => &["kube_cronjob"],
            KubeKind::Services => &["kube_service_type"],
            KubeKind::PersistentVolumeClaims | KubeKind::PersistentVolumes => &["kube_storage_class"],
            KubeKind::Containers => &["container_name", "runtime", "host", "kube_node", "kube_deployment", "pod_name", "short_image", "ecs_cluster", "task_family"],
            KubeKind::ContainerImages => &["short_image", "image_tag"],
            KubeKind::EcsTasks => &["task_health", "task_launch_type", "ecs_cluster", "task_family", "ecs_service", "region"],
            KubeKind::EcsTaskDefinitions => &["task_launch_type", "region"],
            KubeKind::EcsServices => &["task_launch_type", "ecs_cluster", "region"],
            KubeKind::EcsClusters => &["region"],
            KubeKind::Processes => &[
                "command",
                "user",
                "host",
                "kube_namespace",
                "pod_name",
                "container_id",
            ],
            _ => &[],
        }
    }

    fn namespaced(self) -> bool {
        !matches!(
            self,
            KubeKind::Clusters
                | KubeKind::Nodes
                | KubeKind::Namespaces
                | KubeKind::PersistentVolumes
                | KubeKind::ClusterRoles
                | KubeKind::ClusterRoleBindings
                | KubeKind::StorageClasses
                | KubeKind::CustomResourceDefinitions
        ) && !self.is_ecs()
            && self != KubeKind::ContainerImages
            && self != KubeKind::Processes
    }

    fn is_ecs(self) -> bool {
        matches!(self, KubeKind::EcsTasks | KubeKind::EcsTaskDefinitions | KubeKind::EcsServices | KubeKind::EcsClusters)
    }
}

/// Status colour, as in Datadog's status pills.
#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum KubeHealth {
    Ok,
    Warning,
    Error,
    #[default]
    Info,
}

/// CPU in cores or memory in bytes. `usage` is the 15-minute average.
#[derive(Serialize, Deserialize, ToSchema, Clone, Default, Debug)]
pub struct KubeUtilization {
    pub usage: Option<f64>,
    pub requests: Option<f64>,
    pub limits: Option<f64>,
    /// Allocatable capacity (nodes and clusters).
    pub capacity: Option<f64>,
}

impl KubeUtilization {
    fn add(&mut self, o: &KubeUtilization) {
        let sum = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
        };
        self.usage = sum(self.usage, o.usage);
        self.requests = sum(self.requests, o.requests);
        self.limits = sum(self.limits, o.limits);
        self.capacity = sum(self.capacity, o.capacity);
    }
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct KubeObjectRef {
    pub kind: String,
    pub name: String,
    pub uid: String,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct KubeContainer {
    pub name: String,
    pub image: String,
    pub ready: bool,
    pub restarts: u32,
    /// running / waiting / terminated
    pub state: String,
    /// CrashLoopBackOff, OOMKilled, Completed, …
    pub reason: Option<String>,
    pub started_at: Option<i64>,
    pub init: bool,
    pub cpu: KubeUtilization,
    pub memory: KubeUtilization,
}

/// One row of the explorer. Kind-specific columns are null for other kinds.
#[derive(Serialize, Deserialize, ToSchema, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct KubeResource {
    pub uid: String,
    pub kind: Option<KubeKind>,
    pub cluster: String,
    pub namespace: Option<String>,
    pub name: String,
    /// Epoch ms.
    pub created_at: Option<i64>,
    pub last_seen: i64,
    pub status: String,
    pub health: KubeHealth,
    pub labels: BTreeMap<String, String>,
    pub annotations: BTreeMap<String, String>,
    /// Datadog tags (`kube_namespace:shop`, `kube_deployment:checkout`, …) followed by labels.
    pub tags: Vec<String>,
    pub owner: Option<KubeObjectRef>,
    pub cpu: Option<KubeUtilization>,
    pub memory: Option<KubeUtilization>,
    /// "1/2" containers (pods), replicas (workloads) or nodes (daemonsets).
    pub ready: Option<String>,
    pub restarts: Option<u32>,
    pub node: Option<String>,
    pub ip: Option<String>,
    pub qos: Option<String>,
    pub desired: Option<u32>,
    pub current: Option<u32>,
    pub up_to_date: Option<u32>,
    pub available: Option<u32>,
    pub pods: Option<u32>,
    pub nodes: Option<u32>,
    pub images: Vec<String>,
    pub containers: Vec<KubeContainer>,
    /// Services: type, cluster IP, external address, "80/TCP,443/TCP".
    pub service_type: Option<String>,
    pub cluster_ip: Option<String>,
    pub external: Option<String>,
    pub ports: Option<String>,
    pub selector: Option<String>,
    /// CronJobs.
    pub schedule: Option<String>,
    pub suspend: Option<bool>,
    pub last_schedule: Option<i64>,
    pub active: Option<u32>,
    /// Jobs: "1/1" succeeded / completions, and run time in seconds.
    pub completions: Option<String>,
    pub duration_sec: Option<f64>,
    /// Nodes and clusters.
    pub version: Option<String>,
    pub roles: Option<String>,
    pub os_image: Option<String>,
    pub runtime: Option<String>,
    pub instance_type: Option<String>,
    pub zone: Option<String>,
    /// Storage.
    pub storage_class: Option<String>,
    pub capacity: Option<String>,
    pub access_modes: Option<String>,
    pub volume: Option<String>,
    /// HPAs and ingresses: scale target or backend, "min-max", hosts.
    pub target: Option<String>,
    pub replicas_range: Option<String>,
    pub hosts: Option<String>,
    pub ingress_class: Option<String>,
    /// ECS: `family:revision`, `fargate` / `ec2`, HEALTHY / UNHEALTHY / UNKNOWN, reservations
    /// (vCPU, bytes), and task / service counts.
    pub task_definition: Option<String>,
    pub launch_type: Option<String>,
    pub task_health: Option<String>,
    pub cpu_reservation: Option<f64>,
    pub memory_reservation: Option<f64>,
    pub tasks: Option<u32>,
    pub services: Option<u32>,
    /// Container images: tag and containers running it.
    pub image_tag: Option<String>,
    pub running_containers: Option<u32>,
    /// Processes: owner and the host's CPU count (CPU is then shown normalized to the host).
    pub user: Option<String>,
    pub host_cpus: Option<u32>,
    /// Containers (Datadog Agent live containers): network bytes per second sent and received,
    /// and the container runtime's id.
    pub net_sent: Option<f64>,
    pub net_received: Option<f64>,
    pub container_id: Option<String>,
    /// Where the object comes from (Argo CD tracking), for the kinds people deploy ([`super::provenance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<super::provenance::Provenance>,
}

impl KubeResource {
    /// Every value of a tag key (labels and containers make some keys multi-valued).
    fn values<'a>(&'a self, key: &str) -> Vec<&'a str> {
        match key {
            "name" => vec![self.name.as_str()],
            "status" => vec![self.status.as_str()],
            "kube_cluster_name" | "cluster" => vec![self.cluster.as_str()],
            // `source:none` lists objects without a known source; `source:argocd` those Argo CD deploys.
            "source" => vec![self.provenance.as_ref().map(|p| p.via.as_str()).unwrap_or("none")],
            _ => {
                let prefix = format!("{key}:");
                self.tags.iter().filter_map(|t| t.strip_prefix(&prefix)).collect()
            }
        }
    }

    fn matches(&self, terms: &[Term]) -> bool {
        terms.iter().all(|t| match t {
            Term::Text { text, negate } => self.name.to_lowercase().contains(&text.to_lowercase()) != *negate,
            Term::Tag { key, values, negate } => self.values(key).iter().any(|v| values.iter().any(|p| glob(p, v))) != *negate,
            Term::Any { alternatives, negate } => alternatives.iter().any(|a| self.matches(a)) != *negate,
        })
    }
}

// ================================================================ loading

/// An object's metadata, from the inventory's typed columns.
#[derive(Clone, Debug, Default)]
struct ObjectMeta {
    uid: String,
    name: String,
    namespace: Option<String>,
    /// Epoch ms.
    created: Option<i64>,
    /// Has a deletion timestamp.
    deleting: bool,
    labels: BTreeMap<String, String>,
    /// Without `kubectl.kubernetes.io/last-applied-configuration`.
    annotations: BTreeMap<String, String>,
    /// The controller, else the first owner.
    owner: Option<KubeObjectRef>,
}

/// One current object: its metadata and `doc`, the parts of its spec and status rows are built from
/// (`k8s_inventory.Doc`; the full object is only read for the detail panel).
struct KubeObject {
    kind: KubeKind,
    cluster: String,
    seen: i64,
    meta: ObjectMeta,
    doc: Value,
}

/// Current objects plus usage.
struct Inventory {
    objects: Vec<KubeObject>,
    /// pod uid → (cpu cores, memory bytes)
    pod_usage: HashMap<String, (f64, f64)>,
    /// (pod uid, container) → (cpu cores, memory bytes)
    container_usage: HashMap<(String, String), (f64, f64)>,
    /// (cluster, node) → (cpu cores, memory bytes)
    node_usage: HashMap<(String, String), (f64, f64)>,
    /// ECS tasks (container empty) and their containers, from the awsecscontainermetrics receiver.
    ecs: Vec<EcsRow>,
    /// Latest state of every process (last 5 minutes).
    processes: Vec<ProcRow>,
    /// Latest state of every Datadog Agent live container (last 5 minutes).
    agent_containers: Vec<AgentContainerRow>,
    /// host → CPU count (Datadog Agent host metadata).
    host_cpus: HashMap<String, u32>,
    /// Argo CD Applications (custom resources), for the objects' provenance.
    argo_apps: Vec<super::provenance::ArgoApp>,
}

#[derive(clickhouse::Row, Deserialize)]
struct ProcRow {
    host: String,
    pid: String,
    exe: String,
    cmdline: String,
    user: String,
    created: String,
    container: String,
    container_name: String,
    pod: String,
    namespace: String,
    cluster: String,
    cpu: f64,
    rss: f64,
    seen: i64,
}

#[derive(clickhouse::Row, Deserialize, Clone, Default)]
struct AgentContainerRow {
    host: String,
    id: String,
    name: String,
    image: String,
    runtime: String,
    state: String,
    started: String,
    cluster: String,
    namespace: String,
    pod: String,
    kube_container: String,
    cpu: f64,
    rss: f64,
    mem: f64,
    net_rx: f64,
    net_tx: f64,
    seen: i64,
}

#[derive(clickhouse::Row, Deserialize)]
struct EcsRow {
    arn: String,
    container: String,
    res_json: String,
    seen: i64,
    cpu_reserved: Option<f64>,
    mem_reserved: Option<f64>,
    cpu: Option<f64>,
    mem: Option<f64>,
}

/// The org's current objects (`ch` is the org's client), only of the API `kinds` when given. Rows
/// with equal sort keys keep this order (by cluster, kind, namespace, name).
async fn load_objects(ch: &clickhouse::Client, kinds: &[&str]) -> Result<Vec<KubeObject>, ApiError> {
    #[derive(clickhouse::Row, Deserialize)]
    struct Obj {
        cluster: String,
        kind: String,
        seen: i64,
        uid: String,
        name: String,
        namespace: String,
        created: Option<i64>,
        deleting: bool,
        label_keys: Vec<String>,
        label_values: Vec<String>,
        annotation_keys: Vec<String>,
        annotation_values: Vec<String>,
        owner_kind: String,
        owner_name: String,
        owner_uid: String,
        doc: String,
    }
    let query = format!(
        "SELECT Cluster AS cluster, Kind AS kind, toUnixTimestamp64Milli(LastSeen) AS seen, Uid AS uid, Name AS name, Namespace AS namespace, \
         toInt64(toUnixTimestamp(Created)) * 1000 AS created, Deleting AS deleting, mapKeys(Labels) AS label_keys, mapValues(Labels) AS label_values, \
         mapKeys(Annotations) AS annotation_keys, mapValues(Annotations) AS annotation_values, OwnerKind AS owner_kind, OwnerName AS owner_name, OwnerUid AS owner_uid, Doc AS doc \
         FROM otel.k8s_inventory FINAL WHERE OrgId = {{oc_org:String}} AND LastSeen > now64(3) - INTERVAL {STALE_MINUTES} MINUTE{filter} \
         ORDER BY Cluster, Kind, Namespace, Name, Uid LIMIT {MAX_OBJECTS}",
        filter = if kinds.is_empty() { "" } else { " AND Kind IN ?" }
    );
    let mut q = ch.query(&query);
    if !kinds.is_empty() {
        q = q.bind(kinds);
    }
    let objects = q.fetch_all::<Obj>().await?;
    Ok(objects
        .into_iter()
        .filter_map(|o| {
            let kind = KubeKind::from_api(&o.kind)?;
            let doc = serde_json::from_str::<Value>(&o.doc).ok()?;
            let owner = (!o.owner_kind.is_empty() && !o.owner_name.is_empty()).then_some(KubeObjectRef { kind: o.owner_kind, name: o.owner_name, uid: o.owner_uid });
            let meta = ObjectMeta {
                uid: o.uid,
                name: o.name,
                namespace: Some(o.namespace).filter(|n| !n.is_empty()),
                created: o.created,
                deleting: o.deleting,
                labels: o.label_keys.into_iter().zip(o.label_values).collect(),
                annotations: o.annotation_keys.into_iter().zip(o.annotation_values).collect(),
                owner,
            };
            Some(KubeObject { kind, cluster: o.cluster, seen: o.seen, meta, doc })
        })
        .collect())
}

/// The org's current objects with ownership, rollups, usage and tags, built at most once per
/// [`INVENTORY_TTL`] however many explorers, widgets and panels ask meanwhile, on any replica.
async fn inventory(st: &AppState, org: &str) -> Result<Arc<Vec<KubeResource>>, ApiError> {
    shared_inventory(&st.kube_inventory, &st.cache, org, || async { Ok(build(&load(st, org).await?)) }).await
}

/// Shared cache namespace of built inventories.
const INVENTORY: &str = "kube_inventory";

/// Two layers: requests read the replica's in-process copy (`local`, used as Rust objects); when
/// it expires, its one load goes through the shared cache, so one replica builds the inventory
/// (holding the lock) and the others decode its stored copy instead of building their own.
async fn shared_inventory<F, Fut>(local: &crate::ttl_cache::TtlCache<Vec<KubeResource>>, shared: &crate::cache::SharedCache, org: &str, build: F) -> Result<Arc<Vec<KubeResource>>, ApiError>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<Vec<KubeResource>, ApiError>>,
{
    local.get_or_load(org, || async { shared.get_or_load(INVENTORY, org, "", INVENTORY_TTL, build).await.map(Arc::unwrap_or_clone) }).await
}

async fn load(st: &AppState, org: &str) -> Result<Inventory, ApiError> {
    #[derive(clickhouse::Row, Deserialize)]
    struct Usage {
        cluster: String,
        node: String,
        pod: String,
        container: String,
        cpu: f64,
        mem: f64,
    }
    let ch = st.ch(org);
    let objects = load_objects(&ch, &[]);
    // Points of the last 15 minutes (5 for processes), from the new storage once it has them.
    let now = now_ms();
    let (recent, procs_from, end) = (now - 15 * 60_000, now - 5 * 60_000, now + OPEN_END_MS);
    let usage_src = points_subquery("gauge", K8S_USAGE);
    let dd_src = points_subquery("gauge", DD_USAGE);
    let ecs_src = points_subquery("gauge", ECS_USAGE);
    let proc_cpu_src = points_subquery("gauge", &["process.cpu.utilization"]);
    let proc_mem_src = points_subquery("sum", &["process.memory.usage"]);
    // Pod, container and node gauges in one pass; the `usage` names are the newer spellings.
    let usage = with_window(st.ch(org), recent, end)
        .query(&format!(
            "SELECT ResourceAttributes['k8s.cluster.name'] AS cluster, ResourceAttributes['k8s.node.name'] AS node, ResourceAttributes['k8s.pod.uid'] AS pod, \
             ResourceAttributes['k8s.container.name'] AS container, \
             ifNotFinite(avgIf(Value, MetricName IN ('k8s.pod.cpu.utilization', 'k8s.pod.cpu.usage', 'container.cpu.utilization', 'container.cpu.usage', 'k8s.node.cpu.utilization', 'k8s.node.cpu.usage')), -1) AS cpu, \
             ifNotFinite(avgIf(Value, MetricName IN ('k8s.pod.memory.working_set', 'container.memory.working_set', 'k8s.node.memory.working_set')), -1) AS mem \
             FROM {usage_src} WHERE OrgId = {{oc_org:String}} AND TimeUnix > now() - INTERVAL 15 MINUTE AND MetricName IN ({names}) \
             GROUP BY cluster, node, pod, container",
            names = name_list(K8S_USAGE),
        ))
        .fetch_all::<Usage>();
    // The Datadog Agent's kubelet check: per-container nanocores and bytes, tagged with the pod's
    // namespace and name (no uid); node-level rows have no pod.
    #[derive(clickhouse::Row, Deserialize)]
    struct DdUsage {
        cluster: String,
        node: String,
        namespace: String,
        pod: String,
        container: String,
        cpu: f64,
        mem: f64,
    }
    let dd_usage = with_window(st.ch(org), recent, end)
        .query(&format!(
            "SELECT ResourceAttributes['k8s.cluster.name'] AS cluster, ResourceAttributes['host.name'] AS node, \
             ResourceAttributes['k8s.namespace.name'] AS namespace, ResourceAttributes['k8s.pod.name'] AS pod, ResourceAttributes['k8s.container.name'] AS container, \
             ifNotFinite(avgIf(Value / 1e9, MetricName = 'kubernetes.cpu.usage.total'), -1) AS cpu, \
             ifNotFinite(avgIf(Value, MetricName = 'kubernetes.memory.working_set'), -1) AS mem \
             FROM {dd_src} WHERE OrgId = {{oc_org:String}} AND TimeUnix > now() - INTERVAL 15 MINUTE \
             AND MetricName IN ({names}) \
             GROUP BY cluster, node, namespace, pod, container",
            names = name_list(DD_USAGE),
        ))
        .fetch_all::<DdUsage>();
    // ECS task and container gauges (vCPU, MiB reservations; vCPU and bytes used).
    let ecs = with_window(st.ch(org), recent, end)
        .query(&format!(
            "SELECT ResourceAttributes['aws.ecs.task.arn'] AS arn, ResourceAttributes['container.name'] AS container, toJSONString(any(ResourceAttributes)) AS res_json, \
             toUnixTimestamp64Milli(max(TimeUnix)) AS seen, \
             maxIfOrNull(Value, MetricName IN ('ecs.task.cpu.reserved', 'container.cpu.reserved')) AS cpu_reserved, \
             maxIfOrNull(Value, MetricName IN ('ecs.task.memory.reserved', 'container.memory.reserved')) AS mem_reserved, \
             avgIfOrNull(Value, MetricName IN ('ecs.task.cpu.usage.vcpu', 'container.cpu.usage.vcpu')) AS cpu, \
             avgIfOrNull(Value, MetricName IN ('ecs.task.memory.usage', 'container.memory.usage')) AS mem \
             FROM {ecs_src} WHERE OrgId = {{oc_org:String}} AND TimeUnix > now() - INTERVAL 15 MINUTE \
             AND MetricName IN ({names}) \
             AND ResourceAttributes['aws.ecs.task.arn'] != '' GROUP BY arn, container LIMIT 50000",
            names = name_list(ECS_USAGE),
        ))
        .fetch_all::<EcsRow>();
    // Processes: the latest CPU (fraction of a core) and RSS of each (host, pid).
    let processes = with_window(st.ch(org), procs_from, end)
        .query(&format!(
            "SELECT ResourceAttributes['host.name'] AS host, ResourceAttributes['process.pid'] AS pid, \
             any(ResourceAttributes['process.executable.name']) AS exe, any(ResourceAttributes['process.command_line']) AS cmdline, \
             any(ResourceAttributes['process.owner']) AS user, any(ResourceAttributes['process.create_time']) AS created, \
             any(ResourceAttributes['container.id']) AS container, any(ResourceAttributes['k8s.container.name']) AS container_name, any(ResourceAttributes['k8s.pod.name']) AS pod, \
             any(ResourceAttributes['k8s.namespace.name']) AS namespace, any(ResourceAttributes['k8s.cluster.name']) AS cluster, \
             ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'process.cpu.utilization'), 0) AS cpu, \
             ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'process.memory.usage'), 0) AS rss, toInt64(toUnixTimestamp64Milli(max(TimeUnix))) AS seen \
             FROM ( \
               SELECT ResourceAttributes, MetricName, Value, TimeUnix FROM {proc_cpu_src} WHERE OrgId = {{oc_org:String}} AND MetricName = 'process.cpu.utilization' AND TimeUnix > now() - INTERVAL 5 MINUTE \
               UNION ALL SELECT ResourceAttributes, MetricName, Value, TimeUnix FROM {proc_mem_src} WHERE OrgId = {{oc_org:String}} AND MetricName = 'process.memory.usage' AND TimeUnix > now() - INTERVAL 5 MINUTE) \
             WHERE pid != '' GROUP BY host, pid LIMIT 50000"
        ))
        .fetch_all::<ProcRow>();
    // Datadog Agent live containers: the latest CPU (cores), memory, RSS and network rates of each.
    let agent_src = points_subquery("gauge", AGENT_CONTAINER_METRICS);
    let agent_containers = with_window(st.ch(org), procs_from, end)
        .query(&format!(
            "SELECT ResourceAttributes['host.name'] AS host, ResourceAttributes['container.id'] AS id, any(ResourceAttributes['container.name']) AS name, \
             any(ResourceAttributes['container.image.name']) AS image, any(ResourceAttributes['container.runtime']) AS runtime, \
             argMax(ResourceAttributes['container.state'], TimeUnix) AS state, any(ResourceAttributes['container.started']) AS started, \
             any(ResourceAttributes['k8s.cluster.name']) AS cluster, any(ResourceAttributes['k8s.namespace.name']) AS namespace, any(ResourceAttributes['k8s.pod.name']) AS pod, \
             any(ResourceAttributes['k8s.container.name']) AS kube_container, \
             ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'container.cpu.usage'), 0) AS cpu, ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'container.memory.rss'), 0) AS rss, \
             ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'container.memory.usage'), 0) AS mem, ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'container.net.rcvd'), 0) AS net_rx, \
             ifNotFinite(argMaxIf(Value, TimeUnix, MetricName = 'container.net.sent'), 0) AS net_tx, toInt64(toUnixTimestamp64Milli(max(TimeUnix))) AS seen \
             FROM {agent_src} WHERE OrgId = {{oc_org:String}} AND MetricName IN ({names}) AND TimeUnix > now() - INTERVAL 5 MINUTE \
             AND ResourceAttributes['observecraft.collector'] = 'datadog-agent' AND ResourceAttributes['container.id'] != '' GROUP BY host, id LIMIT 50000",
            names = name_list(AGENT_CONTAINER_METRICS),
        ))
        .fetch_all::<AgentContainerRow>();
    let host_cpus = sqlx::query_as::<_, (String, i32)>(
        "SELECT host, cpu_cores FROM datadog_hosts WHERE org_id = $1 AND cpu_cores IS NOT NULL",
    )
    .bind(org)
    .fetch_all(&st.postgres);
    let (objects, usage, dd_usage, ecs, processes, agent_containers, host_cpus, argo_apps) = tokio::try_join!(
        objects,
        async { usage.await.map_err(ApiError::from) },
        async { dd_usage.await.map_err(ApiError::from) },
        async { ecs.await.map_err(ApiError::from) },
        async { processes.await.map_err(ApiError::from) },
        async { agent_containers.await.map_err(ApiError::from) },
        async { host_cpus.await.map_err(ApiError::from) },
        super::provenance::argo_apps(st, org)
    )?;
    let host_cpus = host_cpus
        .into_iter()
        .filter(|(_, c)| *c > 0)
        .map(|(h, c)| (h, c as u32))
        .collect();
    let mut inv = Inventory {
        objects,
        pod_usage: HashMap::new(),
        container_usage: HashMap::new(),
        node_usage: HashMap::new(),
        ecs,
        processes,
        agent_containers,
        host_cpus,
        argo_apps,
    };
    for u in usage {
        let v = (u.cpu, u.mem);
        if !u.container.is_empty() {
            inv.container_usage.insert((u.pod, u.container), v);
        } else if !u.pod.is_empty() {
            inv.pod_usage.insert(u.pod, v);
        } else if !u.node.is_empty() {
            inv.node_usage.insert((u.cluster, u.node), v);
        }
    }
    if !dd_usage.is_empty() {
        let pods = PodIndex::new(
            inv.objects.iter().filter(|o| o.kind == KubeKind::Pods).filter_map(|o| Some((o.cluster.as_str(), o.meta.namespace.as_deref()?, o.meta.name.as_str(), o.meta.uid.as_str()))),
        );
        // Node name → cluster, to find the node a Datadog host is.
        let node_clusters: HashMap<&str, &str> = inv.objects.iter().filter(|o| o.kind == KubeKind::Nodes).map(|o| (o.meta.name.as_str(), o.cluster.as_str())).collect();
        let mut container_usage = Vec::new();
        let mut node_usage = Vec::new();
        let mut container_on_node = Vec::new();
        for u in dd_usage {
            if u.pod.is_empty() {
                if let Some((cluster, node)) = node_of_host(&u.node, &u.cluster, &node_clusters) {
                    node_usage.push(((cluster.to_string(), node.to_string()), (u.cpu, u.mem)));
                }
            } else {
                // The kubelet check reports containers only: a node's usage is the sum of its containers'.
                if let Some((cluster, node)) = node_of_host(&u.node, &u.cluster, &node_clusters) {
                    container_on_node.push(((cluster.to_string(), node.to_string()), (u.cpu, u.mem)));
                }
                if let Some(uid) = pods.uid(&u.cluster, &u.namespace, &u.pod) {
                    if !u.container.is_empty() {
                        container_usage.push(((uid.to_string(), u.container), (u.cpu, u.mem)));
                    }
                }
            }
        }
        node_usage.extend(node_totals(container_on_node));
        for (k, v) in container_usage {
            inv.container_usage.entry(k).or_insert(v);
        }
        for (k, v) in node_usage {
            inv.node_usage.entry(k).or_insert(v);
        }
    }
    Ok(inv)
}

/// Pod uids by (cluster, namespace, name), and by (namespace, name) for metrics without a cluster
/// (an Agent with no cluster name, or before its host tags arrive) when only one cluster has the pod.
struct PodIndex<'a> {
    full: HashMap<(&'a str, &'a str, &'a str), &'a str>,
    /// None: the same namespace/name in several clusters.
    by_name: HashMap<(&'a str, &'a str), Option<&'a str>>,
}

impl<'a> PodIndex<'a> {
    fn new(pods: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str)>) -> Self {
        let mut index = PodIndex { full: HashMap::new(), by_name: HashMap::new() };
        for (cluster, ns, name, uid) in pods {
            index.full.insert((cluster, ns, name), uid);
            index.by_name.entry((ns, name)).and_modify(|u| *u = None).or_insert(Some(uid));
        }
        index
    }

    fn uid(&self, cluster: &str, ns: &str, name: &str) -> Option<&'a str> {
        if cluster.is_empty() {
            self.by_name.get(&(ns, name)).copied().flatten()
        } else {
            self.full.get(&(cluster, ns, name)).copied()
        }
    }
}

/// The Kubernetes node (and its cluster) a Datadog host is: the Agent names it `<node>-<cluster>`.
fn node_of_host<'a>(host: &str, cluster: &str, nodes: &HashMap<&'a str, &'a str>) -> Option<(&'a str, &'a str)> {
    if let Some((node, c)) = nodes.get_key_value(host) {
        return Some((c, node));
    }
    nodes.iter().find(|(node, c)| (cluster.is_empty() || cluster == **c) && host.strip_suffix(**c).and_then(|h| h.strip_suffix('-')) == Some(**node)).map(|(node, c)| (*c, *node))
}

/// Per-node CPU and memory as the sum of its containers' (-1: not measured).
fn node_totals<K: std::hash::Hash + Eq>(rows: impl IntoIterator<Item = (K, (f64, f64))>) -> HashMap<K, (f64, f64)> {
    let add = |total: f64, v: f64| if v < 0.0 { total } else if total < 0.0 { v } else { total + v };
    let mut out: HashMap<K, (f64, f64)> = HashMap::new();
    for (k, (cpu, mem)) in rows {
        let t = out.entry(k).or_insert((-1.0, -1.0));
        *t = (add(t.0, cpu), add(t.1, mem));
    }
    out
}

fn measured(v: f64) -> Option<f64> {
    (v >= 0.0 && v.is_finite()).then_some(v)
}

// ================================================================ parsing objects

fn s<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |v, k| v.get(k)).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn n(v: &Value, path: &[&str]) -> Option<u32> {
    path.iter().try_fold(v, |v, k| v.get(k)).and_then(Value::as_u64).map(|x| x as u32)
}

fn arr<'a>(v: &'a Value, path: &[&str]) -> &'a [Value] {
    path.iter().try_fold(v, |v, k| v.get(k)).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn map(v: &Value, path: &[&str]) -> BTreeMap<String, String> {
    path.iter()
        .try_fold(v, |v, k| v.get(k))
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect())
        .unwrap_or_default()
}

/// Kubernetes timestamps (`2026-10-25T18:46:38Z`, optionally with fractions) → epoch ms.
fn ts(v: &Value, path: &[&str]) -> Option<i64> {
    parse_time(s(v, path)?)
}

fn parse_time(t: &str) -> Option<i64> {
    let b = t.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[10] != b'T' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| t.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    // Days from civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 86_400) + hh * 3600 + mm * 60 + ss) * 1000)
}

/// `250m` / `0.5` / `2` cores, `64Mi` / `1G` / `129e6` bytes.
pub fn parse_quantity(q: &str) -> Option<f64> {
    let q = q.trim();
    let split = q.find(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E').unwrap_or(q.len());
    let (num, suffix) = q.split_at(split);
    let v: f64 = num.parse().ok()?;
    let mult = match suffix {
        "" => 1.0,
        "m" => 1e-3,
        "u" => 1e-6,
        "n" => 1e-9,
        "k" => 1e3,
        "M" => 1e6,
        "G" => 1e9,
        "T" => 1e12,
        "P" => 1e15,
        "Ki" => 1024.0,
        "Mi" => 1024.0_f64.powi(2),
        "Gi" => 1024.0_f64.powi(3),
        "Ti" => 1024.0_f64.powi(4),
        "Pi" => 1024.0_f64.powi(5),
        _ => return None,
    };
    Some(v * mult)
}

fn quantity(v: &Value, path: &[&str]) -> Option<f64> {
    parse_quantity(s(v, path)?)
}

/// `docker.io/library/busybox:1.36` → (`docker.io/library/busybox`, `busybox`, `1.36`).
pub(crate) fn image_parts(image: &str) -> (String, String, String) {
    let no_digest = image.split('@').next().unwrap_or(image);
    let (name, tag) = match no_digest.rsplit_once(':') {
        Some((n, t)) if !t.contains('/') => (n, t),
        _ => (no_digest, "latest"),
    };
    let short = name.rsplit('/').next().unwrap_or(name);
    (name.to_string(), short.to_string(), tag.to_string())
}

/// Pod status as `kubectl get pods` prints it, with its colour (`deleting`: it has a deletion timestamp).
fn pod_status(body: &Value, deleting: bool) -> (String, KubeHealth) {
    if deleting {
        return ("Terminating".into(), KubeHealth::Warning);
    }
    let phase = s(body, &["status", "phase"]).unwrap_or("Unknown");
    let statuses = arr(body, &["status", "containerStatuses"]);
    for c in arr(body, &["status", "initContainerStatuses"]).iter().chain(statuses) {
        if let Some(r) = s(c, &["state", "waiting", "reason"]) {
            let bad = matches!(r, "CrashLoopBackOff" | "ImagePullBackOff" | "ErrImagePull" | "InvalidImageName" | "CreateContainerConfigError" | "CreateContainerError" | "RunContainerError");
            return (r.to_string(), if bad { KubeHealth::Error } else { KubeHealth::Warning });
        }
    }
    if phase != "Succeeded" {
        for c in statuses {
            if let Some(r) = s(c, &["state", "terminated", "reason"]) {
                return (r.to_string(), if r == "Completed" { KubeHealth::Info } else { KubeHealth::Error });
            }
        }
    }
    let all_ready = !statuses.is_empty() && statuses.iter().all(|c| c.get("ready").and_then(Value::as_bool) == Some(true));
    let health = match phase {
        "Running" if all_ready => KubeHealth::Ok,
        "Running" | "Pending" => KubeHealth::Warning,
        "Succeeded" => KubeHealth::Info,
        "Failed" | "Unknown" => KubeHealth::Error,
        _ => KubeHealth::Info,
    };
    (if phase == "Succeeded" { "Completed".into() } else { phase.to_string() }, health)
}

fn ready_health(ready: u32, desired: u32) -> (String, KubeHealth) {
    if desired == 0 {
        ("Scaled Down".into(), KubeHealth::Info)
    } else if ready >= desired {
        ("Available".into(), KubeHealth::Ok)
    } else if ready == 0 {
        ("Unavailable".into(), KubeHealth::Error)
    } else {
        ("Progressing".into(), KubeHealth::Warning)
    }
}

fn condition<'a>(body: &'a Value, kind: &str) -> Option<&'a Value> {
    arr(body, &["status", "conditions"]).iter().find(|c| s(c, &["type"]) == Some(kind))
}

fn container_infos(body: &Value, pod_uid: &str, inv: &Inventory) -> Vec<KubeContainer> {
    let mut out = Vec::new();
    for (spec_key, status_key, init) in [("initContainers", "initContainerStatuses", true), ("containers", "containerStatuses", false)] {
        let statuses = arr(body, &["status", status_key]);
        for c in arr(body, &["spec", spec_key]) {
            let name = s(c, &["name"]).unwrap_or_default().to_string();
            let st = statuses.iter().find(|x| s(x, &["name"]) == Some(name.as_str()));
            let state = st.and_then(|x| x.get("state")).and_then(Value::as_object).and_then(|m| m.keys().next().cloned()).unwrap_or_else(|| "waiting".into());
            let reason = st.and_then(|x| s(x, &["state", &state, "reason"])).map(str::to_string);
            let usage = inv.container_usage.get(&(pod_uid.to_string(), name.clone()));
            out.push(KubeContainer {
                image: s(c, &["image"]).unwrap_or_default().to_string(),
                ready: st.and_then(|x| x.get("ready")).and_then(Value::as_bool).unwrap_or(false),
                restarts: st.and_then(|x| n(x, &["restartCount"])).unwrap_or(0),
                started_at: st.and_then(|x| ts(x, &["state", "running", "startedAt"])),
                reason,
                state,
                init,
                cpu: KubeUtilization {
                    usage: usage.and_then(|u| measured(u.0)),
                    requests: quantity(c, &["resources", "requests", "cpu"]),
                    limits: quantity(c, &["resources", "limits", "cpu"]),
                    capacity: None,
                },
                memory: KubeUtilization {
                    usage: usage.and_then(|u| measured(u.1)),
                    requests: quantity(c, &["resources", "requests", "memory"]),
                    limits: quantity(c, &["resources", "limits", "memory"]),
                    capacity: None,
                },
                name,
            });
        }
    }
    out
}

/// Sum of a pod's regular containers; a limit only counts when every container sets one.
fn pod_utilization(containers: &[KubeContainer], pick: impl Fn(&KubeContainer) -> &KubeUtilization, usage: Option<f64>) -> KubeUtilization {
    let regular: Vec<&KubeUtilization> = containers.iter().filter(|c| !c.init).map(pick).collect();
    let sum = |f: &dyn Fn(&KubeUtilization) -> Option<f64>| {
        let vals: Vec<f64> = regular.iter().filter_map(|u| f(u)).collect();
        (!vals.is_empty()).then(|| vals.iter().sum())
    };
    let limits = if regular.iter().all(|u| u.limits.is_some()) { sum(&|u| u.limits) } else { None };
    KubeUtilization { usage: usage.or_else(|| sum(&|u| u.usage)), requests: sum(&|u| u.requests), limits, capacity: None }
}

/// Turns one object into a row (without the cross-object rollups, done in [`build`]).
/// A pod's `pod_phase` and `kube_condition_ready` tags (as the Datadog Agent tags pods), for queries.
fn pod_tags(status: &Value) -> Vec<String> {
    let phase = s(status, &["phase"]).map(|p| format!("pod_phase:{}", p.to_lowercase()));
    let ready = arr(status, &["conditions"])
        .iter()
        .find(|c| s(c, &["type"]) == Some("Ready"))
        .and_then(|c| s(c, &["status"]))
        .map(|v| format!("kube_condition_ready:{}", v.to_lowercase()));
    phase.into_iter().chain(ready).collect()
}

fn to_row(o: &KubeObject, inv: &Inventory) -> KubeResource {
    let (kind, cluster, seen, body) = (o.kind, o.cluster.as_str(), o.seen, &o.doc);
    let m = &o.meta;
    let mut r = KubeResource {
        kind: Some(kind),
        cluster: cluster.to_string(),
        created_at: m.created,
        last_seen: seen,
        labels: m.labels.clone(),
        annotations: m.annotations.clone(),
        owner: m.owner.clone(),
        namespace: m.namespace.clone(),
        name: m.name.clone(),
        uid: m.uid.clone(),
        ..Default::default()
    };
    let spec = body.get("spec").cloned().unwrap_or(Value::Null);
    let status = body.get("status").cloned().unwrap_or(Value::Null);
    let pod_template_images = |path: &[&str]| -> Vec<String> { arr(&spec, path).iter().filter_map(|c| s(c, &["image"]).map(str::to_string)).collect() };
    match kind {
        KubeKind::Pods => {
            (r.status, r.health) = pod_status(body, m.deleting);
            r.containers = container_infos(body, &r.uid, inv);
            let regular: Vec<&KubeContainer> = r.containers.iter().filter(|c| !c.init).collect();
            r.ready = Some(format!("{}/{}", regular.iter().filter(|c| c.ready).count(), regular.len()));
            r.restarts = Some(r.containers.iter().map(|c| c.restarts).sum());
            r.node = s(&spec, &["nodeName"]).map(str::to_string);
            r.ip = s(&status, &["podIP"]).map(str::to_string);
            r.qos = s(&status, &["qosClass"]).map(str::to_string);
            r.tags = pod_tags(&status);
            r.images = regular.iter().map(|c| c.image.clone()).collect();
            let usage = inv.pod_usage.get(&r.uid);
            r.cpu = Some(pod_utilization(&r.containers, |c| &c.cpu, usage.and_then(|u| measured(u.0))));
            r.memory = Some(pod_utilization(&r.containers, |c| &c.memory, usage.and_then(|u| measured(u.1))));
        }
        KubeKind::Deployments | KubeKind::StatefulSets | KubeKind::ReplicaSets => {
            let desired = n(&spec, &["replicas"]).unwrap_or(1);
            let ready = n(&status, &["readyReplicas"]).unwrap_or(0);
            r.desired = Some(desired);
            r.current = Some(n(&status, &["replicas"]).unwrap_or(0));
            r.up_to_date = n(&status, &["updatedReplicas"]).or(Some(0)).filter(|_| kind != KubeKind::ReplicaSets);
            r.available = n(&status, &["availableReplicas"]).or(Some(0)).filter(|_| kind != KubeKind::StatefulSets);
            r.ready = Some(format!("{ready}/{desired}"));
            (r.status, r.health) = ready_health(ready, desired);
            r.images = pod_template_images(&["template", "spec", "containers"]);
            r.selector = selector(&spec);
        }
        KubeKind::DaemonSets => {
            let desired = n(&status, &["desiredNumberScheduled"]).unwrap_or(0);
            let ready = n(&status, &["numberReady"]).unwrap_or(0);
            r.desired = Some(desired);
            r.current = Some(n(&status, &["currentNumberScheduled"]).unwrap_or(0));
            r.up_to_date = Some(n(&status, &["updatedNumberScheduled"]).unwrap_or(0));
            r.available = Some(n(&status, &["numberAvailable"]).unwrap_or(0));
            r.ready = Some(format!("{ready}/{desired}"));
            (r.status, r.health) = ready_health(ready, desired);
            r.images = pod_template_images(&["template", "spec", "containers"]);
            r.selector = selector(&spec);
        }
        KubeKind::Jobs => {
            let succeeded = n(&status, &["succeeded"]).unwrap_or(0);
            r.completions = Some(format!("{succeeded}/{}", n(&spec, &["completions"]).unwrap_or(1)));
            r.active = Some(n(&status, &["active"]).unwrap_or(0));
            let start = ts(&status, &["startTime"]);
            let end = ts(&status, &["completionTime"]).unwrap_or(seen);
            r.duration_sec = start.map(|s| (end - s).max(0) as f64 / 1000.0);
            let done = |t: &str| condition(body, t).and_then(|c| s(c, &["status"])) == Some("True");
            (r.status, r.health) = if done("Complete") {
                ("Complete".into(), KubeHealth::Ok)
            } else if done("Failed") {
                ("Failed".into(), KubeHealth::Error)
            } else if spec.get("suspend").and_then(Value::as_bool) == Some(true) {
                ("Suspended".into(), KubeHealth::Info)
            } else {
                ("Running".into(), KubeHealth::Warning)
            };
            r.images = pod_template_images(&["template", "spec", "containers"]);
        }
        KubeKind::CronJobs => {
            r.schedule = s(&spec, &["schedule"]).map(str::to_string);
            r.suspend = Some(spec.get("suspend").and_then(Value::as_bool).unwrap_or(false));
            r.active = Some(arr(&status, &["active"]).len() as u32);
            r.last_schedule = ts(&status, &["lastScheduleTime"]);
            (r.status, r.health) = if r.suspend == Some(true) { ("Suspended".into(), KubeHealth::Info) } else { ("Scheduled".into(), KubeHealth::Ok) };
            r.images = pod_template_images(&["jobTemplate", "spec", "template", "spec", "containers"]);
        }
        KubeKind::Services => {
            r.service_type = s(&spec, &["type"]).map(str::to_string);
            r.cluster_ip = s(&spec, &["clusterIP"]).map(str::to_string);
            let ingress: Vec<String> = arr(&status, &["loadBalancer", "ingress"]).iter().filter_map(|i| s(i, &["hostname"]).or(s(i, &["ip"])).map(str::to_string)).collect();
            let external: Vec<String> = arr(&spec, &["externalIPs"]).iter().filter_map(|v| v.as_str().map(str::to_string)).chain(ingress).collect();
            r.external = (!external.is_empty()).then(|| external.join(","));
            let ports: Vec<String> = arr(&spec, &["ports"])
                .iter()
                .map(|p| {
                    let port = n(p, &["port"]).unwrap_or(0);
                    let proto = s(p, &["protocol"]).unwrap_or("TCP");
                    match n(p, &["nodePort"]) {
                        Some(np) => format!("{port}:{np}/{proto}"),
                        None => format!("{port}/{proto}"),
                    }
                })
                .collect();
            r.ports = Some(ports.join(","));
            r.selector = spec.get("selector").and_then(Value::as_object).map(|m| m.iter().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default())).collect::<Vec<_>>().join(","));
            r.status = "Active".into();
            r.health = KubeHealth::Ok;
        }
        KubeKind::Ingresses => {
            r.ingress_class = s(&spec, &["ingressClassName"]).map(str::to_string);
            let hosts: Vec<String> = arr(&spec, &["rules"]).iter().filter_map(|x| s(x, &["host"]).map(str::to_string)).collect();
            r.hosts = Some(if hosts.is_empty() { "*".into() } else { hosts.join(",") });
            let addr: Vec<String> = arr(&status, &["loadBalancer", "ingress"]).iter().filter_map(|i| s(i, &["hostname"]).or(s(i, &["ip"])).map(str::to_string)).collect();
            r.external = (!addr.is_empty()).then(|| addr.join(","));
            (r.status, r.health) = if addr.is_empty() { ("Pending".into(), KubeHealth::Warning) } else { ("Active".into(), KubeHealth::Ok) };
        }
        KubeKind::Nodes => {
            let ready = condition(body, "Ready").and_then(|c| s(c, &["status"])) == Some("True");
            let unschedulable = spec.get("unschedulable").and_then(Value::as_bool) == Some(true);
            (r.status, r.health) = match (ready, unschedulable) {
                (true, false) => ("Ready".into(), KubeHealth::Ok),
                (true, true) => ("Ready,SchedulingDisabled".into(), KubeHealth::Warning),
                (false, _) => ("NotReady".into(), KubeHealth::Error),
            };
            let roles: Vec<&str> = r.labels.keys().filter_map(|k| k.strip_prefix("node-role.kubernetes.io/")).collect();
            r.roles = Some(if roles.is_empty() { "<none>".into() } else { roles.join(",") });
            r.version = s(&status, &["nodeInfo", "kubeletVersion"]).map(str::to_string);
            r.os_image = s(&status, &["nodeInfo", "osImage"]).map(str::to_string);
            r.runtime = s(&status, &["nodeInfo", "containerRuntimeVersion"]).map(str::to_string);
            r.instance_type = r.labels.get("node.kubernetes.io/instance-type").cloned();
            r.zone = r.labels.get("topology.kubernetes.io/zone").cloned();
            r.ip = arr(&status, &["addresses"]).iter().find(|a| s(a, &["type"]) == Some("InternalIP")).and_then(|a| s(a, &["address"])).map(str::to_string);
            let usage = inv.node_usage.get(&(cluster.to_string(), r.name.clone()));
            r.cpu = Some(KubeUtilization { usage: usage.and_then(|u| measured(u.0)), capacity: quantity(&status, &["allocatable", "cpu"]), ..Default::default() });
            r.memory = Some(KubeUtilization { usage: usage.and_then(|u| measured(u.1)), capacity: quantity(&status, &["allocatable", "memory"]), ..Default::default() });
            r.capacity = s(&status, &["allocatable", "pods"]).map(|p| format!("{p} pods"));
        }
        KubeKind::Namespaces => {
            let phase = s(&status, &["phase"]).unwrap_or("Active");
            r.health = if phase == "Active" { KubeHealth::Ok } else { KubeHealth::Warning };
            r.status = phase.to_string();
        }
        KubeKind::PersistentVolumeClaims | KubeKind::PersistentVolumes => {
            let phase = s(&status, &["phase"]).unwrap_or("Pending");
            r.health = match phase {
                "Bound" => KubeHealth::Ok,
                "Available" | "Released" => KubeHealth::Info,
                "Pending" => KubeHealth::Warning,
                _ => KubeHealth::Error,
            };
            r.status = phase.to_string();
            r.storage_class = s(&spec, &["storageClassName"]).map(str::to_string);
            r.capacity = s(&status, &["capacity", "storage"]).or(s(&spec, &["capacity", "storage"])).or(s(&spec, &["resources", "requests", "storage"])).map(str::to_string);
            r.access_modes = Some(arr(&spec, &["accessModes"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(","));
            r.volume = if kind == KubeKind::PersistentVolumes {
                s(&spec, &["claimRef", "name"]).map(|c| format!("{}/{c}", s(&spec, &["claimRef", "namespace"]).unwrap_or_default()))
            } else {
                s(&spec, &["volumeName"]).map(str::to_string)
            };
        }
        KubeKind::HorizontalPodAutoscalers => {
            r.target = s(&spec, &["scaleTargetRef", "name"]).map(|t| format!("{}/{t}", s(&spec, &["scaleTargetRef", "kind"]).unwrap_or_default()));
            let max = n(&spec, &["maxReplicas"]).unwrap_or(0);
            r.replicas_range = Some(format!("{}-{max}", n(&spec, &["minReplicas"]).unwrap_or(1)));
            r.current = Some(n(&status, &["currentReplicas"]).unwrap_or(0));
            r.desired = Some(n(&status, &["desiredReplicas"]).unwrap_or(0));
            let able = condition(body, "AbleToScale").and_then(|c| s(c, &["status"])) != Some("False");
            (r.status, r.health) = if !able {
                ("Unable to Scale".into(), KubeHealth::Error)
            } else if r.current >= Some(max) && max > 0 {
                ("At Max Replicas".into(), KubeHealth::Warning)
            } else {
                ("Active".into(), KubeHealth::Ok)
            };
        }
        KubeKind::RoleBindings | KubeKind::ClusterRoleBindings => {
            r.target = s(body, &["roleRef", "name"]).map(|n| format!("{}/{n}", s(body, &["roleRef", "kind"]).unwrap_or_default()));
            let subjects: Vec<String> = arr(body, &["subjects"]).iter().filter_map(|x| s(x, &["name"]).map(|n| format!("{}/{n}", s(x, &["kind"]).unwrap_or_default()))).collect();
            r.hosts = Some(subjects.join(","));
            (r.status, r.health) = ("Active".into(), KubeHealth::Ok);
        }
        KubeKind::Roles | KubeKind::ClusterRoles => {
            r.desired = Some(arr(body, &["rules"]).len() as u32);
            (r.status, r.health) = ("Active".into(), KubeHealth::Ok);
        }
        KubeKind::StorageClasses => {
            r.target = s(body, &["provisioner"]).map(str::to_string);
            r.volume = s(body, &["reclaimPolicy"]).map(str::to_string);
            (r.status, r.health) = ("Active".into(), KubeHealth::Ok);
        }
        KubeKind::CustomResourceDefinitions => {
            r.target = s(&spec, &["group"]).map(str::to_string);
            r.volume = s(&spec, &["scope"]).map(str::to_string);
            r.version = arr(&spec, &["versions"]).iter().find(|v| v.get("storage").and_then(Value::as_bool) == Some(true)).and_then(|v| s(v, &["name"])).map(str::to_string);
            (r.status, r.health) = ("Established".into(), KubeHealth::Ok);
        }
        KubeKind::PodDisruptionBudgets => {
            r.desired = n(&status, &["desiredHealthy"]);
            r.current = n(&status, &["currentHealthy"]);
            r.available = n(&status, &["disruptionsAllowed"]);
            (r.status, r.health) = if r.current >= r.desired { ("Healthy".into(), KubeHealth::Ok) } else { ("Unhealthy".into(), KubeHealth::Warning) };
        }
        KubeKind::NetworkPolicies | KubeKind::LimitRanges | KubeKind::ResourceQuotas | KubeKind::ServiceAccounts => {
            (r.status, r.health) = ("Active".into(), KubeHealth::Ok);
        }
        // Derived in `build`, not from objects.
        _ => {}
    }
    r
}

fn selector(spec: &Value) -> Option<String> {
    let labels = map(spec, &["selector", "matchLabels"]);
    (!labels.is_empty()).then(|| labels.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(","))
}

/// The tag key Datadog uses for a workload kind's name.
fn workload_tag(api_kind: &str) -> Option<&'static str> {
    Some(match api_kind {
        "Deployment" => "kube_deployment",
        "ReplicaSet" => "kube_replica_set",
        "DaemonSet" => "kube_daemon_set",
        "StatefulSet" => "kube_stateful_set",
        "Job" => "kube_job",
        "CronJob" => "kube_cronjob",
        _ => return None,
    })
}

/// Every row of the org, with ownership, rollups and tags resolved.
fn build(inv: &Inventory) -> Vec<KubeResource> {
    let mut rows: Vec<KubeResource> = inv.objects.iter().map(|o| to_row(o, inv)).collect();
    let by_uid: HashMap<String, usize> = rows.iter().enumerate().map(|(i, r)| (r.uid.clone(), i)).collect();

    // Owner chain of each object (pod → replicaset → deployment, job → cronjob).
    let ancestors = |i: usize| -> Vec<usize> {
        let mut out = Vec::new();
        let mut cur = i;
        while let Some(o) = rows[cur].owner.as_ref().and_then(|o| by_uid.get(&o.uid)) {
            if out.contains(o) || out.len() > 4 {
                break;
            }
            out.push(*o);
            cur = *o;
        }
        out
    };
    let chains: Vec<Vec<usize>> = (0..rows.len()).map(ancestors).collect();

    // Workload, namespace, node and cluster rollups of pod usage.
    let mut cpu: HashMap<usize, KubeUtilization> = HashMap::new();
    let mut mem: HashMap<usize, KubeUtilization> = HashMap::new();
    let mut pods: HashMap<usize, u32> = HashMap::new();
    let ns_idx: HashMap<(String, String), usize> = rows.iter().enumerate().filter(|(_, r)| r.kind == Some(KubeKind::Namespaces)).map(|(i, r)| ((r.cluster.clone(), r.name.clone()), i)).collect();
    let node_idx: HashMap<(String, String), usize> = rows.iter().enumerate().filter(|(_, r)| r.kind == Some(KubeKind::Nodes)).map(|(i, r)| ((r.cluster.clone(), r.name.clone()), i)).collect();
    for (i, r) in rows.iter().enumerate().filter(|(_, r)| r.kind == Some(KubeKind::Pods)) {
        let running = !matches!(r.status.as_str(), "Completed" | "Failed");
        let mut targets = chains[i].clone();
        if let Some(ns) = r.namespace.as_ref().and_then(|ns| ns_idx.get(&(r.cluster.clone(), ns.clone()))) {
            targets.push(*ns);
        }
        let on_node = r.node.as_ref().and_then(|n| node_idx.get(&(r.cluster.clone(), n.clone()))).copied();
        // Static pods are owned by their node: count them there once.
        targets.retain(|t| Some(*t) != on_node);
        for t in targets.iter().chain(on_node.iter()) {
            *pods.entry(*t).or_default() += 1;
            if !running {
                continue;
            }
            let (c, m) = (r.cpu.clone().unwrap_or_default(), r.memory.clone().unwrap_or_default());
            // A node's usage comes from its own metrics; pods add their requests and limits.
            let (c, m) = if Some(*t) == on_node { (KubeUtilization { usage: None, ..c }, KubeUtilization { usage: None, ..m }) } else { (c, m) };
            cpu.entry(*t).or_default().add(&c);
            mem.entry(*t).or_default().add(&m);
        }
    }
    for (i, r) in rows.iter_mut().enumerate() {
        if let Some(p) = pods.get(&i) {
            r.pods = Some(*p);
        }
        let kind = r.kind.unwrap_or(KubeKind::Pods);
        if matches!(kind, KubeKind::Deployments | KubeKind::ReplicaSets | KubeKind::DaemonSets | KubeKind::StatefulSets | KubeKind::Jobs | KubeKind::CronJobs | KubeKind::Namespaces) {
            r.cpu = Some(cpu.remove(&i).unwrap_or_default());
            r.memory = Some(mem.remove(&i).unwrap_or_default());
        } else if kind == KubeKind::Nodes {
            let (c, m) = (cpu.remove(&i).unwrap_or_default(), mem.remove(&i).unwrap_or_default());
            if let Some(x) = r.cpu.as_mut() {
                (x.requests, x.limits) = (c.requests, c.limits);
            }
            if let Some(x) = r.memory.as_mut() {
                (x.requests, x.limits) = (m.requests, m.limits);
            }
            r.pods.get_or_insert(0);
        }
    }

    // Tags: Datadog's names, the owners' names, unified service tags, then labels.
    let snapshot: Vec<(Option<KubeKind>, String, Option<KubeObjectRef>)> = rows.iter().map(|r| (r.kind, r.name.clone(), r.owner.clone())).collect();
    for (i, r) in rows.iter_mut().enumerate() {
        let mut tags = vec![format!("kube_cluster_name:{}", r.cluster)];
        if let Some(ns) = &r.namespace {
            tags.push(format!("kube_namespace:{ns}"));
        }
        let kind = r.kind.unwrap_or(KubeKind::Pods);
        let own = match kind {
            KubeKind::Pods => Some("pod_name"),
            KubeKind::Nodes => Some("kube_node"),
            KubeKind::Services => Some("kube_service"),
            KubeKind::Namespaces => Some("kube_namespace"),
            KubeKind::Ingresses => Some("kube_ingress"),
            KubeKind::PersistentVolumeClaims => Some("persistentvolumeclaim"),
            KubeKind::PersistentVolumes => Some("persistentvolume"),
            KubeKind::HorizontalPodAutoscalers => Some("horizontalpodautoscaler"),
            k => k.api_kind().and_then(workload_tag),
        };
        if let Some(t) = own {
            if kind != KubeKind::Namespaces {
                tags.push(format!("{t}:{}", r.name));
            }
        }
        for a in &chains[i] {
            if let (Some(k), name, _) = &snapshot[*a] {
                if let Some(t) = k.api_kind().and_then(workload_tag) {
                    tags.push(format!("{t}:{name}"));
                }
            }
        }
        if let Some(o) = &r.owner {
            tags.push(format!("kube_ownerref_kind:{}", o.kind.to_lowercase()));
            tags.push(format!("kube_ownerref_name:{}", o.name));
        }
        if let Some(n) = &r.node {
            tags.push(format!("kube_node:{n}"));
        }
        if let Some(q) = &r.qos {
            tags.push(format!("kube_qos:{q}"));
        }
        // Set by `to_row` (e.g. `pod_phase`).
        tags.append(&mut r.tags);
        if let Some(t) = &r.service_type {
            tags.push(format!("kube_service_type:{t}"));
        }
        if let Some(c) = &r.storage_class {
            tags.push(format!("kube_storage_class:{c}"));
        }
        if let Some(v) = &r.version {
            tags.push(format!("kubelet_version:{v}"));
        }
        if let Some(roles) = &r.roles {
            tags.extend(roles.split(',').map(|x| format!("kube_node_role:{x}")));
        }
        if kind == KubeKind::Nodes {
            if let Some(os) = r.labels.get("kubernetes.io/os") {
                tags.push(format!("os:{os}"));
            }
        }
        for c in r.containers.iter().filter(|c| !c.init) {
            tags.push(format!("kube_container_name:{}", c.name));
        }
        let mut seen_img = HashSet::new();
        for img in &r.images {
            let (name, short, tag) = image_parts(img);
            if seen_img.insert(name.clone()) {
                tags.push(format!("image_name:{name}"));
                tags.push(format!("short_image:{short}"));
                tags.push(format!("image_tag:{tag}"));
            }
        }
        for (label, key) in [("tags.datadoghq.com/service", "service"), ("tags.datadoghq.com/env", "env"), ("tags.datadoghq.com/version", "version")] {
            if let Some(v) = r.labels.get(label) {
                tags.push(format!("{key}:{v}"));
            }
        }
        if !tags.iter().any(|t| t.starts_with("service:")) {
            if let Some(v) = r.labels.get("app.kubernetes.io/name").or(r.labels.get("app")) {
                tags.push(format!("service:{v}"));
            }
        }
        tags.extend(r.labels.iter().map(|(k, v)| format!("{k}:{v}")));
        r.tags = tags;
    }
    for r in rows.iter_mut().filter(|r| r.kind.and_then(super::provenance::kube_type).is_some()) {
        r.provenance = super::provenance::from_kube(r, &inv.argo_apps);
    }

    rows.extend(clusters(&rows));
    let containers = with_agent_containers(containers(&rows), &inv.agent_containers, &inv.host_cpus);
    rows.extend(images(&containers));
    rows.extend(containers);
    rows.extend(ecs(inv));
    rows.extend(processes(inv));
    rows
}

/// Pod containers enriched with what the Datadog Agent reports for them (network, RSS, runtime id),
/// and a row for every other Agent container (Docker or containerd containers outside Kubernetes).
fn with_agent_containers(mut rows: Vec<KubeResource>, agent: &[AgentContainerRow], host_cpus: &HashMap<String, u32>) -> Vec<KubeResource> {
    let index: HashMap<(&str, &str), usize> = rows.iter().enumerate().filter_map(|(i, r)| Some(((r.owner.as_ref()?.name.as_str(), r.name.as_str()), i))).collect();
    let mut matched = vec![None; agent.len()];
    for (a, m) in agent.iter().zip(matched.iter_mut()) {
        let name = if a.kube_container.is_empty() { a.name.as_str() } else { a.kube_container.as_str() };
        *m = index.get(&(a.pod.as_str(), name)).copied();
    }
    for (a, m) in agent.iter().zip(&matched) {
        if let Some(i) = m {
            let r = &mut rows[*i];
            r.net_sent = Some(a.net_tx);
            r.net_received = Some(a.net_rx);
            r.container_id = Some(a.id.clone());
            r.host_cpus = host_cpus.get(&a.host).copied();
            if a.rss > 0.0 {
                r.memory.get_or_insert_with(Default::default).usage = Some(a.rss);
            }
            r.runtime = Some(a.runtime.clone()).filter(|v| !v.is_empty());
            if !r.tags.iter().any(|t| t.starts_with("container_id:")) {
                r.tags.push(format!("container_id:{}", a.id));
            }
        }
    }
    for (a, _) in agent.iter().zip(&matched).filter(|(_, m)| m.is_none()) {
        let (image_name, short, tag) = image_parts(&a.image);
        let mut tags = vec![format!("host:{}", a.host), format!("container_id:{}", a.id), format!("container_name:{}", a.name), format!("image_name:{image_name}"), format!("short_image:{short}"), format!("image_tag:{tag}")];
        if !a.runtime.is_empty() {
            tags.push(format!("runtime:{}", a.runtime));
        }
        if !a.cluster.is_empty() {
            tags.push(format!("kube_cluster_name:{}", a.cluster));
        }
        let (status, health) = match a.state.as_str() {
            "running" | "" | "unknown" => ("Running", KubeHealth::Ok),
            "restarting" => ("Restarting", KubeHealth::Warning),
            "paused" | "created" => (if a.state == "paused" { "Paused" } else { "Created" }, KubeHealth::Info),
            _ => ("Exited", KubeHealth::Error),
        };
        rows.push(KubeResource {
            uid: format!("container:{}:{}", a.host, a.id),
            kind: Some(KubeKind::Containers),
            cluster: a.cluster.clone(),
            namespace: Some(a.namespace.clone()).filter(|n| !n.is_empty()),
            name: if a.name.is_empty() { a.id.chars().take(12).collect() } else { a.name.clone() },
            created_at: a.started.parse().ok().filter(|t: &i64| *t > 0),
            last_seen: a.seen,
            status: status.into(),
            health,
            tags,
            node: Some(a.host.clone()),
            host_cpus: host_cpus.get(&a.host).copied(),
            cpu: Some(KubeUtilization { usage: Some(a.cpu.max(0.0)), ..Default::default() }),
            memory: Some(KubeUtilization { usage: Some(if a.rss > 0.0 { a.rss } else { a.mem }), ..Default::default() }),
            images: vec![a.image.clone()],
            runtime: Some(a.runtime.clone()).filter(|v| !v.is_empty()),
            net_sent: Some(a.net_tx),
            net_received: Some(a.net_rx),
            container_id: Some(a.id.clone()),
            ..Default::default()
        });
    }
    rows
}

/// One row per container of each pod, tagged like its pod.
fn containers(rows: &[KubeResource]) -> Vec<KubeResource> {
    let mut out = Vec::new();
    for p in rows.iter().filter(|r| r.kind == Some(KubeKind::Pods)) {
        for c in p.containers.iter().filter(|c| !c.init) {
            let (status, health) = match (c.state.as_str(), c.reason.as_deref()) {
                ("running", _) => ("Running".to_string(), if c.ready { KubeHealth::Ok } else { KubeHealth::Warning }),
                (_, Some(r)) if r.contains("BackOff") || r.contains("Err") || r == "OOMKilled" || r == "Error" => (r.to_string(), KubeHealth::Error),
                ("terminated", r) => (r.unwrap_or("Exited").to_string(), KubeHealth::Info),
                (_, r) => (r.unwrap_or("Waiting").to_string(), KubeHealth::Warning),
            };
            let (image_name, short, tag) = image_parts(&c.image);
            let mut tags: Vec<String> = p.tags.iter().filter(|t| !t.starts_with("kube_container_name:") && !t.starts_with("image_") && !t.starts_with("short_image:")).cloned().collect();
            tags.extend([format!("kube_container_name:{}", c.name), format!("container_name:{}", c.name), format!("image_name:{image_name}"), format!("short_image:{short}"), format!("image_tag:{tag}")]);
            out.push(KubeResource {
                uid: format!("{}/{}", p.uid, c.name),
                kind: Some(KubeKind::Containers),
                cluster: p.cluster.clone(),
                namespace: p.namespace.clone(),
                name: c.name.clone(),
                created_at: c.started_at,
                last_seen: p.last_seen,
                status,
                health,
                tags,
                owner: Some(KubeObjectRef { kind: "Pod".into(), name: p.name.clone(), uid: p.uid.clone() }),
                cpu: Some(c.cpu.clone()),
                memory: Some(c.memory.clone()),
                restarts: Some(c.restarts),
                node: p.node.clone(),
                images: vec![c.image.clone()],
                ..Default::default()
            });
        }
    }
    out
}

/// Images in use, with the containers running each.
fn images(containers: &[KubeResource]) -> Vec<KubeResource> {
    let mut by: BTreeMap<String, KubeResource> = BTreeMap::new();
    for c in containers {
        let Some(img) = c.images.first() else { continue };
        let (name, short, tag) = image_parts(img);
        let r = by.entry(format!("{name}:{tag}")).or_insert_with(|| KubeResource {
            uid: format!("image:{name}:{tag}"),
            kind: Some(KubeKind::ContainerImages),
            name: name.clone(),
            image_tag: Some(tag.clone()),
            status: "In Use".into(),
            health: KubeHealth::Ok,
            running_containers: Some(0),
            tags: vec![format!("image_name:{name}"), format!("short_image:{short}"), format!("image_tag:{tag}")],
            ..Default::default()
        });
        if c.status == "Running" {
            *r.running_containers.get_or_insert(0) += 1;
        }
        r.last_seen = r.last_seen.max(c.last_seen);
        if !c.cluster.is_empty() && !r.tags.contains(&format!("kube_cluster_name:{}", c.cluster)) {
            r.tags.push(format!("kube_cluster_name:{}", c.cluster));
            r.cluster = if r.cluster.is_empty() { c.cluster.clone() } else { format!("{},{}", r.cluster, c.cluster) };
        }
    }
    by.into_values().collect()
}

/// Processes of every host, as the Processes explorer lists them.
fn processes(inv: &Inventory) -> Vec<KubeResource> {
    inv.processes
        .iter()
        .map(|p| {
            let name = if p.cmdline.is_empty() {
                p.exe.clone()
            } else {
                p.cmdline.clone()
            };
            let mut tags = vec![format!("host:{}", p.host)];
            for (k, v) in [
                ("command", &p.exe),
                ("user", &p.user),
                ("container_id", &p.container),
                ("kube_container_name", &p.container_name),
                ("pod_name", &p.pod),
                ("kube_namespace", &p.namespace),
                ("kube_cluster_name", &p.cluster),
            ] {
                if !v.is_empty() {
                    tags.push(format!("{k}:{v}"));
                }
            }
            let cpus = inv.host_cpus.get(&p.host).copied();
            KubeResource {
                uid: format!("process:{}:{}:{}", p.host, p.pid, p.created),
                kind: Some(KubeKind::Processes),
                cluster: p.cluster.clone(),
                namespace: Some(p.namespace.clone()).filter(|n| !n.is_empty()),
                name,
                created_at: p.created.parse().ok().filter(|t: &i64| *t > 0),
                last_seen: p.seen,
                status: "Running".into(),
                health: KubeHealth::Ok,
                node: Some(p.host.clone()),
                user: Some(p.user.clone()).filter(|u| !u.is_empty()),
                host_cpus: cpus,
                cpu: Some(KubeUtilization {
                    usage: Some(p.cpu.max(0.0)),
                    capacity: cpus.map(f64::from),
                    ..Default::default()
                }),
                memory: Some(KubeUtilization {
                    usage: Some(p.rss.max(0.0)),
                    ..Default::default()
                }),
                owner: Some(p.pod.clone())
                    .filter(|x| !x.is_empty())
                    .map(|pod| KubeObjectRef {
                        kind: "Pod".into(),
                        name: pod,
                        uid: String::new(),
                    }),
                ip: Some(p.pid.clone()),
                tags,
                ..Default::default()
            }
        })
        .collect()
}

/// ECS tasks, their containers, task definitions, services and clusters, from task metadata metrics.
fn ecs(inv: &Inventory) -> Vec<KubeResource> {
    const MIB: f64 = 1024.0 * 1024.0;
    let mut out = Vec::new();
    let mut tasks: Vec<KubeResource> = Vec::new();
    for e in &inv.ecs {
        let res: HashMap<String, String> = serde_json::from_str(&e.res_json).unwrap_or_default();
        let get = |k: &str| res.get(k).filter(|v| !v.is_empty()).cloned();
        let cluster = get("aws.ecs.cluster.name").unwrap_or_default();
        let family = get("aws.ecs.task.family").unwrap_or_default();
        let revision = get("aws.ecs.task.revision").unwrap_or_default();
        let launch = get("aws.ecs.launch_type").map(|l| l.to_lowercase());
        let mut tags = vec![format!("ecs_cluster:{cluster}"), format!("task_family:{family}"), format!("task_version:{revision}"), format!("task_arn:{}", e.arn)];
        for (k, t) in [("aws.ecs.service.name", "ecs_service"), ("cloud.region", "region"), ("cloud.account.id", "aws_account"), ("cloud.availability_zone", "availability_zone")] {
            if let Some(v) = get(k) {
                tags.push(format!("{t}:{v}"));
            }
        }
        if let Some(l) = &launch {
            tags.push(format!("task_launch_type:{l}"));
        }
        let task_id = get("aws.ecs.task.id").unwrap_or_else(|| e.arn.rsplit('/').next().unwrap_or(&e.arn).to_string());
        let usage = |v: Option<f64>| v.filter(|x| x.is_finite() && *x >= 0.0);
        if e.container.is_empty() {
            let status = get("aws.ecs.task.known_status").unwrap_or_else(|| "UNKNOWN".into()).to_uppercase();
            let health = match status.as_str() {
                "RUNNING" => KubeHealth::Ok,
                "STOPPED" | "DEPROVISIONING" | "STOPPING" => KubeHealth::Error,
                _ => KubeHealth::Warning,
            };
            tags.push(format!("task_status:{}", status.to_lowercase()));
            // The task metadata endpoint has no health check result: Datadog shows UNKNOWN too.
            tags.push("task_health:unknown".into());
            tasks.push(KubeResource {
                uid: e.arn.clone(),
                kind: Some(KubeKind::EcsTasks),
                cluster: cluster.clone(),
                name: task_id,
                created_at: get("aws.ecs.task.pull_started_at").and_then(|t| parse_time(&t)),
                last_seen: e.seen,
                status,
                health,
                task_definition: Some(format!("{family}:{revision}")),
                launch_type: launch,
                task_health: Some("UNKNOWN".into()),
                cpu_reservation: usage(e.cpu_reserved),
                memory_reservation: usage(e.mem_reserved).map(|m| m * MIB),
                cpu: Some(KubeUtilization { usage: usage(e.cpu), limits: usage(e.cpu_reserved), ..Default::default() }),
                memory: Some(KubeUtilization { usage: usage(e.mem), limits: usage(e.mem_reserved).map(|m| m * MIB), ..Default::default() }),
                tags,
                ..Default::default()
            });
        } else {
            let status = get("aws.ecs.container.know_status").or(get("aws.ecs.container.known_status")).unwrap_or_else(|| "UNKNOWN".into());
            let image = get("container.image.name").map(|n| format!("{n}:{}", get("container.image.tag").unwrap_or_else(|| "latest".into()))).or(get("container.image.tag")).unwrap_or_default();
            tags.extend([format!("container_name:{}", e.container), format!("task_id:{task_id}")]);
            if !image.is_empty() {
                let (name, short, tag) = image_parts(&image);
                tags.extend([format!("image_name:{name}"), format!("short_image:{short}"), format!("image_tag:{tag}")]);
            }
            let running = status.eq_ignore_ascii_case("RUNNING");
            out.push(KubeResource {
                uid: format!("{}/{}", e.arn, e.container),
                kind: Some(KubeKind::Containers),
                cluster: cluster.clone(),
                name: e.container.clone(),
                created_at: get("aws.ecs.container.started_at").and_then(|t| parse_time(&t)),
                last_seen: e.seen,
                status: if running { "Running".into() } else { status.clone() },
                health: if running { KubeHealth::Ok } else { KubeHealth::Info },
                owner: Some(KubeObjectRef { kind: "Task".into(), name: task_id, uid: e.arn.clone() }),
                cpu: Some(KubeUtilization { usage: usage(e.cpu), limits: usage(e.cpu_reserved), ..Default::default() }),
                memory: Some(KubeUtilization { usage: usage(e.mem), limits: usage(e.mem_reserved).map(|m| m * MIB), ..Default::default() }),
                images: if image.is_empty() { vec![] } else { vec![image] },
                tags,
                ..Default::default()
            });
        }
    }
    // Task definitions, services and clusters roll up their tasks.
    let mut defs: BTreeMap<String, KubeResource> = BTreeMap::new();
    let mut services: BTreeMap<(String, String), KubeResource> = BTreeMap::new();
    let mut clusters: BTreeMap<String, KubeResource> = BTreeMap::new();
    let tag = |t: &KubeResource, k: &str| t.values(k).first().map(|v| v.to_string());
    for t in &tasks {
        let shared: Vec<String> = t.tags.iter().filter(|x| x.starts_with("region:") || x.starts_with("aws_account:") || x.starts_with("task_launch_type:")).cloned().collect();
        let def = t.task_definition.clone().unwrap_or_default();
        let d = defs.entry(def.clone()).or_insert_with(|| KubeResource {
            uid: format!("taskdef:{def}"),
            kind: Some(KubeKind::EcsTaskDefinitions),
            name: def.clone(),
            status: "ACTIVE".into(),
            health: KubeHealth::Ok,
            launch_type: t.launch_type.clone(),
            cpu_reservation: t.cpu_reservation,
            memory_reservation: t.memory_reservation,
            tasks: Some(0),
            tags: [vec![format!("task_family:{}", tag(t, "task_family").unwrap_or_default()), format!("task_version:{}", tag(t, "task_version").unwrap_or_default())], shared.clone()].concat(),
            ..Default::default()
        });
        *d.tasks.get_or_insert(0) += 1;
        d.last_seen = d.last_seen.max(t.last_seen);
        if let Some(svc) = tag(t, "ecs_service") {
            let s = services.entry((t.cluster.clone(), svc.clone())).or_insert_with(|| KubeResource {
                uid: format!("ecs-service:{}/{svc}", t.cluster),
                kind: Some(KubeKind::EcsServices),
                cluster: t.cluster.clone(),
                name: svc.clone(),
                status: "ACTIVE".into(),
                health: KubeHealth::Ok,
                launch_type: t.launch_type.clone(),
                task_definition: t.task_definition.clone(),
                tasks: Some(0),
                tags: [vec![format!("ecs_cluster:{}", t.cluster), format!("ecs_service:{svc}")], shared.clone()].concat(),
                ..Default::default()
            });
            if t.status == "RUNNING" {
                *s.tasks.get_or_insert(0) += 1;
            }
            s.last_seen = s.last_seen.max(t.last_seen);
        }
        let c = clusters.entry(t.cluster.clone()).or_insert_with(|| KubeResource {
            uid: format!("ecs-cluster:{}", t.cluster),
            kind: Some(KubeKind::EcsClusters),
            cluster: t.cluster.clone(),
            name: t.cluster.clone(),
            status: "ACTIVE".into(),
            health: KubeHealth::Ok,
            tasks: Some(0),
            services: Some(0),
            tags: [vec![format!("ecs_cluster:{}", t.cluster)], shared.into_iter().filter(|x| !x.starts_with("task_launch_type:")).collect()].concat(),
            ..Default::default()
        });
        if t.status == "RUNNING" {
            *c.tasks.get_or_insert(0) += 1;
        }
        c.last_seen = c.last_seen.max(t.last_seen);
    }
    for (cluster, _) in services.keys() {
        if let Some(c) = clusters.get_mut(cluster) {
            *c.services.get_or_insert(0) += 1;
        }
    }
    out.extend(tasks);
    out.extend(defs.into_values());
    out.extend(services.into_values());
    out.extend(clusters.into_values());
    out
}

/// Clusters are the sum of their nodes; their version is the newest kubelet's.
fn clusters(rows: &[KubeResource]) -> Vec<KubeResource> {
    let mut out: BTreeMap<String, KubeResource> = BTreeMap::new();
    for r in rows {
        let c = out.entry(r.cluster.clone()).or_insert_with(|| KubeResource {
            uid: format!("cluster:{}", r.cluster),
            kind: Some(KubeKind::Clusters),
            cluster: r.cluster.clone(),
            name: r.cluster.clone(),
            tags: vec![format!("kube_cluster_name:{}", r.cluster)],
            cpu: Some(KubeUtilization::default()),
            memory: Some(KubeUtilization::default()),
            nodes: Some(0),
            pods: Some(0),
            ..Default::default()
        });
        c.last_seen = c.last_seen.max(r.last_seen);
        match r.kind {
            Some(KubeKind::Nodes) => {
                *c.nodes.get_or_insert(0) += 1;
                c.cpu.get_or_insert_default().add(r.cpu.as_ref().unwrap_or(&KubeUtilization::default()));
                c.memory.get_or_insert_default().add(r.memory.as_ref().unwrap_or(&KubeUtilization::default()));
                c.version = c.version.clone().max(r.version.clone());
                c.created_at = match (c.created_at, r.created_at) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                if r.health != KubeHealth::Ok {
                    c.health = KubeHealth::Warning;
                }
            }
            Some(KubeKind::Pods) => *c.pods.get_or_insert(0) += 1,
            _ => {}
        }
    }
    out.into_values()
        .map(|mut c| {
            let nodes = c.nodes.unwrap_or(0);
            if c.health != KubeHealth::Warning {
                c.health = if nodes > 0 { KubeHealth::Ok } else { KubeHealth::Info };
            }
            c.status = if c.health == KubeHealth::Ok { "Healthy".into() } else if nodes == 0 { "No Nodes".into() } else { "Degraded".into() };
            c
        })
        .collect()
}

// ================================================================ explorer

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KubeSearchRequest {
    pub kind: KubeKind,
    /// `kube_namespace:shop status:crashloopbackoff app:checkout` + free text on the name.
    #[serde(default)]
    pub query: String,
    /// Tag keys, comma-separated (`kube_namespace`, `kube_cluster_name,kube_namespace,kube_deployment`, a label key, …).
    pub group_by: Option<String>,
    /// Column to sort by: name, status, age, restarts, cpu, memory, namespace, cluster, node, ….
    pub sort: Option<String>,
    #[serde(default)]
    pub desc: bool,
    #[serde(default)]
    pub offset: usize,
    pub limit: usize,
    /// Tag keys added as facets ("+ Add").
    #[serde(default)]
    pub extra: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct KubeFacetValue {
    pub value: String,
    pub count: usize,
}

#[derive(Serialize, ToSchema)]
pub struct KubeFacet {
    pub key: String,
    pub values: Vec<KubeFacetValue>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KubeGroup {
    /// The group's values joined with ", " (one per group-by key).
    pub key: String,
    /// The group's value for each group-by key, in order.
    pub values: Vec<String>,
    pub count: usize,
    pub cpu: KubeUtilization,
    pub memory: KubeUtilization,
    /// Every member sets CPU (memory) requests and limits. Datadog shows no utilization for a
    /// group with a container that lacks them.
    pub cpu_complete: bool,
    pub memory_complete: bool,
}

#[derive(Serialize, ToSchema)]
pub struct KubeKindCount {
    pub kind: KubeKind,
    pub count: usize,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KubeSearchPage {
    pub items: Vec<KubeResource>,
    pub total: usize,
    pub groups: Option<Vec<KubeGroup>>,
    pub facets: Vec<KubeFacet>,
    /// Objects of each kind matching the query.
    pub kinds: Vec<KubeKindCount>,
    /// Every tag key seen on this kind, for the group-by menu.
    pub tag_keys: Vec<String>,
    /// Objects of this kind with each tag key, for the facets' "+ Add".
    pub tag_key_counts: Vec<KubeFacetValue>,
}

/// Added tag facets per search.
const MAX_EXTRA_FACETS: usize = 10;

/// The facets of a kind (cluster, namespace, status, the kind's own), then the added tag keys the
/// kind has (`seen`), once each.
fn facet_keys(kind: KubeKind, extra: &[String], seen: &[String]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    if !kind.is_ecs() && kind != KubeKind::Processes {
        keys.push("kube_cluster_name".into());
    }
    if kind.namespaced() {
        keys.push("kube_namespace".into());
    }
    if kind != KubeKind::Processes {
        keys.push("status".into());
    }
    keys.extend(kind.facets().iter().map(|k| k.to_string()));
    for k in extra.iter().filter(|k| seen.contains(k)).take(MAX_EXTRA_FACETS) {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    keys
}

fn sort_key(r: &KubeResource, field: &str) -> SortVal {
    let pct = |u: &Option<KubeUtilization>| u.as_ref().and_then(|u| u.usage).unwrap_or(-1.0);
    match field {
        "status" => SortVal::S(r.status.clone()),
        "age" => SortVal::N(-(r.created_at.unwrap_or(i64::MAX) as f64)),
        "restarts" => SortVal::N(r.restarts.unwrap_or(0) as f64),
        "cpu" => SortVal::N(pct(&r.cpu)),
        "memory" => SortVal::N(pct(&r.memory)),
        "cpu_requests" => SortVal::N(r.cpu.as_ref().and_then(|u| u.requests).unwrap_or(-1.0)),
        "memory_requests" => SortVal::N(r.memory.as_ref().and_then(|u| u.requests).unwrap_or(-1.0)),
        "namespace" => SortVal::S(r.namespace.clone().unwrap_or_default()),
        "cluster" => SortVal::S(r.cluster.clone()),
        "node" => SortVal::S(r.node.clone().unwrap_or_default()),
        "pods" => SortVal::N(r.pods.unwrap_or(0) as f64),
        "desired" => SortVal::N(r.desired.unwrap_or(0) as f64),
        "type" => SortVal::S(r.service_type.clone().unwrap_or_default()),
        "user" => SortVal::S(r.user.clone().unwrap_or_default()),
        _ => SortVal::S(r.name.clone()),
    }
}

#[derive(PartialEq, PartialOrd)]
enum SortVal {
    S(String),
    N(f64),
}

fn group_values(r: &KubeResource, keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| r.values(k).first().map(|v| v.to_string()).unwrap_or_else(|| format!("no {k}"))).collect()
}

fn group_of(r: &KubeResource, keys: &[&str]) -> String {
    group_values(r, keys).join(", ")
}

/// Requests and limits are set on every container (pods) or member (`memory` false = CPU).
fn complete(r: &KubeResource, memory: bool) -> bool {
    let set = |u: &KubeUtilization| u.requests.is_some() && u.limits.is_some();
    match r.kind {
        Some(KubeKind::Pods) => r.containers.iter().filter(|c| !c.init).all(|c| set(if memory { &c.memory } else { &c.cpu })),
        _ => (if memory { r.memory.as_ref() } else { r.cpu.as_ref() }).is_some_and(set),
    }
}

#[utoipa::path(post, path = "/api/v1/orchestration/search", operation_id = "search_orchestration", request_body = KubeSearchRequest, responses((status = 200, body = KubeSearchPage)), tag = "orchestration")]
pub async fn search(State(st): State<AppState>, OrgId(org): OrgId, Json(req): Json<KubeSearchRequest>) -> ApiResult<KubeSearchPage> {
    let all = inventory(&st, &org).await?;
    let terms = parse_query(&req.query);
    // Counts of every kind under the same filter (the Overview's cluster / namespace cards).
    let mut matching: HashMap<KubeKind, usize> = HashMap::new();
    for r in all.iter().filter(|r| r.matches(&terms)) {
        if let Some(k) = r.kind {
            *matching.entry(k).or_default() += 1;
        }
    }
    let kinds = KubeKind::ALL.into_iter().map(|k| KubeKindCount { kind: k, count: matching.get(&k).copied().unwrap_or(0) }).collect();
    let of_kind: Vec<&KubeResource> = all.iter().filter(|r| r.kind == Some(req.kind)).collect();

    let mut key_counts: BTreeMap<String, usize> = BTreeMap::new();
    for r in &of_kind {
        for k in r.tags.iter().filter_map(|t| t.split_once(':').map(|(k, _)| k)).collect::<HashSet<_>>() {
            *key_counts.entry(k.to_string()).or_default() += 1;
        }
    }
    let tag_keys: Vec<String> = key_counts.keys().cloned().collect();
    let mut tag_key_counts: Vec<KubeFacetValue> = key_counts.into_iter().map(|(value, count)| KubeFacetValue { value, count }).collect();
    tag_key_counts.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));

    // KubeFacet counts honour every filter except the facet's own.
    let facets = facet_keys(req.kind, &req.extra, &tag_keys)
        .into_iter()
        .map(|key| {
            let key = key.as_str();
            let others: Vec<Term> = terms.iter().filter(|t| !matches!(t, Term::Tag { key: k, .. } if k == key)).cloned().collect();
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for r in of_kind.iter().filter(|r| r.matches(&others)) {
                for v in r.values(key).into_iter().collect::<HashSet<_>>() {
                    *counts.entry(v.to_string()).or_default() += 1;
                }
            }
            let mut values: Vec<KubeFacetValue> = counts.into_iter().map(|(value, count)| KubeFacetValue { value, count }).collect();
            values.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));
            values.truncate(50);
            KubeFacet { key: key.to_string(), values }
        })
        .filter(|f| !f.values.is_empty())
        .collect();

    let mut rows: Vec<&KubeResource> = of_kind.into_iter().filter(|r| r.matches(&terms)).collect();
    let field = req.sort.as_deref().unwrap_or("name");
    let cmp = |a: &&KubeResource, b: &&KubeResource| {
        let o = sort_key(a, field).partial_cmp(&sort_key(b, field)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.name.cmp(&b.name));
        if req.desc {
            o.reverse()
        } else {
            o
        }
    };
    let total = rows.len();
    let limit = req.limit.clamp(1, 1000);
    let groups = match req.group_by.as_deref().filter(|g| !g.is_empty()) {
        Some(g) => {
            let g: Vec<&str> = g.split(',').map(str::trim).filter(|k| !k.is_empty()).collect();
            let g = g.as_slice();
            let mut groups: BTreeMap<String, KubeGroup> = BTreeMap::new();
            for r in &rows {
                let key = group_of(r, g);
                let e = groups.entry(key.clone()).or_insert_with(|| KubeGroup {
                    key,
                    values: group_values(r, g),
                    count: 0,
                    cpu: KubeUtilization::default(),
                    memory: KubeUtilization::default(),
                    cpu_complete: true,
                    memory_complete: true,
                });
                e.count += 1;
                e.cpu_complete &= complete(r, false);
                e.memory_complete &= complete(r, true);
                e.cpu.add(r.cpu.as_ref().unwrap_or(&KubeUtilization::default()));
                e.memory.add(r.memory.as_ref().unwrap_or(&KubeUtilization::default()));
            }
            let mut groups: Vec<KubeGroup> = groups.into_values().collect();
            groups.sort_by(|a, b| b.count.cmp(&a.count).then(a.key.cmp(&b.key)));
            let rank: HashMap<String, usize> = groups.iter().enumerate().map(|(i, g)| (g.key.clone(), i)).collect();
            rows.sort_by(|a, b| rank[&group_of(a, g)].cmp(&rank[&group_of(b, g)]).then_with(|| cmp(a, b)));
            Some(groups)
        }
        None => {
            rows.sort_by(cmp);
            None
        }
    };
    let items = rows.into_iter().skip(req.offset).take(limit).cloned().collect();
    Ok(Json(KubeSearchPage { items, total, groups, facets, kinds, tag_keys, tag_key_counts }))
}

// ================================================================ side panel

#[derive(Serialize, ToSchema, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KubeEvent {
    pub timestamp: i64,
    /// Normal / Warning
    pub event_type: String,
    pub reason: String,
    pub message: String,
    pub object_kind: String,
    pub object_name: String,
    pub count: u32,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KubeDetail {
    pub resource: KubeResource,
    /// The object as the API server returned it, without `managedFields`.
    #[schema(value_type = Object)]
    pub manifest: Value,
    /// Owners up the chain, then pods, services and other objects related to this one.
    pub related: Vec<KubeResource>,
    pub events: Vec<KubeEvent>,
}

/// An object events are about: its API kind, namespace ('' when cluster-scoped) and name.
type EventObject = (String, String, String);

/// The latest 200 events of a cluster's `objects` (by uid, or by kind, namespace and name), or of the whole cluster
/// (None): the OpenTelemetry Collector's (`otel.k8s_events`) and the Datadog Agent's of the last 7 days
/// (`otel.otel_events`, source `kubernetes`), newest first.
async fn object_events(ch: &clickhouse::Client, cluster: &str, uids: &[String], objects: Option<&[EventObject]>) -> Result<Vec<KubeEvent>, clickhouse::error::Error> {
    #[derive(clickhouse::Row, Deserialize)]
    struct Ev {
        ts: i64,
        typ: String,
        reason: String,
        note: String,
        kind: String,
        name: String,
        count: u32,
    }
    const COLUMNS: &str = "SELECT toUnixTimestamp64Milli(Timestamp) AS ts, Type AS typ, Reason AS reason, Note AS note, RegardingKind AS kind, RegardingName AS name, Count AS count FROM otel.k8s_events \
         WHERE OrgId = {oc_org:String} AND Cluster = ?";
    let keys: Option<Vec<String>> = objects.map(|objects| objects.iter().map(|(kind, ns, name)| format!("{kind}/{ns}/{name}")).collect());
    let otel = match &keys {
        None => ch.query(&format!("{COLUMNS} ORDER BY Timestamp DESC LIMIT 200")).bind(cluster).fetch_all::<Ev>().await?,
        Some(keys) => {
            ch.query(&format!("{COLUMNS} AND (RegardingUid IN ? OR concat(RegardingKind, '/', RegardingNamespace, '/', RegardingName) IN ?) ORDER BY Timestamp DESC LIMIT 200"))
                .bind(cluster)
                .bind(uids)
                .bind(keys)
                .fetch_all::<Ev>()
                .await?
        }
    };
    let datadog = datadog_event_rows(ch, cluster, keys.as_deref()).await?;
    let mut events: Vec<KubeEvent> = otel
        .into_iter()
        .map(|e| KubeEvent { timestamp: e.ts, event_type: e.typ, reason: e.reason, message: e.note, object_kind: e.kind, object_name: e.name, count: e.count })
        .chain(datadog.into_iter().flat_map(|e| datadog_events(e.ts, &e.alert, &e.tags, &e.body)))
        .collect();
    events.sort_by_key(|e| std::cmp::Reverse(e.timestamp));
    events.truncate(200);
    Ok(events)
}

#[derive(clickhouse::Row, Deserialize)]
struct DatadogEventRow {
    ts: i64,
    alert: String,
    tags: String,
    body: String,
}

/// The Datadog Agent's Kubernetes events of the last 7 days in `cluster`, about the objects `keys`
/// (`kind/namespace/name`) or all of them (None), newest 200. The tag regexes have no `?`: the client takes
/// every `?` for a parameter.
async fn datadog_event_rows(ch: &clickhouse::Client, cluster: &str, keys: Option<&[String]>) -> Result<Vec<DatadogEventRow>, clickhouse::error::Error> {
    const COLUMNS: &str = "SELECT toUnixTimestamp64Milli(Timestamp) AS ts, LogAttributes['alert_type'] AS alert, LogAttributes['tags'] AS tags, Body AS body FROM otel.otel_events \
         WHERE OrgId = {oc_org:String} AND TimestampTime > now() - INTERVAL 7 DAY AND LogAttributes['source_type_name'] = 'kubernetes' AND ResourceAttributes['k8s.cluster.name'] = ?";
    match keys {
        None => ch.query(&format!("{COLUMNS} ORDER BY Timestamp DESC LIMIT 200")).bind(cluster).fetch_all().await,
        Some(keys) => {
            ch.query(&format!(
                "{COLUMNS} AND concat(regexpExtract(LogAttributes['tags'], '(^|,)kube_kind:([^,]*)', 2), '/', regexpExtract(LogAttributes['tags'], '(^|,)kube_namespace:([^,]*)', 2), '/', \
                 regexpExtract(LogAttributes['tags'], '(^|,)kube_name:([^,]*)', 2)) IN ? ORDER BY Timestamp DESC LIMIT 200"
            ))
            .bind(cluster)
            .bind(keys)
            .fetch_all()
            .await
        }
    }
}

/// A Datadog Agent Kubernetes event as one event per reason: its body has a `<count> **<Reason>**: <message>` line
/// per reason, its tags name the object (`kube_kind`, `kube_name`).
fn datadog_events(ts: i64, alert: &str, tags: &str, body: &str) -> Vec<KubeEvent> {
    let tag = |key: &str| tags.split(',').find_map(|t| t.strip_prefix(key)?.strip_prefix(':')).unwrap_or_default().to_string();
    let event_type = if matches!(alert, "warning" | "error") { "Warning" } else { "Normal" };
    body.lines()
        .filter_map(|line| {
            let (count, rest) = line.trim().split_once(' ')?;
            let (reason, message) = rest.strip_prefix("**")?.split_once("**: ")?;
            Some(KubeEvent { timestamp: ts, event_type: event_type.into(), reason: reason.into(), message: message.trim().into(), object_kind: tag("kube_kind"), object_name: tag("kube_name"), count: count.parse().ok()? })
        })
        .collect()
}

#[utoipa::path(get, path = "/api/v1/orchestration/resources/{uid}", operation_id = "get_orchestration_resource", params(("uid" = String, Path)), responses((status = 200, body = KubeDetail), (status = 404, body = crate::error::ErrorBody)), tag = "orchestration")]
pub async fn detail(State(st): State<AppState>, OrgId(org): OrgId, Path(uid): Path<String>) -> ApiResult<KubeDetail> {
    let rows = inventory(&st, &org).await?;
    let r = rows.iter().find(|r| r.uid == uid).cloned().ok_or_else(|| ApiError::NotFound("Kubernetes resource not found".into()))?;
    let mut manifest = match r.kind.and_then(KubeKind::api_kind) {
        Some(_) => manifest(&st.ch(&org), &uid).await?,
        None => Value::Null,
    };
    if let Some(m) = manifest.get_mut("metadata").and_then(Value::as_object_mut) {
        m.remove("managedFields");
    }
    let related = related(&rows, &r);

    // Events about the object and, for workloads, about the objects related to it (owners and pods).
    let mut about: Vec<&KubeResource> = vec![&r];
    if matches!(r.kind, Some(KubeKind::Deployments | KubeKind::ReplicaSets | KubeKind::DaemonSets | KubeKind::StatefulSets | KubeKind::Jobs | KubeKind::CronJobs)) {
        about.extend(related.iter().filter(|x| x.kind != Some(KubeKind::Services)));
    }
    let uids: Vec<String> = about.iter().map(|x| x.uid.clone()).collect();
    let objects: Vec<EventObject> =
        about.iter().filter_map(|x| Some((x.kind.and_then(KubeKind::api_kind)?.to_string(), x.namespace.clone().unwrap_or_default(), x.name.clone()))).collect();
    let events = object_events(&st.ch(&org), &r.cluster, &uids, (r.kind != Some(KubeKind::Clusters)).then_some(objects.as_slice())).await?;
    Ok(Json(KubeDetail { resource: r, manifest, related, events }))
}

/// The object as last received (Null when it is gone).
async fn manifest(ch: &clickhouse::Client, uid: &str) -> Result<Value, ApiError> {
    let body = ch.query("SELECT Body FROM otel.k8s_resources WHERE OrgId = {oc_org:String} AND Uid = ? ORDER BY LastSeen DESC LIMIT 1").bind(uid).fetch_optional::<String>().await?;
    Ok(body.and_then(|b| serde_json::from_str(&b).ok()).unwrap_or(Value::Null))
}

/// Datadog's "Related Resources": the owner chain, owned objects and pods, and services that select them.
fn related(rows: &[KubeResource], r: &KubeResource) -> Vec<KubeResource> {
    let same_cluster = |x: &&KubeResource| x.cluster == r.cluster && x.uid != r.uid;
    let mut out: Vec<KubeResource> = Vec::new();
    let push = |x: &KubeResource, out: &mut Vec<KubeResource>| {
        if !out.iter().any(|o| o.uid == x.uid) {
            out.push(x.clone());
        }
    };
    // Owners.
    let mut cur = r.owner.clone();
    while let Some(o) = cur {
        match rows.iter().find(|x| x.uid == o.uid) {
            Some(x) => {
                push(x, &mut out);
                cur = x.owner.clone();
            }
            None => break,
        }
    }
    // Descendants (two levels: deployment → replicasets → pods, cronjob → jobs → pods).
    let children = |uid: &str| rows.iter().filter(|x| x.owner.as_ref().is_some_and(|o| o.uid == uid)).cloned().collect::<Vec<_>>();
    for c in children(&r.uid) {
        for g in children(&c.uid) {
            push(&g, &mut out);
        }
        push(&c, &mut out);
    }
    match r.kind {
        Some(KubeKind::Nodes) => rows.iter().filter(same_cluster).filter(|x| x.kind == Some(KubeKind::Pods) && x.node.as_deref() == Some(r.name.as_str())).for_each(|x| push(x, &mut out)),
        Some(KubeKind::Namespaces) => rows
            .iter()
            .filter(same_cluster)
            .filter(|x| x.namespace.as_deref() == Some(r.name.as_str()) && matches!(x.kind, Some(KubeKind::Deployments | KubeKind::DaemonSets | KubeKind::StatefulSets | KubeKind::CronJobs | KubeKind::Services)))
            .for_each(|x| push(x, &mut out)),
        Some(KubeKind::Clusters) => rows.iter().filter(same_cluster).filter(|x| x.kind == Some(KubeKind::Nodes)).for_each(|x| push(x, &mut out)),
        // ECS: a definition's, service's or cluster's tasks; an image's containers.
        Some(KubeKind::EcsTaskDefinitions) => rows.iter().filter(|x| x.kind == Some(KubeKind::EcsTasks) && x.task_definition.as_deref() == Some(r.name.as_str())).for_each(|x| push(x, &mut out)),
        Some(KubeKind::EcsServices) => rows
            .iter()
            .filter(same_cluster)
            .filter(|x| x.kind == Some(KubeKind::EcsTasks) && x.values("ecs_service").contains(&r.name.as_str()))
            .for_each(|x| push(x, &mut out)),
        Some(KubeKind::EcsClusters) => rows.iter().filter(|x| x.cluster == r.cluster && matches!(x.kind, Some(KubeKind::EcsTasks | KubeKind::EcsServices))).for_each(|x| push(x, &mut out)),
        Some(KubeKind::ContainerImages) => {
            let tag = r.image_tag.clone().unwrap_or_default();
            rows.iter()
                .filter(|x| x.kind == Some(KubeKind::Containers) && x.images.first().is_some_and(|i| image_parts(i).0 == r.name && image_parts(i).2 == tag))
                .for_each(|x| push(x, &mut out))
        }
        Some(KubeKind::Services) => {
            let sel: Vec<(String, String)> = r.selector.iter().flat_map(|s| s.split(',')).filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
            if !sel.is_empty() {
                rows.iter()
                    .filter(same_cluster)
                    .filter(|x| x.kind == Some(KubeKind::Pods) && x.namespace == r.namespace && sel.iter().all(|(k, v)| x.labels.get(k) == Some(v)))
                    .for_each(|x| push(x, &mut out));
            }
        }
        _ => {}
    }
    if r.kind == Some(KubeKind::EcsTasks) {
        let svc = r.values("ecs_service").first().map(|v| v.to_string());
        rows.iter()
            .filter(|x| {
                (x.kind == Some(KubeKind::EcsTaskDefinitions) && Some(&x.name) == r.task_definition.as_ref())
                    || (x.kind == Some(KubeKind::EcsServices) && x.cluster == r.cluster && Some(&x.name) == svc.as_ref())
                    || (x.kind == Some(KubeKind::EcsClusters) && x.cluster == r.cluster)
            })
            .for_each(|x| push(x, &mut out));
    }
    // Services selecting this pod or the pods of this workload.
    let pods: Vec<KubeResource> = if r.kind == Some(KubeKind::Pods) { vec![r.clone()] } else { out.iter().filter(|x| x.kind == Some(KubeKind::Pods)).cloned().collect() };
    if r.kind != Some(KubeKind::Services) && r.kind != Some(KubeKind::Nodes) {
        for svc in rows.iter().filter(same_cluster).filter(|x| x.kind == Some(KubeKind::Services)) {
            let sel: Vec<(&str, &str)> = svc.selector.iter().flat_map(|s| s.split(',')).filter_map(|kv| kv.split_once('=')).collect();
            if !sel.is_empty() && pods.iter().any(|p| p.namespace == svc.namespace && sel.iter().all(|(k, v)| p.labels.get(*k).map(String::as_str) == Some(*v))) {
                push(svc, &mut out);
            }
        }
    }
    out.truncate(500);
    out
}

/// Every current object of the org with ownership, rollups and tags resolved (the resource catalog
/// and change tracking read them).
pub(crate) async fn resources(st: &AppState, org: &str) -> Result<Arc<Vec<KubeResource>>, ApiError> {
    inventory(st, org).await
}

/// The org's current deployments and their replica sets, without usage (change tracking's rollouts).
pub(crate) async fn replica_sets(st: &AppState, org: &str) -> Result<Vec<KubeResource>, ApiError> {
    let objects = load_objects(&st.ch(org), &["Deployment", "ReplicaSet"]).await?;
    let inv = Inventory { objects, pod_usage: HashMap::new(), container_usage: HashMap::new(), node_usage: HashMap::new(), ecs: Vec::new(), processes: Vec::new(), agent_containers: Vec::new(), host_cpus: HashMap::new(), argo_apps: Vec::new() };
    Ok(build(&inv).into_iter().filter(|r| r.kind == Some(KubeKind::ReplicaSets)).collect())
}

/// The node named like a host and the pods running on it, for the host panel.
pub async fn host_inventory(st: &AppState, org: &str, host: &str) -> Result<(Option<KubeResource>, Vec<KubeResource>), ApiError> {
    let names = host_names(st, org, host).await?;
    let rows = inventory(st, org).await?;
    let node = rows.iter().find(|r| r.kind == Some(KubeKind::Nodes) && names.contains(&r.name)).cloned();
    // Pods name their node; the node found settles which of the host's names it goes by.
    let node_name = node.as_ref().map(|n| n.name.clone());
    let on_host = |n: &str| node_name.as_deref().map_or_else(|| names.iter().any(|x| x == n), |nn| nn == n);
    Ok((node, rows.iter().filter(|r| r.kind == Some(KubeKind::Pods) && r.node.as_deref().is_some_and(on_host)).cloned().collect()))
}

/// The names a host goes by: its own and, for a Datadog Agent host, its system host name, EC2 host name and host
/// aliases. On EKS the Agent's host is the instance id (`i-…`) while Kubernetes names the node `ip-….ec2.internal`.
async fn host_names(st: &AppState, org: &str, host: &str) -> Result<Vec<String>, ApiError> {
    let meta = sqlx::query_scalar::<_, Option<serde_json::Value>>("SELECT payload->'meta' FROM datadog_hosts WHERE org_id = $1 AND host = $2")
        .bind(org)
        .bind(host)
        .fetch_optional(&st.postgres)
        .await?
        .flatten();
    Ok(agent_host_names(host, meta.as_ref()))
}

/// [`host_names`] from the Agent's host metadata (`meta`).
fn agent_host_names(host: &str, meta: Option<&serde_json::Value>) -> Vec<String> {
    let mut names = vec![host.to_string()];
    if let Some(meta) = meta {
        let single = ["hostname", "ec2-hostname", "socket-hostname", "socket-fqdn"].into_iter().filter_map(|k| meta.get(k).and_then(serde_json::Value::as_str));
        let aliases = meta.get("host_aliases").and_then(serde_json::Value::as_array).into_iter().flatten().filter_map(serde_json::Value::as_str);
        for n in single.chain(aliases).map(str::trim).filter(|n| !n.is_empty()) {
            if !names.iter().any(|x| x == n) {
                names.push(n.to_string());
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    #[test]
    fn facet_keys_are_the_kinds_then_the_added_tags_seen_on_it() {
        let seen = vec!["app".to_string(), "team".to_string()];
        let keys = |extra: &[&str]| facet_keys(KubeKind::Pods, &extra.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &seen);
        let base = keys(&[]);
        assert_eq!(&base[..3], &["kube_cluster_name".to_string(), "kube_namespace".to_string(), "status".to_string()]);
        // Added keys come last, once, and only when the kind has the tag.
        let added = keys(&["team", "status", "missing", "team"]);
        assert_eq!(added.len(), base.len() + 1);
        assert_eq!(added.last().map(String::as_str), Some("team"));
    }

    use super::*;

    #[test]
    fn an_eks_hosts_instance_id_finds_its_node_by_the_agents_host_names() {
        let meta = serde_json::json!({"hostname": "ip-10-0-1-23.ec2.internal", "ec2-hostname": "ip-10-0-1-23.ec2.internal", "instance-id": "i-0a1b2c3d4e5f60001", "host_aliases": ["ip-10-0-1-23.ec2.internal-example-cluster", ""]});
        assert_eq!(agent_host_names("i-0a1b2c3d4e5f60001", Some(&meta)), ["i-0a1b2c3d4e5f60001", "ip-10-0-1-23.ec2.internal", "ip-10-0-1-23.ec2.internal-example-cluster"]);
        assert_eq!(agent_host_names("web-1", None), ["web-1"]);
    }

    #[test]
    fn agent_containers_enrich_pod_containers_and_add_the_others() {
        let pod_container = KubeResource {
            uid: "pod-1/app".into(),
            kind: Some(KubeKind::Containers),
            name: "app".into(),
            owner: Some(KubeObjectRef { kind: "Pod".into(), name: "order-7d9".into(), uid: "pod-1".into() }),
            tags: vec!["kube_container_name:app".into()],
            ..Default::default()
        };
        let agent = vec![
            AgentContainerRow { host: "i-0a1b2c3d4e5f60001".into(), id: "c1".into(), name: "k8s_app_order".into(), pod: "order-7d9".into(), kube_container: "app".into(), rss: 512.0, net_tx: 30.0, net_rx: 90.0, runtime: "containerd".into(), ..Default::default() },
            AgentContainerRow { host: "i-0a1b2c3d4e5f60002".into(), id: "c2".into(), name: "datadog-agent".into(), image: "registry.example.com/agent:7.58.0".into(), runtime: "docker".into(), state: "running".into(), started: "1700000000000".into(), cpu: 0.2, ..Default::default() },
        ];
        let rows = with_agent_containers(vec![pod_container], &agent, &HashMap::from([("i-0a1b2c3d4e5f60002".to_string(), 4)]));
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].net_sent, rows[0].net_received, rows[0].memory.as_ref().and_then(|m| m.usage)), (Some(30.0), Some(90.0), Some(512.0)));
        assert!(rows[0].tags.contains(&"container_id:c1".to_string()));
        let docker = &rows[1];
        assert_eq!((docker.name.as_str(), docker.status.as_str(), docker.created_at, docker.host_cpus), ("datadog-agent", "Running", Some(1_700_000_000_000), Some(4)));
        assert!(docker.tags.contains(&"short_image:agent".to_string()));
    }

    #[test]
    fn datadog_usage_without_a_cluster_matches_a_unique_pod() {
        let pods = [("prod", "shop", "web-1", "uid-a"), ("stage", "shop", "web-1", "uid-b"), ("prod", "shop", "api-1", "uid-c")];
        let index = PodIndex::new(pods.iter().copied());
        assert_eq!(index.uid("prod", "shop", "web-1"), Some("uid-a"));
        // No cluster on the metric (an Agent without a cluster name): only an unambiguous pod matches.
        assert_eq!(index.uid("", "shop", "api-1"), Some("uid-c"));
        assert_eq!(index.uid("", "shop", "web-1"), None);
        assert_eq!(index.uid("prod", "shop", "gone"), None);
    }

    #[test]
    fn datadog_hosts_map_to_their_kubernetes_node() {
        let nodes = HashMap::from([("aks-pool-1-vmss000003", "shop-prod"), ("worker-1", "prod")]);
        // The Agent names a Kubernetes host `<node>-<cluster>`.
        assert_eq!(node_of_host("aks-pool-1-vmss000003-shop-prod", "", &nodes), Some(("shop-prod", "aks-pool-1-vmss000003")));
        assert_eq!(node_of_host("aks-pool-1-vmss000003-shop-prod", "shop-prod", &nodes), Some(("shop-prod", "aks-pool-1-vmss000003")));
        assert_eq!(node_of_host("worker-1", "", &nodes), Some(("prod", "worker-1")));
        assert_eq!(node_of_host("laptop", "", &nodes), None);
    }

    #[test]
    fn a_nodes_usage_sums_its_containers() {
        let key = |n: &str| ("shop-prod".to_string(), n.to_string());
        let totals = node_totals([(key("n1"), (0.25, 100.0)), (key("n1"), (0.5, -1.0)), (key("n2"), (-1.0, 50.0))]);
        assert_eq!(totals[&key("n1")], (0.75, 100.0));
        // -1: not measured; a node with nothing measured stays unmeasured.
        assert_eq!(totals[&key("n2")], (-1.0, 50.0));
    }

    #[test]
    fn pod_tags_carry_phase_and_readiness() {
        let status = serde_json::json!({ "phase": "Running", "conditions": [{ "type": "PodScheduled", "status": "True" }, { "type": "Ready", "status": "False" }] });
        assert_eq!(pod_tags(&status), vec!["pod_phase:running", "kube_condition_ready:false"]);
        assert_eq!(pod_tags(&serde_json::json!({ "phase": "Pending" })), vec!["pod_phase:pending"]);
    }

    #[test]
    fn quantities() {
        assert_eq!(parse_quantity("100m"), Some(0.1));
        assert_eq!(parse_quantity("2"), Some(2.0));
        assert_eq!(parse_quantity("64Mi"), Some(64.0 * 1024.0 * 1024.0));
        assert_eq!(parse_quantity("1G"), Some(1e9));
        assert_eq!(parse_quantity("129e6"), Some(129e6));
        assert_eq!(parse_quantity("lots"), None);
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_time("2026-10-25T18:46:38Z"), Some(1_792_953_998_000));
        assert_eq!(parse_time("2026-10-25T18:46:38.123456Z"), Some(1_792_953_998_000));
        assert_eq!(parse_time("yesterday"), None);
    }

    #[test]
    fn images() {
        assert_eq!(image_parts("docker.io/library/busybox:1.36"), ("docker.io/library/busybox".into(), "busybox".into(), "1.36".into()));
        assert_eq!(image_parts("localhost:5000/shop/api"), ("localhost:5000/shop/api".into(), "api".into(), "latest".into()));
        assert_eq!(image_parts("nginx@sha256:abc"), ("nginx".into(), "nginx".into(), "latest".into()));
    }

    /// An object as its full body describes it (the explorer before the typed inventory).
    fn full_object(cluster: &str, seen: i64, body: &Value) -> KubeObject {
        let m = &body["metadata"];
        let refs = arr(m, &["ownerReferences"]);
        let owner = refs
            .iter()
            .find(|r| r.get("controller").and_then(Value::as_bool) == Some(true))
            .or(refs.first())
            .and_then(|r| Some(KubeObjectRef { kind: s(r, &["kind"])?.to_string(), name: s(r, &["name"])?.to_string(), uid: s(r, &["uid"]).unwrap_or_default().to_string() }));
        let mut annotations = map(m, &["annotations"]);
        annotations.remove("kubectl.kubernetes.io/last-applied-configuration");
        KubeObject {
            kind: KubeKind::from_api(s(body, &["kind"]).unwrap_or_default()).expect("known kind"),
            cluster: cluster.to_string(),
            seen,
            meta: ObjectMeta {
                uid: s(m, &["uid"]).unwrap_or_default().to_string(),
                name: s(m, &["name"]).unwrap_or_default().to_string(),
                namespace: s(m, &["namespace"]).map(str::to_string),
                created: ts(m, &["creationTimestamp"]),
                deleting: s(m, &["deletionTimestamp"]).is_some(),
                labels: map(m, &["labels"]),
                annotations,
                owner,
            },
            doc: body.clone(),
        }
    }

    /// Deployed objects carry their Argo CD source; `source:none` finds the others.
    #[test]
    fn deployed_objects_carry_their_argo_cd_source() {
        let dep = |name: &str, annotations: Value| {
            full_object("shop-prod", 1_000, &serde_json::json!({"kind": "Deployment", "metadata": {"uid": format!("uid-{name}"), "name": name, "namespace": "checkout", "annotations": annotations}, "spec": {"replicas": 1}}))
        };
        let mut inv = inventory_of(vec![dep("order-service", serde_json::json!({"argocd.argoproj.io/tracking-id": "order-service:apps/Deployment:checkout/order-service"})), dep("billing", serde_json::json!({}))]);
        inv.argo_apps = vec![super::super::provenance::ArgoApp {
            cluster: "shop-prod".into(),
            namespace: "argocd".into(),
            name: "order-service".into(),
            doc: serde_json::json!({"spec": {"source": {"repoURL": "https://github.com/example-org/k8s-apps.git", "path": "apps/order-service", "targetRevision": "main"}}}),
        }];
        let rows = build(&inv);
        let row = |name: &str| rows.iter().find(|r| r.name == name && r.kind == Some(KubeKind::Deployments)).unwrap();
        let p = row("order-service").provenance.clone().unwrap();
        assert_eq!((p.repo.as_deref(), p.path.as_deref()), (Some("github.com/example-org/k8s-apps"), Some("apps/order-service")));
        assert!(row("billing").provenance.is_none());
        assert!(row("billing").matches(&parse_query("source:none")));
        assert!(row("order-service").matches(&parse_query("source:argocd")));
        assert!(!row("order-service").matches(&parse_query("source:none")));
    }

    /// The Datadog Agent bundles an object's events in one event: a line per reason, with its count.
    #[test]
    fn datadog_kubernetes_events_become_one_event_per_reason() {
        let tags = "kube_cluster_name:shop-prod,kube_kind:Pod,kube_name:order-service-7d9f-x2k4p,kube_namespace:shop,source_component:kubelet";
        let body = "%%% \n2 **Pulled**: Container image \"order-service:1.4\" already present\n 1 **BackOff**: Back-off restarting failed container\n \n _Events emitted by the kubelet seen at 2026-12-09 07:54:24 +0000 UTC since 2026-12-08 14:08:49 +0000 UTC_ \n\n %%%";
        let got = datadog_events(1_000, "warning", tags, body);
        let ev = |reason: &str, message: &str, count| KubeEvent {
            timestamp: 1_000,
            event_type: "Warning".into(),
            reason: reason.into(),
            message: message.into(),
            object_kind: "Pod".into(),
            object_name: "order-service-7d9f-x2k4p".into(),
            count,
        };
        assert_eq!(got, vec![ev("Pulled", "Container image \"order-service:1.4\" already present", 2), ev("BackOff", "Back-off restarting failed container", 1)]);
        assert_eq!(datadog_events(1_000, "info", tags, body)[0].event_type, "Normal");
        assert!(datadog_events(1_000, "info", tags, "%%% \n no event lines \n %%%").is_empty());
    }

    /// The client takes every `?` of a query for a parameter: a `?` in the SQL itself (a regex's `(?:`) fails the
    /// query before it is sent. Against an address nothing listens on, the queries must fail on the connection.
    #[tokio::test]
    async fn the_event_queries_bind_every_parameter() {
        let ch = clickhouse::Client::default().with_url("http://127.0.0.1:1").with_setting("param_oc_org", "acme");
        let pod = ("Pod".to_string(), "shop".to_string(), "order-service-1".to_string());
        let keys = ["Pod/shop/order-service-1".to_string()];
        for objects in [Some(std::slice::from_ref(&pod)), None] {
            let err = object_events(&ch, "shop-prod", &["uid-1".to_string()], objects).await.unwrap_err();
            assert!(!matches!(err, clickhouse::error::Error::InvalidParams(_)), "{err}");
        }
        for keys in [Some(&keys[..]), None] {
            let err = datadog_event_rows(&ch, "shop-prod", keys).await.err().expect("nothing listens");
            assert!(!matches!(err, clickhouse::error::Error::InvalidParams(_)), "{err}");
        }
    }

    /// Clusters running the Datadog Agent send their events as Datadog events (`otel.otel_events`), not to
    /// `otel.k8s_events`: the panel shows those about the object in its cluster. Needs OC_TEST_CLICKHOUSE_URL.
    #[tokio::test]
    async fn the_panel_reads_the_datadog_agents_events_of_the_object() {
        let Some(live) = crate::test_support::live_clickhouse().await else { return };
        let org = format!("k8s-events-{}-{}", std::process::id(), now_ms());
        let insert = |cluster: &str, kind: &str, ns: &str, name: &str, reason: &str| {
            live.client
                .query(
                    "INSERT INTO otel.otel_events (Timestamp, Body, ResourceAttributes, LogAttributes) VALUES (now64(9), ?, map('oc.org_id', ?, 'k8s.cluster.name', ?), \
                     map('source_type_name', 'kubernetes', 'alert_type', 'warning', 'tags', ?))",
                )
                .bind(format!("%%% \n3 **{reason}**: {reason} happened\n %%%"))
                .bind(&org)
                .bind(cluster)
                .bind(format!("kube_cluster_name:{cluster},kube_kind:{kind},kube_name:{name},kube_namespace:{ns}"))
        };
        insert("shop-prod", "Pod", "shop", "order-service-1", "BackOff").execute().await.unwrap();
        insert("shop-prod", "Pod", "shop", "billing-1", "Pulled").execute().await.unwrap();
        insert("shop-staging", "Pod", "shop", "order-service-1", "Created").execute().await.unwrap();
        let ch = live.client.clone().with_setting("param_oc_org", &org);
        let pod = ("Pod".to_string(), "shop".to_string(), "order-service-1".to_string());
        let got = object_events(&ch, "shop-prod", &[], Some(&[pod])).await.unwrap();
        assert_eq!(got.iter().map(|e| (e.reason.as_str(), e.count)).collect::<Vec<_>>(), vec![("BackOff", 3)]);
        let cluster = object_events(&ch, "shop-prod", &[], None).await.unwrap();
        assert_eq!(cluster.len(), 2, "the cluster's own events, not the other cluster's");
    }

    fn inventory_of(objects: Vec<KubeObject>) -> Inventory {
        Inventory { objects, pod_usage: HashMap::new(), container_usage: HashMap::new(), node_usage: HashMap::new(), ecs: Vec::new(), processes: Vec::new(), agent_containers: Vec::new(), host_cpus: HashMap::new(), argo_apps: Vec::new() }
    }

    /// Objects written through the ingest path (otel_k8s_objects → k8s_inventory) build the same
    /// explorer rows as their full bodies did, and the typed pod columns agree with the rows.
    /// Runs against a ClickHouse server when OC_TEST_CLICKHOUSE_URL is set (migrations are applied).
    #[tokio::test]
    async fn the_typed_inventory_builds_the_rows_of_the_full_objects() {
        let Some(live) = crate::test_support::live_clickhouse().await else { return };
        let bodies: Vec<Value> = serde_json::from_str(include_str!("../../tests/fixtures/k8s_objects.json")).expect("fixture");
        let org = format!("k8s-parity-{}-{}", std::process::id(), now_ms());
        let admin = live.client.clone();
        admin
            .query("INSERT INTO otel.otel_k8s_objects (Timestamp, Body, ResourceAttributes) SELECT now64(9), arrayJoin(?), map('oc.org_id', ?, 'k8s.cluster.name', 'shop-prod', 'oc.signal', 'k8s.objects')")
            .bind(bodies.iter().map(Value::to_string).collect::<Vec<_>>())
            .bind(&org)
            .execute()
            .await
            .expect("insert objects");
        let ch = admin.clone().with_setting("param_oc_org", &org);

        let objects = load_objects(&ch, &[]).await.expect("load");
        assert_eq!(objects.len(), bodies.len(), "every fixture object is in the inventory");
        let seen: HashMap<String, i64> = objects.iter().map(|o| (o.meta.uid.clone(), o.seen)).collect();
        let expected: Vec<KubeObject> = bodies.iter().map(|b| full_object("shop-prod", seen[s(b, &["metadata", "uid"]).unwrap()], b)).collect();
        let rows = |objects: Vec<KubeObject>| -> BTreeMap<String, Value> { build(&inventory_of(objects)).into_iter().map(|r| (r.uid.clone(), serde_json::to_value(&r).unwrap())).collect() };
        let (got, want) = (rows(objects), rows(expected));
        assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>());
        for (uid, row) in &want {
            assert_eq!(&got[uid], row, "row {uid}");
        }

        // The pod columns SQL consumers read are the explorer's values.
        #[derive(clickhouse::Row, Deserialize)]
        struct PodCols {
            uid: String,
            ready: u16,
            containers: u16,
            restarts: u32,
            cpu_requests: Option<f64>,
            cpu_limits: Option<f64>,
            memory_requests: Option<f64>,
            memory_limits: Option<f64>,
            node: String,
            phase: String,
            owner: String,
        }
        let pods = ch
            .query(
                "SELECT Uid AS uid, ReadyContainers AS ready, Containers AS containers, Restarts AS restarts, CpuRequests AS cpu_requests, CpuLimits AS cpu_limits, \
                 MemoryRequests AS memory_requests, MemoryLimits AS memory_limits, Node AS node, Phase AS phase, OwnerName AS owner \
                 FROM otel.k8s_inventory FINAL WHERE OrgId = {oc_org:String} AND Kind = 'Pod'",
            )
            .fetch_all::<PodCols>()
            .await
            .expect("pod columns");
        assert_eq!(pods.len(), bodies.iter().filter(|b| b["kind"] == "Pod").count());
        for p in pods {
            let row = &want[&p.uid];
            assert_eq!(row["ready"], format!("{}/{}", p.ready, p.containers), "{}", p.uid);
            assert_eq!(row["restarts"], p.restarts, "{}", p.uid);
            assert_eq!((row["cpu"]["requests"].as_f64(), row["cpu"]["limits"].as_f64()), (p.cpu_requests, p.cpu_limits), "{}", p.uid);
            assert_eq!((row["memory"]["requests"].as_f64(), row["memory"]["limits"].as_f64()), (p.memory_requests, p.memory_limits), "{}", p.uid);
            assert_eq!(row["node"].as_str().unwrap_or_default(), p.node);
            assert_eq!(row["owner"]["name"].as_str().unwrap_or_default(), p.owner);
            assert!(row["tags"].as_array().unwrap().iter().any(|t| t == &format!("pod_phase:{}", p.phase.to_lowercase())), "{}", p.uid);
        }
    }

    /// `copies` × the fixture's objects, each copy in its own cluster with its own uids.
    fn fixture_inventory(copies: usize) -> Inventory {
        let text = include_str!("../../tests/fixtures/k8s_objects.json");
        let bodies: Vec<Value> = serde_json::from_str(text).expect("fixture");
        let uids: Vec<String> = bodies.iter().filter_map(|b| s(b, &["metadata", "uid"]).map(str::to_string)).collect();
        let mut objects = Vec::new();
        for copy in 0..copies {
            let mut text = text.to_string();
            for uid in &uids {
                text = text.replace(uid.as_str(), &format!("{uid}-{copy}"));
            }
            let bodies: Vec<Value> = serde_json::from_str(&text).expect("fixture copy");
            objects.extend(bodies.iter().map(|b| full_object(&format!("shop-prod-{copy}"), 1_792_953_998_000, b)));
        }
        inventory_of(objects)
    }

    /// One replica builds an org's inventory and stores it in the shared cache; another replica's
    /// in-process cache is filled from that copy (same rows, no second build) and serves it from
    /// memory until it expires. Other orgs build their own.
    #[tokio::test]
    async fn one_replica_builds_the_inventory_and_the_others_decode_its_copy() {
        let (backend, shared_a, shared_b) = crate::cache::testing::pair();
        let (local_a, local_b) = (crate::ttl_cache::TtlCache::new(INVENTORY_TTL), crate::ttl_cache::TtlCache::new(INVENTORY_TTL));
        let builds = std::sync::atomic::AtomicUsize::new(0);
        let build_of = |copies: usize| {
            let builds = &builds;
            move || async move {
                builds.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok::<_, ApiError>(build(&fixture_inventory(copies)))
            }
        };
        let rows_a = shared_inventory(&local_a, &shared_a, "acme", build_of(1)).await.unwrap();
        let rows_b = shared_inventory(&local_b, &shared_b, "acme", build_of(2)).await.unwrap();
        assert_eq!(builds.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(!rows_a.is_empty());
        assert_eq!(serde_json::to_value(&*rows_b).unwrap(), serde_json::to_value(&*rows_a).unwrap(), "B decodes A's rows");

        // B's next requests are answered from its memory, without Valkey.
        let ops = backend.ops.load(std::sync::atomic::Ordering::SeqCst);
        let again = shared_inventory(&local_b, &shared_b, "acme", build_of(2)).await.unwrap();
        assert!(Arc::ptr_eq(&again, &rows_b));
        assert_eq!(backend.ops.load(std::sync::atomic::Ordering::SeqCst), ops);

        let other = shared_inventory(&local_b, &shared_b, "globex", build_of(2)).await.unwrap();
        assert_eq!(builds.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(other.len() > rows_a.len());
    }

    /// A dev-sized inventory (~10k objects) stays far below the shared cache's value limit
    /// (`OC_CACHE_MAX_VALUE_BYTES`, 8 MiB) and decodes to the same rows.
    #[test]
    fn a_dev_sized_inventory_fits_in_the_shared_cache() {
        let inventory = fixture_inventory(137);
        assert!(inventory.objects.len() >= 10_000);
        let rows = build(&inventory);
        let started = std::time::Instant::now();
        let size = crate::cache::testing::stored_size(&rows);
        let encoded = started.elapsed();
        let started = std::time::Instant::now();
        let decoded: Vec<KubeResource> = crate::cache::testing::round_trip(&rows);
        let round_trip = started.elapsed();
        let json = serde_json::to_vec(&rows).unwrap().len();
        // The copies repeat each other, which zstd finds; without repeats an inventory compresses
        // like one copy does, so that ratio bounds the size of real objects.
        let one = build(&fixture_inventory(1));
        let ratio = crate::cache::testing::stored_size(&one) as f64 / serde_json::to_vec(&one).unwrap().len() as f64;
        let unrepeated = (json as f64 * ratio) as usize;
        eprintln!(
            "{} objects, {} rows: {json} bytes as JSON, {size} stored ({unrepeated} at one copy's ratio {ratio:.3}); encode {encoded:?}, encode + decode {round_trip:?}",
            inventory.objects.len(),
            rows.len()
        );
        assert!(size < 8 << 20, "{size} bytes");
        assert!(unrepeated < 8 << 20, "{unrepeated} bytes without repeats");
        assert_eq!(serde_json::to_value(&decoded).unwrap(), serde_json::to_value(&rows).unwrap());
    }

    fn pod(status: Value) -> Value {
        serde_json::json!({ "kind": "Pod", "metadata": { "name": "p", "uid": "u" }, "spec": { "containers": [{ "name": "c" }] }, "status": status })
    }

    #[test]
    fn pod_statuses_like_kubectl() {
        let crash = pod(serde_json::json!({ "phase": "Running", "containerStatuses": [{ "name": "c", "ready": false, "state": { "waiting": { "reason": "CrashLoopBackOff" } } }] }));
        assert_eq!(pod_status(&crash, false), ("CrashLoopBackOff".into(), KubeHealth::Error));
        let ok = pod(serde_json::json!({ "phase": "Running", "containerStatuses": [{ "name": "c", "ready": true, "state": { "running": {} } }] }));
        assert_eq!(pod_status(&ok, false), ("Running".into(), KubeHealth::Ok));
        let done = pod(serde_json::json!({ "phase": "Succeeded", "containerStatuses": [{ "name": "c", "ready": false, "state": { "terminated": { "reason": "Completed" } } }] }));
        assert_eq!(pod_status(&done, false), ("Completed".into(), KubeHealth::Info));
        let oom = pod(serde_json::json!({ "phase": "Running", "containerStatuses": [{ "name": "c", "ready": false, "state": { "terminated": { "reason": "OOMKilled" } } }] }));
        assert_eq!(pod_status(&oom, false), ("OOMKilled".into(), KubeHealth::Error));
    }
}
