import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { registerHooks } from 'node:module';

registerHooks({
  resolve(specifier, context, next) {
    try {
      return next(specifier, context);
    } catch (err) {
      if (specifier.startsWith('.')) return next(`${specifier}.ts`, context);
      throw err;
    }
  },
});

const { SIDEBAR_SECTIONS, SIDEBAR_FOOTER, UNBUILT } = await import('../web/src/components/shell/navMenus.ts');

/** Every <Route> of App.tsx: its full path and whether it only says that the page isn't designed yet. */
function appRoutes() {
  const source = readFileSync(new URL('../web/src/App.tsx', import.meta.url), 'utf8');
  const routes = [];
  const parents = [];
  let at = 0;
  for (;;) {
    const open = source.slice(at).search(/<Route[\s>]/);
    const close = source.indexOf('</Route>', at);
    if (open < 0 && close < 0) break;
    if (close >= 0 && (open < 0 || close < at + open)) {
      parents.pop();
      at = close + '</Route>'.length;
      continue;
    }
    const start = at + open;
    let end = start;
    for (let depth = 0; ; end++) {
      if (source[end] === '{') depth++;
      else if (source[end] === '}') depth--;
      else if (source[end] === '>' && depth === 0) break;
    }
    const tag = source.slice(start, end + 1);
    const path = /path="([^"]*)"/.exec(tag)?.[1] ?? '';
    const base = parents.at(-1) ?? '';
    const full = path.startsWith('/') ? path : `${base.replace(/\/$/, '')}${path ? `/${path}` : ''}`;
    if (!tag.includes('path={')) routes.push({ path: full || '/', soon: path === '*' && !parents.at(-1) ? true : /ComingSoon|<EventsSummary|<ProcessMetrics/.test(tag) });
    if (!tag.endsWith('/>')) parents.push(full);
    at = end + 1;
  }
  assert.ok(routes.length > 300, 'App.tsx routes');
  return routes;
}

const ROUTES = appRoutes();

/** The route a path opens, as React Router ranks them: static segments before parameters before splats. */
function routeOf(to) {
  const parts = to.split(/[?#]/)[0].split('/').filter(Boolean);
  let best = null;
  for (const r of ROUTES) {
    const want = r.path.split('/').filter(Boolean);
    const splat = want.at(-1) === '*';
    const fixed = splat ? want.slice(0, -1) : want;
    if (splat ? parts.length < fixed.length : parts.length !== fixed.length) continue;
    if (!fixed.every((w, i) => w.startsWith(':') || w === parts[i])) continue;
    const score = fixed.reduce((n, w) => n + (w.startsWith(':') ? 3 : 10), 0) - (splat ? 2 : 0);
    // An index or child route of the same path wins over its layout.
    if (!best || score >= best.score) best = { ...r, score };
  }
  return best;
}
const undesigned = (to) => routeOf(to)?.soon ?? true;
const linksOf = (item) => [item.to, ...(item.menu ?? []).flatMap((g) => [...(g.to ? [g.to] : []), ...g.columns.flat().map((l) => l.to)])];

test('the sidebar and the page search offer no page that only says it is not designed yet', () => {
  const shown = [...SIDEBAR_SECTIONS.flat(), ...SIDEBAR_FOOTER].flatMap(linksOf);
  assert.deepEqual([...new Set(shown.filter(undesigned))], []);
});

test('no built page is hidden', () => {
  assert.deepEqual(
    UNBUILT.filter((to) => !undesigned(to)),
    [],
  );
});
