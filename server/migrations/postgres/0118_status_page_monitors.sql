-- Status page components can follow monitors (`status_pages.components[].monitors`, `alert_impact`): an alert of
-- one of them makes the component out and declares an incident (routes/status_pages.rs, `after_evaluation`).

-- An incident a linked monitor declares also opens an `investigating` notice on the page.
ALTER TABLE status_pages ADD COLUMN auto_notice BOOLEAN NOT NULL DEFAULT false;

-- The incident each alert of a linked monitor declared. A monitor alerting again while its incident is open notes it
-- on that incident; after the incident is resolved, the next alert declares a new one.
CREATE TABLE status_page_monitor_incidents (
    org_id       TEXT NOT NULL REFERENCES orgs(id) ON DELETE CASCADE,
    monitor_id   BIGINT NOT NULL REFERENCES monitors(id) ON DELETE CASCADE,
    incident_id  BIGINT NOT NULL REFERENCES incidents(id) ON DELETE CASCADE,
    declared_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- When the monitor last recovered while the incident was open; NULL while it alerts.
    recovered_at TIMESTAMPTZ,
    PRIMARY KEY (monitor_id, incident_id)
);
CREATE INDEX status_page_monitor_incidents_latest ON status_page_monitor_incidents (monitor_id, declared_at DESC);
