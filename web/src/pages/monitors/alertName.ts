/** A monitor's name for one of its alerts: `{{host.name}}` is the group's `host` value, as in the notifications. */
export function alertName(name: string, group: string): string {
  const tags = new Map(group.split(',').map((t) => [t.slice(0, t.indexOf(':')).trim(), t.slice(t.indexOf(':') + 1).trim()]));
  return name.replace(/\{\{\s*([^}]+?)\.name\s*\}\}/g, (raw, key: string) => tags.get(key) || raw);
}
