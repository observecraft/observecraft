-- Two small tables for lists that pages read often, instead of the rows they come from.
--
-- metrics_tag_keys: the label keys of every metric (Scope as in metrics_tags, 0010_metric_tags.sql), for the metric
-- catalog: one row per metric and key, where metrics_tags has one per series and label.
--
-- service_versions: the versions of every service, by hour (their first and last span and how many), from entry spans
-- (SpanKind Server / Consumer): last deployments, version changes, scorecards and the lists of services and environments
-- read these.

CREATE TABLE IF NOT EXISTS otel.metrics_tag_keys${LOCAL} ${ON_CLUSTER}
(
    `OrgId` LowCardinality(String),
    `MetricName` LowCardinality(String),
    `MetricType` Enum8('gauge' = 1, 'sum' = 2, 'histogram' = 3, 'exponential_histogram' = 4, 'summary' = 5),
    `Key` LowCardinality(String),
    `Scope` UInt8,
    `LastSeen` DateTime CODEC(Delta, ZSTD(1)),
    `RetentionDays` UInt16
)
ENGINE = ${REPLICATED}ReplacingMergeTree(LastSeen)
PARTITION BY (toYYYYMM(LastSeen), RetentionDays)
ORDER BY (OrgId, MetricName, MetricType, Key, Scope)
TTL LastSeen + toIntervalDay(if(RetentionDays = 0, 395, RetentionDays))
SETTINGS index_granularity = 8192, ttl_only_drop_parts = 1;
${DISTRIBUTED otel.metrics_tag_keys cityHash64(OrgId, MetricName)};

-- Into the Distributed table in a cluster: keys are sharded by metric, not by series.
CREATE MATERIALIZED VIEW IF NOT EXISTS otel.metrics_tag_keys_mv ${ON_CLUSTER} TO otel.metrics_tag_keys AS
SELECT OrgId, MetricName, MetricType, Key, Scope, max(LastSeen) AS LastSeen, max(RetentionDays) AS RetentionDays
FROM otel.metrics_tags${LOCAL}
GROUP BY OrgId, MetricName, MetricType, Key, Scope;

-- The catalog covers the last day; two are filled in.
INSERT INTO otel.metrics_tag_keys (OrgId, MetricName, MetricType, Key, Scope, LastSeen, RetentionDays)
SELECT OrgId, MetricName, MetricType, Key, Scope, max(LastSeen) AS LastSeen, max(RetentionDays) AS RetentionDays
FROM otel.metrics_tags
WHERE metrics_tags.LastSeen >= now() - INTERVAL 2 DAY
GROUP BY OrgId, MetricName, MetricType, Key, Scope;

CREATE TABLE IF NOT EXISTS otel.service_versions${LOCAL} ${ON_CLUSTER}
(
    `OrgId` LowCardinality(String),
    `Hour` DateTime('UTC') CODEC(Delta, ZSTD(1)),
    `ServiceName` LowCardinality(String),
    `Env` LowCardinality(String),
    `Version` String CODEC(ZSTD(1)),
    `Language` LowCardinality(String),
    `RetentionDays` UInt16,
    `FirstSeen` SimpleAggregateFunction(min, DateTime64(9)),
    `LastSeen` SimpleAggregateFunction(max, DateTime64(9)),
    `Spans` SimpleAggregateFunction(sum, UInt64),
    -- Spans with an App & API Protection attribute: services without any need no look at their spans.
    `Appsec` SimpleAggregateFunction(sum, UInt64)
)
ENGINE = ${REPLICATED}AggregatingMergeTree
PARTITION BY (toYYYYMM(Hour), RetentionDays)
ORDER BY (OrgId, Hour, ServiceName, Env, Version, Language)
TTL Hour + toIntervalDay(if(RetentionDays = 0, 15, RetentionDays));
${DISTRIBUTED otel.service_versions cityHash64(OrgId, ServiceName)};

CREATE MATERIALIZED VIEW IF NOT EXISTS otel.service_versions_mv ${ON_CLUSTER} TO otel.service_versions AS
SELECT OrgId, toStartOfHour(Timestamp, 'UTC') AS Hour, ServiceName, ResourceAttributes['deployment.environment'] AS Env,
       ResourceAttributes['service.version'] AS Version, ResourceAttributes['telemetry.sdk.language'] AS Language, RetentionDays,
       min(Timestamp) AS FirstSeen, max(Timestamp) AS LastSeen, count() AS Spans,
       countIf(arrayExists(k -> startsWith(k, '_dd.appsec') OR startsWith(k, 'appsec.'), mapKeys(SpanAttributes))) AS Appsec
FROM otel.otel_traces${LOCAL}
WHERE SpanKind IN ('Server', 'Consumer')
GROUP BY OrgId, Hour, ServiceName, Env, Version, Language, RetentionDays;

-- The spans already stored. Those written since the view exists may count twice in Spans and Appsec, never in the times.
INSERT INTO otel.service_versions (OrgId, Hour, ServiceName, Env, Version, Language, RetentionDays, FirstSeen, LastSeen, Spans, Appsec)
SELECT OrgId, toStartOfHour(Timestamp, 'UTC') AS Hour, ServiceName, ResourceAttributes['deployment.environment'] AS Env,
       ResourceAttributes['service.version'] AS Version, ResourceAttributes['telemetry.sdk.language'] AS Language, RetentionDays,
       min(Timestamp) AS FirstSeen, max(Timestamp) AS LastSeen, count() AS Spans,
       countIf(arrayExists(k -> startsWith(k, '_dd.appsec') OR startsWith(k, 'appsec.'), mapKeys(SpanAttributes))) AS Appsec
FROM otel.otel_traces
WHERE SpanKind IN ('Server', 'Consumer')
GROUP BY OrgId, Hour, ServiceName, Env, Version, Language, RetentionDays;
