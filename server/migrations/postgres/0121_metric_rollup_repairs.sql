-- The closed 5-minute buckets late samples landed in, waiting to be rolled up again (metric_rollups.rs). Queued in the
-- transaction that moves the arrival cursor and removed one by one, so a failed query costs its own buckets only: all
-- of them used to be one unit of work, and one timeout started a replayed day over, forever.
CREATE TABLE metric_rollup_repairs (
    org_id    TEXT NOT NULL REFERENCES orgs (id) ON DELETE CASCADE,
    bucket    TIMESTAMPTZ NOT NULL,
    -- When it was first found late: more late samples of the bucket within the settling time share one repair.
    queued_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Moves when more late samples come: a repair removes only what it read.
    late_at   TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (org_id, bucket)
);
