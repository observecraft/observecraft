// Configuration invariants protecting Kafka ownership through the complete Collector pipeline.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';

const require = createRequire(new URL('../web/package.json', import.meta.url));
const { load } = require('js-yaml');
const config = load(readFileSync(new URL('../deploy/otel/collector.yaml', import.meta.url), 'utf8'));
// OC_LOG_INGEST=vector merges this over collector.yaml: its exporter to Vector must keep the same guarantees.
const vectorLogs = load(readFileSync(new URL('../deploy/otel/logs-vector.yaml', import.meta.url), 'utf8'));
const vector = load(readFileSync(new URL('../deploy/vector/aggregator.yaml', import.meta.url), 'utf8'));

test('every storage exporter preserves Kafka ownership until export, with unlimited transient retries', () => {
  const exporters = { ...config.exporters, ...vectorLogs.exporters };
  assert.ok(exporters['otlp/vector'], 'the exporter to Vector is checked too');
  for (const [name, exporter] of Object.entries(exporters)) {
    // Application logs are the server's with OC_LOG_INGEST=kafka: the Collector receives none, nop drops nothing.
    if (name === 'nop') continue;
    assert.equal(exporter.sending_queue.wait_for_result, true, `${name}: enqueueing is not delivery`);
    assert.equal(exporter.retry_on_failure.enabled, true, name);
    assert.equal(exporter.retry_on_failure.max_elapsed_time, '0s', `${name}: storage outages must not expire accepted data`);
    assert.equal(exporter.sending_queue.storage, undefined, `${name}: Collector cannot await a persistent queue`);
    assert.equal(exporter.sending_queue.sizer, 'bytes', name);
    assert.ok(exporter.sending_queue.queue_size <= (name === 'clickhouse/metrics' ? 64 : 32) * 1024 * 1024, `${name}: working memory is bounded`);
  }
  for (const [name, receiver] of Object.entries(config.receivers)) {
    if (!name.startsWith('kafka/')) continue;
    assert.deepEqual(receiver.message_marking, { after: true, on_error: false }, name);
    assert.equal(receiver.error_backoff.enabled, true, name);
  }
  for (const [name, pipeline] of Object.entries({ ...config.service.pipelines, ...vectorLogs.service.pipelines })) {
    assert.ok(!(pipeline.processors ?? []).some((processor) => processor.split('/')[0] === 'batch'), `${name}: a batch processor can return before export`);
  }
});

test('a big insert on a busy ClickHouse ends before its exporter gives up and sends it again', () => {
  for (const [name, exporter] of Object.entries(config.exporters)) {
    if (name.startsWith('clickhouse')) assert.ok(parseInt(exporter.timeout, 10) >= 60, `${name}: ${exporter.timeout}`);
  }
});

// An export holds its batch in the queue until it is stored. A queue that fills up before a batch reaches its size makes
// every batch wait for the flush timer: a backlog then never shrinks. ~900 bytes per point (OTLP) measured.
test('the metrics queue holds one batch being stored and the next one, so a backlog drains without waiting for the timer', () => {
  const { queue_size, batch } = config.exporters['clickhouse/metrics'].sending_queue;
  assert.ok(queue_size >= 2 * batch.min_size * 900, `${queue_size} bytes for batches of ${batch.min_size} points`);
  assert.ok(batch.max_size >= batch.min_size);
});

test('Vector acknowledges durable log sinks after delivery and keeps live tail best effort', () => {
  assert.equal(vector.sinks.clickhouse.table, 'logs_raw_dedup', 'raw/archive reads must use replay-safe storage');
  for (const name of ['clickhouse', 'indexer']) {
    assert.equal(vector.sinks[name].acknowledgements.enabled, true, name);
    assert.equal(vector.sinks[name].buffer.type, 'memory', `${name}: local disk persistence must not release Kafka ownership`);
    assert.equal(vector.sinks[name].buffer.when_full, 'block', name);
  }
  assert.equal(vector.sinks.live.acknowledgements.enabled, false);
  assert.equal(vector.sinks.live.buffer.when_full, 'drop_newest');
});

test('every signal the intake carries as OTLP logs (oc.signal) is routed to its own table, as the log ingester expects', () => {
  const source = readFileSync(new URL('../server/crates/oc-api/src/log_records.rs', import.meta.url), 'utf8');
  const signals = [...source.match(/const OTHER_SIGNALS: &\[&str\] = &\[([^\]]*)\]/)[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
  assert.ok(signals.includes('dd.pathways'), 'Data Streams pathway checkpoints');
  const routes = Object.values(config.connectors).flatMap((c) => c.table ?? []);
  for (const signal of signals) {
    const route = routes.find((r) => r.statement.includes(`attributes["oc.signal"] == "${signal}"`));
    assert.ok(route, `${signal} is routed`);
    for (const pipeline of route.pipelines)
      assert.ok(
        config.service.pipelines[pipeline]?.exporters.some((e) => e.startsWith('clickhouse/')),
        `${signal}: ${pipeline} stores it`,
      );
  }
});
