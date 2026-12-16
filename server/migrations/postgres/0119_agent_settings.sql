-- The Agent's inventory without its configuration texts and diagnostics (tens of kilobytes per host): what the
-- fleet and Workload Protection lists read. The whole inventory stays for one agent's page.
CREATE OR REPLACE FUNCTION oc_agent_settings(inventory JSONB) RETURNS JSONB
LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$
    SELECT CASE WHEN inventory IS NULL THEN NULL ELSE
        (SELECT COALESCE(jsonb_object_agg(k, v), '{}'::jsonb) FROM jsonb_each(inventory) AS i(k, v)
         WHERE jsonb_typeof(v) <> 'object' AND k NOT LIKE '%\_configuration')
    END
$$;

ALTER TABLE datadog_hosts ADD COLUMN IF NOT EXISTS agent_settings JSONB GENERATED ALWAYS AS (oc_agent_settings(agent_inventory)) STORED;
