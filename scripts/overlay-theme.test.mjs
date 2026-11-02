import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const html = readFileSync(new URL('../src/overlay.html', import.meta.url), 'utf8');
const source = html.slice(html.indexOf('      function resolveTheme(t)'), html.indexOf('      const pill ='));
const tick = () => new Promise(resolve => setImmediate(resolve));

async function overlay() {
  let onTheme, onSystem, finishSettings;
  let systemLight = false;
  let reads = 0;
  const dataset = {};
  const context = vm.createContext({
    document: { documentElement: { dataset } }, console,
    listen: async (_, callback) => { onTheme = callback; },
    invoke: () => { reads++; return new Promise(resolve => { finishSettings = resolve; }); },
    emit: async () => {},
    matchMedia: () => ({ matches: systemLight, addEventListener: (_, callback) => { onSystem = callback; } }),
  });
  vm.runInContext(source, context);
  await tick();
  return {
    dataset,
    choose: theme => onTheme({ payload: { theme } }),
    finish: theme => finishSettings({ theme }),
    system: light => { systemLight = light; onSystem(); },
    reads: () => reads,
  };
}

test('pending startup settings cannot overwrite a newer explicit theme', async () => {
  const pill = await overlay();
  pill.choose('dark');
  pill.finish('light');
  await tick();
  assert.equal(pill.dataset.theme, 'dark');
});

test('dark-light-dark survives native OS notifications without stale settings reads', async () => {
  const pill = await overlay();
  pill.finish('dark');
  await tick();
  for (const theme of ['light', 'dark', 'light', 'dark']) {
    pill.choose(theme);
    pill.system(theme !== 'light');
    assert.equal(pill.dataset.theme, theme);
  }
  assert.equal(pill.reads(), 1);
});

test('system theme follows OS changes until an explicit choice replaces it', async () => {
  const pill = await overlay();
  pill.finish('system');
  await tick();
  pill.system(true);
  assert.equal(pill.dataset.theme, 'light');
  pill.system(false);
  assert.equal(pill.dataset.theme, 'dark');
  pill.choose('light');
  pill.system(false);
  assert.equal(pill.dataset.theme, 'light');
});
