-- The change job sent Detected as epoch milliseconds, which ClickHouse read as seconds and saturated
-- to 9999-12-31: those rows were never shown (the page filters on Detected) and never expired (TTL
-- Detected + 30 days). Their real time is lost; remove them.
ALTER TABLE otel.resource_changes${LOCAL} ${ON_CLUSTER} DELETE WHERE Detected >= toDateTime64('2200-01-01 00:00:00', 3, 'UTC');
