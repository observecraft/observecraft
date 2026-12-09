// The monitors a status page component follows (Incident Response → Status Pages → edit): their alerts make it out
// and declare an incident, their warnings make it degraded. Monitors are searched through the monitors API.
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Activity, Search, X } from 'lucide-react';
import { searchMonitors, type MonitorStatus } from '../../api/monitors/client';
import { ALERT_IMPACTS, COMPONENT_STATUS_LABEL, MAX_COMPONENT_MONITORS, type ComponentMonitor, type ComponentStatus } from '../../api/statusPages/types';

const MONITOR_STATUS_LABEL: Record<MonitorStatus, string> = { ok: 'OK', warn: 'Warn', alert: 'Alert', nodata: 'No Data' };

function MonitorDot({ status }: { status: MonitorStatus }) {
  return <span className={`stp-mon-dot stp-mon-${status}`} title={MONITOR_STATUS_LABEL[status]} aria-label={MONITOR_STATUS_LABEL[status]} />;
}

/** A toggle showing how many monitors a component follows; opens {@link ComponentMonitors}. */
export function MonitorsToggle({ count, open, onClick }: { count: number; open: boolean; onClick: () => void }) {
  return (
    <button type="button" className={`stp-mon-toggle${count ? ' linked' : ''}`} aria-expanded={open} onClick={onClick} title="Monitors this component follows">
      <Activity size={14} />
      {count ? `${count} monitor${count === 1 ? '' : 's'}` : 'Link monitors'}
    </button>
  );
}

/** The monitors a component follows and what their alert makes it. */
export function ComponentMonitors({
  monitors,
  alertImpact,
  onChange,
}: {
  monitors: ComponentMonitor[];
  alertImpact: ComponentStatus;
  onChange: (monitors: ComponentMonitor[], alertImpact: ComponentStatus) => void;
}) {
  const [text, setText] = useState('');
  const query = text.trim();
  const results = useQuery({
    queryKey: ['status-pages', 'monitor-search', query],
    queryFn: () => searchMonitors({ query, statuses: [], muted: [], priorities: [], types: [], drafts: [false], recipients: [], creators: [], teams: [], limit: 8, offset: 0, sort: 'name' }),
    enabled: query.length > 0,
  });
  const chosen = new Set(monitors.map((m) => m.id));
  const full = monitors.length >= MAX_COMPONENT_MONITORS;
  return (
    <div className="stp-mon">
      <p className="stp-field-help">
        A warning makes the component Degraded Performance; an alert makes it{' '}
        <select value={alertImpact} aria-label="Status on alert" onChange={(e) => onChange(monitors, e.target.value as ComponentStatus)}>
          {ALERT_IMPACTS.map((s) => (
            <option key={s} value={s}>
              {COMPONENT_STATUS_LABEL[s]}
            </option>
          ))}
        </select>{' '}
        and declares an incident.
      </p>
      {monitors.length > 0 && (
        <ul className="stp-mon-list">
          {monitors.map((m) => (
            <li key={m.id}>
              <MonitorDot status={m.status} />
              <a href={`/monitors/${m.id}`} target="_blank" rel="noreferrer">
                {m.name}
              </a>
              <button
                type="button"
                className="icon-plain"
                title="Stop following"
                onClick={() =>
                  onChange(
                    monitors.filter((x) => x.id !== m.id),
                    alertImpact,
                  )
                }
              >
                <X size={14} />
              </button>
            </li>
          ))}
        </ul>
      )}
      {full ? (
        <p className="stp-field-help">A component follows at most {MAX_COMPONENT_MONITORS} monitors.</p>
      ) : (
        <div className="stp-mon-search">
          <Search size={14} />
          <input value={text} onChange={(e) => setText(e.target.value)} placeholder="Search monitors by name, query or tag…" aria-label="Search monitors" />
        </div>
      )}
      {query && !full && (
        <ul className="stp-mon-results">
          {results.isPending && <li className="muted">Searching…</li>}
          {results.isError && <li className="form-error">{results.error.message}</li>}
          {results.data?.monitors
            .filter((m) => !chosen.has(m.id))
            .map((m) => (
              <li key={m.id}>
                <button
                  type="button"
                  onClick={() => {
                    onChange([...monitors, { id: m.id, name: m.name, status: m.status }], alertImpact);
                    setText('');
                  }}
                >
                  <MonitorDot status={m.status} />
                  {m.name}
                </button>
              </li>
            ))}
          {results.data && results.data.monitors.every((m) => chosen.has(m.id)) && <li className="muted">No other monitors match.</li>}
        </ul>
      )}
    </div>
  );
}
