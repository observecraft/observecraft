# Sending data to ObserveCraft

Everything goes to the **intake**, authenticated with an **ingest API key** (*Organization Settings → API Keys*,
`ocik_…`). The key decides the organization the data belongs to.

The examples use `https://intake.observecraft.example.com` (the Helm chart's `ingress.intake.host`; `http://localhost:4318`
with Docker Compose) and `ocik_…` for the key. Keep the key in a secret, not in config files.

## What the intake accepts

| Protocol | Endpoint | Signals | Key header |
|---|---|---|---|
| OTLP/HTTP (protobuf or JSON, gzip) | `POST /v1/traces`, `/v1/metrics`, `/v1/logs` (port 4318) | traces, metrics, logs | `Authorization: Bearer ocik_…` |
| OTLP/gRPC (gzip, zstd) | port 4317 (Helm: `ingress.intakeGrpc`) | traces, metrics, logs | `authorization: Bearer ocik_…` metadata |
| Datadog logs API | `POST /api/v2/logs` (JSON object, array or NDJSON, gzip / deflate / zstd) | logs | `DD-API-KEY: ocik_…` |
| Datadog metrics API | `POST /api/v2/series` (JSON or the Agent's protobuf), `POST /api/v1/series` (JSON), `POST /api/beta/sketches` (distributions) | metrics | `DD-API-KEY: ocik_…` |
| Datadog Agent APM | `POST /api/v0.2/traces` (the trace-agent's payloads, both formats), `/api/v0.2/stats` | traces | `DD-API-KEY: ocik_…` |
| Datadog Agent service checks, Kubernetes | `POST /api/v1/check_run`, `POST /api/v2/orchmanif` (Cluster Agent manifests) | service checks, Kubernetes objects | `DD-API-KEY: ocik_…` |
| Datadog Agent APM telemetry, `datadog-ci sarif upload` | `POST /api/v2/apmtelemetry`, `POST /api/v2/cicodescan` | Code Security: libraries services load, static scan findings | `DD-API-KEY: ocik_…` |
| Datadog Agent runtime security | `POST /api/v2/secruntime`, `/api/v2/secinfo` (logs payloads) | Workload Protection: events that matched an agent rule | `DD-API-KEY: ocik_…` |

Any of the three headers works on every endpoint: `Authorization: Bearer`, `OC-API-Key` or `DD-API-KEY`. As with
Datadog, the query parameters `?api_key=` and `?dd-api-key=` work too.

These are the protocols Datadog accepts. As with Datadog, there is no Elasticsearch, Splunk HEC or Prometheus
remote-write endpoint: those senders go through an agent that speaks one of the protocols above (see below).

Datadog data is stored under its own names, so existing Datadog dashboards, monitors and queries keep working.

- **Metric types:** `gauge` and `rate` become gauges, `count` a delta monotonic sum, and distributions (DDSketch) delta
  exponential histograms with percentiles.
- **Service checks** become the gauge `service_check.status` (0 OK, 1 WARNING, 2 CRITICAL, 3 UNKNOWN), tagged
  `check:<name>`.
- **Tags:**
  - the `host` becomes `host.name`, and the `service:` tag becomes `service.name`;
  - container and Kubernetes tags (`kube_namespace`, `pod_name`, `kube_deployment`, `container_id`, `env`, `version`,
    …) become the matching OpenTelemetry resource attributes, so the Kubernetes and host pages read them;
  - queries still use the Datadog names;
  - other `key:value` tags become attributes.
- **Spans** keep Datadog's resource as the span name. The operation name goes to `operation.name` and the span type
  to `span.type`.

## Choosing a sender

| You have | Use |
|---|---|
| Kubernetes | the **Datadog Agent** with Datadog's Helm chart or Operator; OpenTelemetry-only: the **observecraft-agent** chart (the official OpenTelemetry Collector as node and cluster agent) |
| Hosts / VMs | the **Datadog Agent**; OpenTelemetry-only: the OpenTelemetry Collector with `deploy/examples/otel-host/collector.yaml` |
| Applications | Datadog tracing libraries (dd-trace-*) and DogStatsD clients, unchanged, through the Datadog Agent; or OpenTelemetry SDKs (to a collector, or straight to the intake) |
| Fluent Bit, Fluentd, Vector, Logstash | their Datadog output (logs) |
| Filebeat | Filebeat → Vector (Beats protocol) → intake, or replace it with the Datadog Agent's log collection |
| Prometheus exporters | the Datadog Agent's OpenMetrics autodiscovery, or the OpenTelemetry Collector's (`prometheus.io/scrape: "true"`) |
| Syslog | the Datadog Agent's syslog log collection, or the OpenTelemetry Collector's `syslog` receiver |
| ECS / Fargate | FireLens (Fluent Bit) and ADOT, see `deploy/examples/ecs` |

## Datadog Agent, Helm chart and Operator

The Datadog Agent and Cluster Agent work unchanged. You change only where they send data and the key. Applications
keep Datadog's tracing libraries, profilers and DogStatsD clients as they are. What arrives, and where it shows:

| Data | Where |
|---|---|
| Metrics (including the checks from `integrations-core`), distributions | metrics, dashboards, monitors |
| Logs | log explorer |
| APM traces | APM |
| Continuous profiles | APM → Profiles (Explorer, Comparison, Insights) |
| Service checks | the `service_check.status` metric |
| Events (Agent, DogStatsD, events API) | Event Management → All Events |
| Host metadata (OS, hardware, agent version, cloud, host tags) | host list and host page |
| Live processes and containers | Processes explorer, the host page's and the Kubernetes side panel's Processes tabs; `process.*` and `container.*` metrics |
| Network connections and DNS (system-probe) | Cloud Network Monitoring (Analytics with its DNS view, Map) |
| Cluster Agent manifests, kubelet metrics | Kubernetes Explorer (tables, YAML, CPU and memory) |

**Kubernetes, with Datadog's Helm chart:** [`deploy/examples/datadog/values.yaml`](../deploy/examples/datadog/values.yaml)

```bash
kubectl -n datadog create secret generic datadog-secret --from-literal api-key=ocik_…
helm install datadog datadog/datadog -n datadog -f values.yaml --set datadog.clusterName=prod-eu
```

**Kubernetes, with the Datadog Operator:** [`deploy/examples/datadog/datadog-agent.yaml`](../deploy/examples/datadog/datadog-agent.yaml)
(a `DatadogAgent` resource).

**Hosts** (`datadog.yaml`):

```yaml
api_key: ocik_…
dd_url: https://intake.observecraft.example.com
apm_config:
  apm_dd_url: https://intake.observecraft.example.com
  profiling_dd_url: https://intake.observecraft.example.com/api/v2/profile
  telemetry: { enabled: false }
logs_enabled: true
logs_config:
  logs_dd_url: intake.observecraft.example.com:443
  force_use_http: true
  # logs_no_ssl: true   # only for a plain-HTTP intake
  auto_multi_line_detection: true   # stack traces as one log (see "Multi-line logs and stack traces")
process_config:
  process_dd_url: https://intake.observecraft.example.com
  process_collection: { enabled: true }
# Network monitoring (needs system-probe): network_config: { enabled: true }
# Not a Datadog site: anything left unconfigured has nowhere to send.
site: observecraft.invalid
remote_configuration: { enabled: false }
```

### Continuous Profiler

Turn profiling on in the Datadog tracing library as usual (for example `DD_PROFILING_ENABLED=true`). The library
uploads a profile every minute to the Agent, and the Agent forwards it to `profiling_dd_url` (set in the examples
above). Profiles are kept for 3 days (`OC_RETENTION_PROFILES_DAYS`, the chart's `retention.profilesDays`).

In APM → Profiles:
- **Explorer**: CPU (or any other sample type) over time per service, each service's share, and a service's flame
  graph merged over the time range, with its endpoints and its functions grouped by package. Profile List shows the
  individual uploads.
- **Comparison**: the same service over two time ranges (or two queries), flame graphs side by side with the
  differences coloured.
- **Insights**: patterns found in the profiles, such as CPU bursts, with a review status.

The Thread Timeline and Call Graph views aren't available yet. Go services send separate CPU and heap files; their
sample types (`cpu`, `inuse_space`, …) are shown under Datadog's names (CPU Time, Heap Live Size, …).

### Code Security

Code Security (Security → Code Security) reads what Datadog's tools already send:

- **Libraries services load** (runtime SCA): the tracers report the libraries they load in their instrumentation
  telemetry, which the Agent forwards to `DD_APM_TELEMETRY_DD_URL` (set in the examples above).
- **Runtime code vulnerabilities** (IAST): set `DD_IAST_ENABLED=true` on a service; the tracer reports the
  vulnerabilities it detects on the spans of the requests that exercise them.
- **Libraries repositories declare, and static findings**: from CI, `datadog-ci sbom upload <CycloneDX file>` (needs
  an application key, `DD_APP_KEY`) and `datadog-ci sarif upload <SARIF report>` (any analyzer: code, secrets, IaC).
  datadog-ci derives its URLs from `DD_SITE`: SBOMs go to `https://<DD_SITE>/` (route it to the API server) and SARIF
  reports to `https://cicodescan-intake.<DD_SITE>/` (route it to the intake). A `DD_SITE` of two labels gets `app.`
  prepended. Scans of pull requests are listed under PR Security and don't change the branch's findings.

Libraries are matched against the [OSV.dev](https://osv.dev) advisories of the packages in use: the server looks the
package names up in `OC_OSV_URL` (`https://api.osv.dev`; `off` for instances without internet access).

### SBOMs for Cloud Security

The Datadog Agent scans hosts and container images and sends their software bills of materials to `/api/v2/sbom`:
set `DD_SBOM_ENABLED`, `DD_SBOM_HOST_ENABLED` and `DD_SBOM_CONTAINER_IMAGE_ENABLED` to `true` and `DD_SBOM_DD_URL`
to the intake (the examples in `deploy/examples/datadog` do). Their packages are matched against the same OSV.dev
advisories as Code Security's libraries; Kubernetes objects sent by the orchestrator explorer are checked for
misconfigurations.

### Workload Protection

The Agent's runtime security module (system-probe and security-agent) watches processes, files, network and kernel
activity on hosts and containers and sends the events that match an agent rule, as logs on its own track
(`/api/v2/secruntime`, `source:runtime-security-agent`). Enable it with `datadog.securityAgent.runtime.enabled`
(Helm) or `features.cws.enabled` (Operator) and point `DD_RUNTIME_SECURITY_CONFIG_ENDPOINTS_LOGS_DD_URL` (host:port)
at the intake, with `DD_RUNTIME_SECURITY_CONFIG_ENDPOINTS_LOGS_NO_SSL=true` over plain HTTP; the examples in
`deploy/examples/datadog` do. The Agent's inventory (`/api/v1/metadata`) tells which hosts run it.

Agents normally receive their agent rules through Remote Configuration, which ObserveCraft doesn't serve yet: download
the enabled policies (Workload Protection → Policies, or `GET /api/v2/remote_config/products/cws/policy/download`,
a zip of policy files) and mount them in the security agent's `runtime_security_config.policies.dir`
(`/etc/datadog-agent/runtime-security.d`), for example from a ConfigMap. Agents also load their bundled default policy.
Policies and agent rules are managed with the Terraform provider's `datadog_csm_threats_policy` and
`datadog_csm_threats_agent_rule`.

### AI Guard

The tracers' AI Guard SDKs (dd-trace-py, -js, -java, -rb, …) ask the API, not the intake, whether each step of an LLM
conversation is safe: `POST <DD_AI_GUARD_ENDPOINT>/evaluate` with `DD-API-KEY` (an ingest key) and `DD-APPLICATION-KEY`
(an application key). Point them at the API server:

```bash
DD_AI_GUARD_ENABLED=true
DD_AI_GUARD_ENDPOINT=https://observecraft.example.com/api/v2/ai-guard
DD_API_KEY=<ingest key>
DD_APP_KEY=<application key>
```

The answer is the recommended action (`ALLOW`, `DENY`, `ABORT`), the attack categories with their confidence and the
sensitive data found; the SDK blocks only for services in blocking mode (Security → AI Guard → Settings). Every
evaluation is stored for AI Guard's Investigate, Discover and Signals pages, and the SDK's own `ai_guard` spans reach
APM as usual (they add the client IP and user to an evaluation). Discover also lists the AI services and model
providers found in LLM spans.

### Security logs for Cloud SIEM

Cloud SIEM's detection rules read your logs as they arrive, by `source`: send CloudTrail with the Datadog Forwarder
(`source:cloudtrail`), the Okta system log (`source:okta`), the GitHub audit log (`source:github`), the Kubernetes API
server's audit log through the Datadog Agent (`source:kubernetes.audit`), nginx access logs (`source:nginx`), and so on;
Security → Cloud SIEM → Content Packs lists the sources, their rules and whether their logs arrive. The research feed
reads CISA's Known Exploited Vulnerabilities catalog from `OC_KEV_URL` (`off` for instances without internet access).

**What isn't supported yet:**
- Some payloads are acknowledged so the Agent doesn't keep retrying them, but they aren't stored: the orchestrator's
  summaries (`/api/v2/orch`).
- Cloud Network Monitoring tags both ends of a connection with what the Agent sends (the container's tags, the
  host's tags, the remote service's tags for same-host traffic), then the Kubernetes inventory, the hosts' Datadog
  metadata, the other Agents' reports and the hosts' DNS lookups (`domain`). DNS monitoring (requests, response time, timeouts,
  SERVFAIL, NXDOMAIN per domain and query type) needs Agent 7.33+. Network paths aren't available yet.
- Not available yet: Cloud Security, the live debugger, data streams and remote configuration.
- The examples set `site` to a domain that isn't Datadog's, `observecraft.invalid`. They also turn off products that
  would send to Datadog's own intakes, so nothing the Agent collects goes to Datadog.
- Not available yet: the security products other than Code Security (Cloud SIEM, Cloud Security, App and API Protection).
- Run either the Datadog Agent or the `observecraft-agent` chart's node agent on a node, not both. Both listen on
  8125 and 8126. If you need both, set `node.hostPorts=false` on `observecraft-agent`.

## OpenTelemetry

SDKs (directly to the intake, or to a collector without the key):

```bash
export OTEL_EXPORTER_OTLP_ENDPOINT=https://intake.observecraft.example.com
export OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf
export OTEL_EXPORTER_OTLP_HEADERS="authorization=Bearer ocik_…"
export OTEL_SERVICE_NAME=order-service
export OTEL_RESOURCE_ATTRIBUTES=deployment.environment=prod,service.version=1.4.2
```

Collector:

```yaml
exporters:
  otlphttp/observecraft:
    endpoint: https://intake.observecraft.example.com
    headers: { authorization: "Bearer ${env:OBSERVECRAFT_API_KEY}" }
    compression: gzip
  # or gRPC
  otlp/observecraft:
    endpoint: otlp.observecraft.example.com:443
    headers: { authorization: "Bearer ${env:OBSERVECRAFT_API_KEY}" }
```

## OpenTelemetry Collector (`observecraft-agent` chart)

For clusters and hosts that don't run the Datadog Agent. The chart runs the official
`otel/opentelemetry-collector-contrib` image, configured as a node agent and a cluster agent. It accepts OTLP, and
also Datadog tracers (8126) and DogStatsD (8125).

**Kubernetes:**

```bash
kubectl create namespace observecraft
kubectl -n observecraft create secret generic observecraft-agent --from-literal=api-key=ocik_…
helm install observecraft-agent oci://ghcr.io/observecraft/charts/observecraft-agent -n observecraft \
  --set endpoint=https://intake.observecraft.example.com --set clusterName=prod-eu \
  --set existingSecret=observecraft-agent
```

The chart installs:

- a **DaemonSet** collecting container logs, kubelet pod and container metrics, and host metrics. It also exposes
  OTLP (4317/4318), dd-trace (8126) and DogStatsD (8125/udp) on each node's IP and through a node-local Service, and
  scrapes annotated Prometheus endpoints. Log read positions and the export queue are kept on the node, so restarts
  neither lose nor resend data.
- a **Deployment** for the cluster: cluster state metrics, the object snapshots behind the Kubernetes Explorer, and
  events.

Applications send to the collector on their node:

```yaml
env:
  - name: HOST_IP
    valueFrom: { fieldRef: { fieldPath: status.hostIP } }
  - name: OTEL_EXPORTER_OTLP_ENDPOINT   # OpenTelemetry SDKs
    value: http://$(HOST_IP):4318
  - name: DD_AGENT_HOST                 # Datadog tracers and DogStatsD
    value: $(HOST_IP)
```

Pod labels `tags.datadoghq.com/service|env|version` (or `OTEL_SERVICE_NAME` / `OTEL_RESOURCE_ATTRIBUTES`) set
service, env and version the same way Datadog's unified service tagging does.

**Hosts:** [`deploy/examples/otel-host/collector.yaml`](../deploy/examples/otel-host/collector.yaml) covers host
metrics, `/var/log/*.log`, OTLP, dd-trace and DogStatsD. Its header has the `docker run` line. Add receivers to it as
you need them, for example syslog:

```yaml
receivers:
  syslog:
    udp: { listen_address: 0.0.0.0:514 }
    protocol: rfc5424
```

## Fluent Bit

The `datadog` output (Datadog's logs API):

```ini
[OUTPUT]
    Name        datadog
    Match       *
    Host        intake.observecraft.example.com
    TLS         on
    compress    gzip
    apikey      ${OBSERVECRAFT_API_KEY}
    dd_service  storefront-api
    dd_source   nginx
    dd_tags     env:prod,team:web
```

## Fluentd

[fluent-plugin-datadog](https://github.com/DataDog/fluent-plugin-datadog):

```xml
<match **>
  @type datadog
  api_key "#{ENV['OBSERVECRAFT_API_KEY']}"
  host intake.observecraft.example.com
  port 443
  use_ssl true
  use_http true
  use_compression true
  dd_source app
</match>
```

## Vector

```yaml
sinks:
  observecraft_logs:
    type: datadog_logs
    inputs: [my_logs]
    endpoint: https://intake.observecraft.example.com
    default_api_key: "${OBSERVECRAFT_API_KEY}"
    compression: gzip
  observecraft_metrics:
    type: datadog_metrics
    inputs: [my_metrics]
    endpoint: https://intake.observecraft.example.com
    default_api_key: "${OBSERVECRAFT_API_KEY}"
```

Vector's distribution metrics go to `/api/beta/sketches` and are stored as exponential histograms.

## Logstash

```ruby
output {
  http {
    url => "https://intake.observecraft.example.com/api/v2/logs"
    http_method => "post"
    format => "json_batch"
    http_compression => true
    headers => { "Authorization" => "Bearer ${OBSERVECRAFT_API_KEY}" }
  }
}
```

## Filebeat

Filebeat can only send to Elasticsearch, Logstash, Kafka or Redis. Datadog doesn't accept Filebeat either; the
options are the same:

1. **Replace Filebeat** with the Datadog Agent's log collection, the OpenTelemetry Collector (`filelog` receiver),
   Fluent Bit or Vector. This is the long-term choice.
2. **Keep Filebeat** and put a small Vector in front of the intake. It receives the Beats (Lumberjack) protocol on
   5044, so Filebeat only changes its output:

   ```yaml
   # filebeat.yml
   output.logstash:
     hosts: ["vector-gateway:5044"]
   ```

   ```yaml
   # vector.yaml
   sources:
     beats:
       type: logstash
       address: 0.0.0.0:5044
   transforms:
     ecs:
       type: remap
       inputs: [beats]
       source: |
         # Filebeat's ECS objects → the reserved attributes ObserveCraft reads.
         if is_object(.host) { .host = .host.name }
         if is_object(.service) { .service = .service.name }
         .ddsource = .input.type
         if .ddsource == null { .ddsource = "filebeat" }
   sinks:
     observecraft:
       type: datadog_logs
       inputs: [ecs]
       endpoint: https://intake.observecraft.example.com
       default_api_key: "${OBSERVECRAFT_API_KEY}"
       compression: gzip
   ```

   The same works with an existing Logstash: `beats` input → `http` output, as above.

## Prometheus

- **Kubernetes:**
  - With the Datadog Agent, use its OpenMetrics autodiscovery (pod annotations `ad.datadoghq.com/…`).
  - With the `observecraft-agent` chart, annotate pods with `prometheus.io/scrape: "true"` (plus `prometheus.io/port`
    and `prometheus.io/path`). The collector on the pod's node scrapes them.
- **Elsewhere:** a Collector with the `prometheus` receiver and the `otlphttp/observecraft` exporter.

Prometheus `remote_write` isn't accepted, the same as Datadog.

## CI/CD pipelines

Software Delivery (pipelines explorer, flaky tests, DORA) reads pipeline runs as OpenTelemetry traces: any trace
whose resource has `cicd.pipeline.name` is stored as CI data (`otel.otel_ci_traces`, 30 days) instead of APM.
*Software Delivery → Settings → Add a repository* lists the attributes the pages read.

### GitLab CI (pulled through GitLab's API)

For GitLab.com and self-managed GitLab, ObserveCraft fetches the pipelines itself: GitLab never connects to
ObserveCraft, so this works when ObserveCraft has no public ingress (the server only needs outbound HTTPS to GitLab).

1. Create a personal, group or project access token with the **`read_api`** scope (a group access token on the group
   you follow is the usual choice; a project token only sees its project).
2. In *Software Delivery → Settings → Add a repository*, choose **GitLab CI**, GitLab.com or self-managed (with its
   URL), enter the token and the group to follow (with or without its subgroups) and/or project paths. **Test
   connection** shows the token's user, its scopes and the projects found. Organization admins only. To follow a
   whole self-managed instance, tick **Every project the token can see** and use the token of an auditor (GitLab
   EE: read-only access to every project) or an administrator: the projects active in the last 30 days are
   followed (at most 500), and the hourly discovery adds those that become active.
3. Save. Within a minute the server lists the projects, reads the last 7 days of finished pipelines, then polls each
   project every minute.

How it works:

- Each finished pipeline (success, failed, canceled, skipped) becomes one trace: the pipeline is the root span
  (`cicd.pipeline.result`), each job that ran a child span (`cicd.pipeline.task.name`, `ci.stage.name`, result,
  runner, `ci.job.allow_failure`, the failure reason as `error.type`). The repository is the project's path, the
  pipeline name GitLab's pipeline name or else the project's path; the commit's author, title and time come from
  GitLab (`vcs.revision.committed_at` gives DORA's lead time). Jobs that deployed to an environment (GitLab
  deployments) carry `deployment.environment.name` and `deployment.service.name` (the project's name), so a
  `production` environment feeds the DORA metrics.
- Trace and span ids are derived from the project, pipeline and job ids, and exported pipelines are remembered: a
  pipeline is sent once. Retrying a job after its pipeline finished doesn't send the pipeline again.
- The traces go through Kafka (`oc.otlp-json.traces`, with the organization's headers) like everything the intake
  accepts, so `OC_KAFKA_BROKERS` must be set on the server.
- Limits: at most 100 GitLab requests per project and minute, 500 projects per connection; HTTP 429 from GitLab
  backs the project off (1 minute, doubling). Errors (a refused token, a missing group) are shown in the setup's
  last step, never with the token.
- The token is stored encrypted. Requests go through the same SSRF guard as the Developer Portal's connectors: an
  instance on a private address needs `OC_PORTAL_ALLOW_PRIVATE=true` on the server.
- Not imported yet: test reports (flaky tests need test case spans) and job logs.

## authentik events (pulled through authentik's API)

The authentik integration (*Integrations → authentik*) reads an authentik instance's event log and stores each event
as a log, so logins, failed logins, application authorizations, access requests, users, groups and policies changed
and the instance's errors can be searched, charted and alerted on. As with GitLab CI, authentik never connects to
ObserveCraft: the server only needs outbound HTTPS to the instance.

1. In authentik, create a service account, give it a role with the **`authentik_events.view_event`** permission and
   create an API token (intent *API*) for it.
2. In *Integrations → authentik*, enter the instance's URL and the token. **Test connection** shows the token's user
   and how many events it can read. Organization admins only.
3. Save. Within a minute the server reads the last 24 hours of events, then new ones every minute.

How it works:

- Each event is a log with `source:authentik`, `service:authentik`, the instance's host name as `host` and the
  event's time. The action is `@evt.name` (`login`, `login_failed`, `authorize_application`, `access_request_*`,
  `model_created`, …) and `@evt.outcome`; the user is `@usr.*`, the client `@network.client.ip` with its geoip and
  ASN, the request `@http.*`; the rest of authentik's fields are under `@authentik.*`. Failures and exceptions are
  errors, denied access requests and impersonation warnings.
- authentik's events API has no time filter, so each poll reads pages newest first down to a minute before the
  previous poll's newest event. Log ids are derived from the event ids, so an event read twice is stored once. At
  most 2,000 events per minute are read; past that the poll warns that older events were skipped.
- The logs go through Kafka (`oc.logs.json`, with the organization's headers), so `OC_KAFKA_BROKERS` must be set on
  the server, and through the organization's log pipelines and indexes like any other log.
- The token is stored encrypted and requests go through the Developer Portal connectors' SSRF guard: an instance on
  a private address needs `OC_PORTAL_ALLOW_PRIVATE=true` on the server.

## NetBird peers and audit events (pulled through NetBird's management API)

The NetBird integration (*Integrations → NetBird*) reads a NetBird account's management API, from NetBird Cloud or a
self-hosted management server. Datadog has no NetBird integration, and NetBird's own event streaming exists only in
NetBird Cloud, so ObserveCraft polls the API itself:

- the **audit log** becomes logs: peers added, removed, approved or expired, policies, routes, networks, nameservers
  and DNS changed, setup keys created, revoked or overused, users invited, blocked or logged in;
- every **peer** becomes `netbird.peer.*` gauges: connected, seconds since last seen, login expired, waiting for
  approval, SSH server enabled, reachable peers, plus `netbird.peer.count` (1 per peer, summed for totals);
- the **NetBird Overview** dashboard charts both. It's listed in Dashboards once NetBird is connected.

NetBird never connects to ObserveCraft: the server only needs outbound HTTPS to the management API.

1. In NetBird, create a service user (*Team → Service Users*) with the **Auditor** role (or Admin) and create a
   personal access token for it. Regular users can't read the audit log.
2. In *Integrations → NetBird*, enter the management URL (`https://api.netbird.io` for NetBird Cloud, the server's
   URL when self-hosted) and the token. **Test connection** shows the token's user and role and how many peers and
   events it can read. Organization admins only.
3. Save. Within a minute the server reads the last 24 hours of audit events and the peers, then both every minute.

How it works:

- Each audit event is a log with `source:netbird`, `service:netbird`, the management server's host name as `host`
  and the event's time. NetBird's activity code is `@evt.name` (`peer.user.add`, `policy.update`,
  `setupkey.overuse`, …), its first segment `@netbird.category`; the initiator is `@usr.*`; what it touched is
  `@netbird.target` / `@netbird.target_id`, the rest of its metadata `@netbird.meta`. Overused setup keys are
  errors; blocked users, expired logins and revoked keys warnings.
- NetBird answers its newest 10,000 audit events in one list with no time filter, so each poll keeps those since a
  minute before the previous poll's newest one. Log ids are derived from the event ids, so an event read twice is
  stored once. When all 10,000 are newer than that, the poll warns that older ones were skipped.
- Peer metrics are tagged `netbird_instance`, `peer`, `peer_id`, `os`, `netbird_version`, `country_code` and `city`.
  Peers aren't hosts: they don't appear in the infrastructure list.
- Logs go through Kafka (`oc.logs.json`) and metrics through `oc.otlp-json.metrics`, with the organization's headers,
  so `OC_KAFKA_BROKERS` must be set on the server. The token is stored encrypted, and requests go through the
  Developer Portal connectors' SSRF guard: a management server on a private address needs
  `OC_PORTAL_ALLOW_PRIVATE=true` on the server.

## FleetDM hosts, policies and activities (pulled through Fleet's API)

The FleetDM integration (*Integrations → FleetDM*) reads a Fleet server's REST API (`/api/v1/fleet`), self-hosted or
Fleet's cloud. Datadog has no Fleet integration, so ObserveCraft polls the API itself:

- the **activity feed** becomes logs: logins and failed logins, policies and saved queries created, edited or deleted,
  live queries, scripts run, software installed or uninstalled, hosts locked, unlocked or wiped, disk encryption keys
  read, MDM enrollments, users, roles and teams changed;
- every **host** becomes `fleetdm.host.*` gauges: online / offline / missing, seconds since last seen, uptime, memory,
  disk space, failing policies, critical vulnerabilities (Fleet Premium), issues, MDM enrollment and disk encryption,
  plus `fleetdm.host.count` (1 per host, summed for totals by OS version, osquery version, team, …);
- Fleet's **host counts** become `fleetdm.hosts.*` (total, online, offline, mia, new, missing 30 days, low disk space,
  by platform), and each **global policy** `fleetdm.policy.passing_hosts` / `.failing_hosts`;
- the **FleetDM Overview** dashboard charts them. It's listed in Dashboards once Fleet is connected.

Fleet never connects to ObserveCraft: the server only needs outbound HTTPS to the Fleet server.

1. In Fleet, create an API-only user with the global **Observer** role and copy its token:
   `fleetctl user create --name ObserveCraft --email observecraft@example.com --api-only --global-role observer`.
2. In *Integrations → FleetDM*, enter the Fleet URL and the token. **Test connection** shows the token's user and
   role and how many hosts Fleet has, and checks it can read the activities. Organization admins only.
3. Save. Within a minute the server reads the last 24 hours of activities and the hosts and policies, then both every
   minute. A Fleet too old to filter activities by date (`start_created_at`) is read newest first instead; a backlog
   of more than 2,000 activities a minute then keeps the newest and says so on the page.

How it works:

- Each activity is a log with `source:fleetdm`, `service:fleetdm`, the Fleet server's host name as `host` and the
  activity's time. Fleet's activity type is `@evt.name` (`created_policy`, `ran_script`, `user_failed_login`, …), the
  actor `@usr.*`, a login's address `@network.client.ip`, the host acted on `@fleetdm.host_id` /
  `@fleetdm.host_display_name`, and Fleet's details `@fleetdm.details`. Failed logins and failed installs are errors;
  hosts locked or wiped, encryption keys read and deletions are warnings.
- Each poll reads pages of activities newest first down to a minute before the previous poll's newest one. Log ids are
  derived from the server and the activity id, so an activity read twice is stored once.
- Host metrics are tagged `fleet_instance`, `fleet_host`, `fleet_host_id`, `platform`, `os_version`,
  `osquery_version`, `team` and `hardware_model`. Fleet's hosts aren't infrastructure hosts: they don't appear in the
  host list. Up to 10,000 hosts are read per poll (the poll warns past that; the host counts include every host).
  Team policies aren't read; their failures still count in each host's `fleetdm.host.failing_policies`.
- Logs go through Kafka (`oc.logs.json`) and metrics through `oc.otlp-json.metrics`, with the organization's headers,
  so `OC_KAFKA_BROKERS` must be set on the server. The token is stored encrypted, and requests go through the
  Developer Portal connectors' SSRF guard: a Fleet server on a private address needs `OC_PORTAL_ALLOW_PRIVATE=true`
  on the server.

## Multi-line logs and stack traces

An application writing to stdout or a file emits a stack trace as many lines, and a collector reading line by line
sends each as its own log. Only the collector can join them: it reads a container's lines in order, while the server
receives them mixed with every other pod's. The best fix is in the application: log JSON (Logback's or Log4j2's JSON
layout, `python-json-logger`, pino, zap, …) with the stack trace in one field, ideally Datadog's `error.stack`,
`error.kind` and `error.message`. Otherwise, join the lines where they are collected:

| Sender | Setting |
|---|---|
| `observecraft-agent` chart | On by default (`node.logs.multiline`): a line matching `continuationPattern` (indented frames, `Caused by:`, `... N more`, an exception's `SomeError: …` line) joins the line before it from the same container; a line starting at column 0 otherwise starts a new log. |
| Datadog Agent | `DD_LOGS_CONFIG_AUTO_MULTI_LINE_DETECTION=true` (in the examples and the generated install), or per container a rule on the pod: `ad.datadoghq.com/<container>.logs: '[{"source":"java","log_processing_rules":[{"type":"multi_line","name":"new_log","pattern":"\\d{4}-\\d{2}-\\d{2}"}]}]'` (the pattern matches the line that starts a log). |
| OpenTelemetry Collector | The `filelog` receiver's `recombine` operator, as the chart configures it (`deploy/helm/observecraft-agent/templates/_node-config.tpl`). |
| Fluent Bit | `multiline.parser docker, cri, java, python, go` on the `tail` input. |
| Vector | The `reduce` transform, or `multiline` on the `file` source. |

The server then reads a joined stack trace (`server/crates/oc-api/src/log_stack.rs`): a multi-line message with stack
frames (Java, Kotlin, .NET, Python, Node.js, Go, Ruby) gets `error.stack`, `error.kind` and `error.message` unless the
log already has them, so the log shows its error in the side panel and Error Tracking groups it into an issue.
Integration pipelines (Tomcat, Kafka, Gunicorn, …) set the same attributes for their own formats.

## Limits and errors

- Each organization is rate limited (Helm: `intake.orgRequestsPerSecond`, `intake.orgMegabytesPerSecond`). Over the
  limit the intake answers `429` with `Retry-After` (gRPC: `UNAVAILABLE`); every sender above retries.
- A missing, invalid or revoked key gets `401` (Datadog's `/api/v1/validate`: `403`).
- Request bodies are limited to `intake.maxBodyMegabytes` (16 MB by default).
