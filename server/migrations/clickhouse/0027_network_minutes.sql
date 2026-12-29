-- Network connections and DNS stats by minute (0003_network.sql has one row per connection and 30-second report, all
-- in a map): what Network Analytics reads. A connection the reporting side accepted leaves out the client's port, a new
-- one per connection that no page shows. Kept 7 days, as the rows they come from.

CREATE TABLE IF NOT EXISTS otel.network_flows_1m${LOCAL} ${ON_CLUSTER}
(
    `OrgId` LowCardinality(String),
    `Minute` DateTime('UTC') CODEC(Delta, ZSTD(1)),
    `Host` LowCardinality(String),
    `Direction` LowCardinality(String),
    `LocalIp` String CODEC(ZSTD(1)),
    -- '' for an ephemeral port.
    `LocalPort` String CODEC(ZSTD(1)),
    `LocalTags` String CODEC(ZSTD(1)),
    `LocalHostTags` String CODEC(ZSTD(1)),
    `Container` String CODEC(ZSTD(1)),
    `RemoteIp` String CODEC(ZSTD(1)),
    -- '' for the client's port of an incoming connection.
    `RemotePort` String CODEC(ZSTD(1)),
    `RemoteTags` String CODEC(ZSTD(1)),
    `TranslatedIp` String CODEC(ZSTD(1)),
    `RemoteDomain` String CODEC(ZSTD(1)),
    `Sent` SimpleAggregateFunction(sum, UInt64),
    `Received` SimpleAggregateFunction(sum, UInt64),
    `Retransmits` SimpleAggregateFunction(sum, UInt64),
    -- Of the reports with a round-trip time.
    `RttSum` SimpleAggregateFunction(sum, Float64),
    `RttVarSum` SimpleAggregateFunction(sum, Float64),
    `RttCount` SimpleAggregateFunction(sum, UInt64),
    `Established` SimpleAggregateFunction(sum, UInt64),
    `Closed` SimpleAggregateFunction(sum, UInt64)
)
ENGINE = ${REPLICATED}AggregatingMergeTree
PARTITION BY toDate(Minute)
ORDER BY (OrgId, Minute, Host, Direction, LocalIp, LocalPort, RemoteIp, RemotePort, Container, TranslatedIp, RemoteDomain, LocalTags, LocalHostTags, RemoteTags)
TTL Minute + INTERVAL 7 DAY
SETTINGS index_granularity = 8192, ttl_only_drop_parts = 1;
${DISTRIBUTED otel.network_flows_1m rand()};

CREATE TABLE IF NOT EXISTS otel.network_dns_1m${LOCAL} ${ON_CLUSTER}
(
    `OrgId` LowCardinality(String),
    `Minute` DateTime('UTC') CODEC(Delta, ZSTD(1)),
    `Host` LowCardinality(String),
    `LocalIp` String CODEC(ZSTD(1)),
    `LocalTags` String CODEC(ZSTD(1)),
    `LocalHostTags` String CODEC(ZSTD(1)),
    `Container` String CODEC(ZSTD(1)),
    `RemoteIp` String CODEC(ZSTD(1)),
    `Query` String CODEC(ZSTD(1)),
    `QueryType` LowCardinality(String),
    `NoError` SimpleAggregateFunction(sum, UInt64),
    `ServFail` SimpleAggregateFunction(sum, UInt64),
    `NxDomain` SimpleAggregateFunction(sum, UInt64),
    `OtherErrors` SimpleAggregateFunction(sum, UInt64),
    `Timeouts` SimpleAggregateFunction(sum, UInt64),
    `LatencyUs` SimpleAggregateFunction(sum, Float64)
)
ENGINE = ${REPLICATED}AggregatingMergeTree
PARTITION BY toDate(Minute)
ORDER BY (OrgId, Minute, Host, LocalIp, RemoteIp, Query, QueryType, Container, LocalTags, LocalHostTags)
TTL Minute + INTERVAL 7 DAY
SETTINGS index_granularity = 8192, ttl_only_drop_parts = 1;
${DISTRIBUTED otel.network_dns_1m rand()};

CREATE MATERIALIZED VIEW IF NOT EXISTS otel.network_flows_1m_mv ${ON_CLUSTER} TO otel.network_flows_1m${LOCAL} AS
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['direction'] AS Direction,
       LogAttributes['local.ip'] AS LocalIp, if(LogAttributes['local.port_ephemeral'] = 'true', '', LogAttributes['local.port']) AS LocalPort,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, if(LogAttributes['direction'] = 'incoming', '', LogAttributes['remote.port']) AS RemotePort,
       LogAttributes['remote.tags'] AS RemoteTags, LogAttributes['remote.translated_ip'] AS TranslatedIp, LogAttributes['remote.domain'] AS RemoteDomain,
       sum(toUInt64OrZero(LogAttributes['bytes_sent'])) AS Sent, sum(toUInt64OrZero(LogAttributes['bytes_received'])) AS Received,
       sum(toUInt64OrZero(LogAttributes['retransmits'])) AS Retransmits,
       sumIf(toFloat64OrZero(LogAttributes['rtt_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttSum,
       sumIf(toFloat64OrZero(LogAttributes['rtt_var_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttVarSum,
       countIf(toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttCount,
       sum(toUInt64OrZero(LogAttributes['tcp_established'])) AS Established, sum(toUInt64OrZero(LogAttributes['tcp_closed'])) AS Closed
FROM otel.otel_network${LOCAL}
WHERE LogAttributes['kind'] != 'dns'
GROUP BY OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain;

CREATE MATERIALIZED VIEW IF NOT EXISTS otel.network_dns_1m_mv ${ON_CLUSTER} TO otel.network_dns_1m${LOCAL} AS
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['local.ip'] AS LocalIp,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, LogAttributes['dns.query'] AS Query, LogAttributes['dns.query_type'] AS QueryType,
       sum(toUInt64OrZero(LogAttributes['dns.noerror'])) AS NoError, sum(toUInt64OrZero(LogAttributes['dns.servfail'])) AS ServFail,
       sum(toUInt64OrZero(LogAttributes['dns.nxdomain'])) AS NxDomain, sum(toUInt64OrZero(LogAttributes['dns.other_errors'])) AS OtherErrors,
       sum(toUInt64OrZero(LogAttributes['dns.timeouts'])) AS Timeouts,
       sum(toFloat64OrZero(LogAttributes['dns.success_latency_us']) + toFloat64OrZero(LogAttributes['dns.failure_latency_us'])) AS LatencyUs
FROM otel.otel_network${LOCAL}
WHERE LogAttributes['kind'] = 'dns' AND LogAttributes['direction'] != 'incoming'
GROUP BY OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType;

-- The last four hours, an hour at a time (a busy install has millions of reports an hour), oldest first: one that starts
-- as the hour turns leaves a gap, never the same reports twice. Older ranges fill up as reports arrive.
INSERT INTO otel.network_flows_1m (OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain, Sent, Received, Retransmits, RttSum, RttVarSum, RttCount, Established, Closed)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['direction'] AS Direction,
       LogAttributes['local.ip'] AS LocalIp, if(LogAttributes['local.port_ephemeral'] = 'true', '', LogAttributes['local.port']) AS LocalPort,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, if(LogAttributes['direction'] = 'incoming', '', LogAttributes['remote.port']) AS RemotePort,
       LogAttributes['remote.tags'] AS RemoteTags, LogAttributes['remote.translated_ip'] AS TranslatedIp, LogAttributes['remote.domain'] AS RemoteDomain,
       sum(toUInt64OrZero(LogAttributes['bytes_sent'])) AS Sent, sum(toUInt64OrZero(LogAttributes['bytes_received'])) AS Received,
       sum(toUInt64OrZero(LogAttributes['retransmits'])) AS Retransmits,
       sumIf(toFloat64OrZero(LogAttributes['rtt_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttSum,
       sumIf(toFloat64OrZero(LogAttributes['rtt_var_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttVarSum,
       countIf(toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttCount,
       sum(toUInt64OrZero(LogAttributes['tcp_established'])) AS Established, sum(toUInt64OrZero(LogAttributes['tcp_closed'])) AS Closed
FROM otel.otel_network
WHERE LogAttributes['kind'] != 'dns' AND TimestampTime >= toStartOfHour(now()) - INTERVAL 3 HOUR AND TimestampTime < toStartOfHour(now()) - INTERVAL 2 HOUR
GROUP BY OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain;
INSERT INTO otel.network_dns_1m (OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType, NoError, ServFail, NxDomain, OtherErrors, Timeouts, LatencyUs)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['local.ip'] AS LocalIp,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, LogAttributes['dns.query'] AS Query, LogAttributes['dns.query_type'] AS QueryType,
       sum(toUInt64OrZero(LogAttributes['dns.noerror'])) AS NoError, sum(toUInt64OrZero(LogAttributes['dns.servfail'])) AS ServFail,
       sum(toUInt64OrZero(LogAttributes['dns.nxdomain'])) AS NxDomain, sum(toUInt64OrZero(LogAttributes['dns.other_errors'])) AS OtherErrors,
       sum(toUInt64OrZero(LogAttributes['dns.timeouts'])) AS Timeouts,
       sum(toFloat64OrZero(LogAttributes['dns.success_latency_us']) + toFloat64OrZero(LogAttributes['dns.failure_latency_us'])) AS LatencyUs
FROM otel.otel_network
WHERE LogAttributes['kind'] = 'dns' AND LogAttributes['direction'] != 'incoming' AND TimestampTime >= toStartOfHour(now()) - INTERVAL 3 HOUR AND TimestampTime < toStartOfHour(now()) - INTERVAL 2 HOUR
GROUP BY OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType;
INSERT INTO otel.network_flows_1m (OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain, Sent, Received, Retransmits, RttSum, RttVarSum, RttCount, Established, Closed)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['direction'] AS Direction,
       LogAttributes['local.ip'] AS LocalIp, if(LogAttributes['local.port_ephemeral'] = 'true', '', LogAttributes['local.port']) AS LocalPort,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, if(LogAttributes['direction'] = 'incoming', '', LogAttributes['remote.port']) AS RemotePort,
       LogAttributes['remote.tags'] AS RemoteTags, LogAttributes['remote.translated_ip'] AS TranslatedIp, LogAttributes['remote.domain'] AS RemoteDomain,
       sum(toUInt64OrZero(LogAttributes['bytes_sent'])) AS Sent, sum(toUInt64OrZero(LogAttributes['bytes_received'])) AS Received,
       sum(toUInt64OrZero(LogAttributes['retransmits'])) AS Retransmits,
       sumIf(toFloat64OrZero(LogAttributes['rtt_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttSum,
       sumIf(toFloat64OrZero(LogAttributes['rtt_var_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttVarSum,
       countIf(toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttCount,
       sum(toUInt64OrZero(LogAttributes['tcp_established'])) AS Established, sum(toUInt64OrZero(LogAttributes['tcp_closed'])) AS Closed
FROM otel.otel_network
WHERE LogAttributes['kind'] != 'dns' AND TimestampTime >= toStartOfHour(now()) - INTERVAL 2 HOUR AND TimestampTime < toStartOfHour(now()) - INTERVAL 1 HOUR
GROUP BY OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain;
INSERT INTO otel.network_dns_1m (OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType, NoError, ServFail, NxDomain, OtherErrors, Timeouts, LatencyUs)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['local.ip'] AS LocalIp,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, LogAttributes['dns.query'] AS Query, LogAttributes['dns.query_type'] AS QueryType,
       sum(toUInt64OrZero(LogAttributes['dns.noerror'])) AS NoError, sum(toUInt64OrZero(LogAttributes['dns.servfail'])) AS ServFail,
       sum(toUInt64OrZero(LogAttributes['dns.nxdomain'])) AS NxDomain, sum(toUInt64OrZero(LogAttributes['dns.other_errors'])) AS OtherErrors,
       sum(toUInt64OrZero(LogAttributes['dns.timeouts'])) AS Timeouts,
       sum(toFloat64OrZero(LogAttributes['dns.success_latency_us']) + toFloat64OrZero(LogAttributes['dns.failure_latency_us'])) AS LatencyUs
FROM otel.otel_network
WHERE LogAttributes['kind'] = 'dns' AND LogAttributes['direction'] != 'incoming' AND TimestampTime >= toStartOfHour(now()) - INTERVAL 2 HOUR AND TimestampTime < toStartOfHour(now()) - INTERVAL 1 HOUR
GROUP BY OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType;
INSERT INTO otel.network_flows_1m (OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain, Sent, Received, Retransmits, RttSum, RttVarSum, RttCount, Established, Closed)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['direction'] AS Direction,
       LogAttributes['local.ip'] AS LocalIp, if(LogAttributes['local.port_ephemeral'] = 'true', '', LogAttributes['local.port']) AS LocalPort,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, if(LogAttributes['direction'] = 'incoming', '', LogAttributes['remote.port']) AS RemotePort,
       LogAttributes['remote.tags'] AS RemoteTags, LogAttributes['remote.translated_ip'] AS TranslatedIp, LogAttributes['remote.domain'] AS RemoteDomain,
       sum(toUInt64OrZero(LogAttributes['bytes_sent'])) AS Sent, sum(toUInt64OrZero(LogAttributes['bytes_received'])) AS Received,
       sum(toUInt64OrZero(LogAttributes['retransmits'])) AS Retransmits,
       sumIf(toFloat64OrZero(LogAttributes['rtt_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttSum,
       sumIf(toFloat64OrZero(LogAttributes['rtt_var_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttVarSum,
       countIf(toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttCount,
       sum(toUInt64OrZero(LogAttributes['tcp_established'])) AS Established, sum(toUInt64OrZero(LogAttributes['tcp_closed'])) AS Closed
FROM otel.otel_network
WHERE LogAttributes['kind'] != 'dns' AND TimestampTime >= toStartOfHour(now()) - INTERVAL 1 HOUR AND TimestampTime < toStartOfHour(now())
GROUP BY OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain;
INSERT INTO otel.network_dns_1m (OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType, NoError, ServFail, NxDomain, OtherErrors, Timeouts, LatencyUs)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['local.ip'] AS LocalIp,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, LogAttributes['dns.query'] AS Query, LogAttributes['dns.query_type'] AS QueryType,
       sum(toUInt64OrZero(LogAttributes['dns.noerror'])) AS NoError, sum(toUInt64OrZero(LogAttributes['dns.servfail'])) AS ServFail,
       sum(toUInt64OrZero(LogAttributes['dns.nxdomain'])) AS NxDomain, sum(toUInt64OrZero(LogAttributes['dns.other_errors'])) AS OtherErrors,
       sum(toUInt64OrZero(LogAttributes['dns.timeouts'])) AS Timeouts,
       sum(toFloat64OrZero(LogAttributes['dns.success_latency_us']) + toFloat64OrZero(LogAttributes['dns.failure_latency_us'])) AS LatencyUs
FROM otel.otel_network
WHERE LogAttributes['kind'] = 'dns' AND LogAttributes['direction'] != 'incoming' AND TimestampTime >= toStartOfHour(now()) - INTERVAL 1 HOUR AND TimestampTime < toStartOfHour(now())
GROUP BY OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType;
INSERT INTO otel.network_flows_1m (OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain, Sent, Received, Retransmits, RttSum, RttVarSum, RttCount, Established, Closed)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['direction'] AS Direction,
       LogAttributes['local.ip'] AS LocalIp, if(LogAttributes['local.port_ephemeral'] = 'true', '', LogAttributes['local.port']) AS LocalPort,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, if(LogAttributes['direction'] = 'incoming', '', LogAttributes['remote.port']) AS RemotePort,
       LogAttributes['remote.tags'] AS RemoteTags, LogAttributes['remote.translated_ip'] AS TranslatedIp, LogAttributes['remote.domain'] AS RemoteDomain,
       sum(toUInt64OrZero(LogAttributes['bytes_sent'])) AS Sent, sum(toUInt64OrZero(LogAttributes['bytes_received'])) AS Received,
       sum(toUInt64OrZero(LogAttributes['retransmits'])) AS Retransmits,
       sumIf(toFloat64OrZero(LogAttributes['rtt_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttSum,
       sumIf(toFloat64OrZero(LogAttributes['rtt_var_us']), toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttVarSum,
       countIf(toFloat64OrZero(LogAttributes['rtt_us']) > 0) AS RttCount,
       sum(toUInt64OrZero(LogAttributes['tcp_established'])) AS Established, sum(toUInt64OrZero(LogAttributes['tcp_closed'])) AS Closed
FROM otel.otel_network
WHERE LogAttributes['kind'] != 'dns' AND TimestampTime >= toStartOfHour(now()) AND TimestampTime < now() - INTERVAL 1 MINUTE
GROUP BY OrgId, Minute, Host, Direction, LocalIp, LocalPort, LocalTags, LocalHostTags, Container, RemoteIp, RemotePort, RemoteTags, TranslatedIp, RemoteDomain;
INSERT INTO otel.network_dns_1m (OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType, NoError, ServFail, NxDomain, OtherErrors, Timeouts, LatencyUs)
SELECT OrgId, toStartOfMinute(TimestampTime, 'UTC') AS Minute, ResourceAttributes['host.name'] AS Host, LogAttributes['local.ip'] AS LocalIp,
       LogAttributes['local.tags'] AS LocalTags, LogAttributes['local.host_tags'] AS LocalHostTags, LogAttributes['container.id'] AS Container,
       LogAttributes['remote.ip'] AS RemoteIp, LogAttributes['dns.query'] AS Query, LogAttributes['dns.query_type'] AS QueryType,
       sum(toUInt64OrZero(LogAttributes['dns.noerror'])) AS NoError, sum(toUInt64OrZero(LogAttributes['dns.servfail'])) AS ServFail,
       sum(toUInt64OrZero(LogAttributes['dns.nxdomain'])) AS NxDomain, sum(toUInt64OrZero(LogAttributes['dns.other_errors'])) AS OtherErrors,
       sum(toUInt64OrZero(LogAttributes['dns.timeouts'])) AS Timeouts,
       sum(toFloat64OrZero(LogAttributes['dns.success_latency_us']) + toFloat64OrZero(LogAttributes['dns.failure_latency_us'])) AS LatencyUs
FROM otel.otel_network
WHERE LogAttributes['kind'] = 'dns' AND LogAttributes['direction'] != 'incoming' AND TimestampTime >= toStartOfHour(now()) AND TimestampTime < now() - INTERVAL 1 MINUTE
GROUP BY OrgId, Minute, Host, LocalIp, LocalTags, LocalHostTags, Container, RemoteIp, Query, QueryType;
