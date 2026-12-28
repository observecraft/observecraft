-- Which hosts have an image, and whether each runs it: csm_sbom_entities keeps only what the last host to report it
-- said, so an image running on one node and only cached on another would seem unused.
CREATE TABLE csm_sbom_sightings (
    org_id    TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    host      TEXT NOT NULL,
    in_use    BOOLEAN NOT NULL,                    -- a running container of the host uses the image (hosts: always)
    last_seen TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (org_id, entity_id, host)
);
-- Pruned by age (cloud_security::prune_stale_sboms).
CREATE INDEX csm_sbom_sightings_seen ON csm_sbom_sightings (last_seen);

INSERT INTO csm_sbom_sightings (org_id, entity_id, host, in_use, last_seen) SELECT org_id, id, host, in_use, last_seen FROM csm_sbom_entities;

-- Which vulnerabilities are sent to Vanta (crate::vanta::scope): host name patterns, repositories and release branches.
ALTER TABLE vanta_connections ADD COLUMN scope JSONB NOT NULL DEFAULT '{}';
