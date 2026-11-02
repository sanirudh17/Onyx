import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';

const source = ts.transpileModule(readFileSync(new URL('../src/material.ts', import.meta.url), 'utf8'), {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
}).outputText;
function controller(invoke) {
  const dataset = { material: 'glass' };
  const exports = {};
  vm.runInNewContext(source, { exports, require: () => ({invoke}), document: {documentElement: {dataset}} });
  return {sync: exports.syncMaterial, wait: exports.waitForMaterial, dataset};
}
const tick = () => new Promise(resolve => setImmediate(resolve));

test('coalesces rapid choices into the latest resolved appearance', async () => {
  const calls = [];
  const material = controller(async (_, args) => { calls.push(args); return true; });
  material.sync('light', true);
  material.sync('dark', false);
  await material.sync('system', false);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].theme, 'system');
  assert.equal(calls[0].light, false);
});

test('serializes native requests and ignores superseded acceptance', async () => {
  let finish;
  let calls = 0;
  const material = controller(() => ++calls === 1 ? new Promise(resolve => {finish = resolve;}) : Promise.resolve(true));
  material.sync('light', true);
  await tick();
  const latest = material.sync('dark', false);
  await tick();
  assert.equal(calls, 1);
  finish(false);
  await latest;
  assert.equal(calls, 2);
  assert.equal(material.dataset.material, 'glass');
});

test('deduplicates identical choices but preserves System preference changes', async () => {
  let calls = 0;
  const material = controller(async () => { calls++; return true; });
  await material.sync('dark', false);
  await material.sync('dark', false);
  assert.equal(calls, 1);
  await material.sync('system', false);
  assert.equal(calls, 2);
});

test('failed native request keeps an opaque fallback and permits retry', async () => {
  let calls = 0;
  const material = controller(async () => { if (++calls === 1) throw Error('unavailable'); return true; });
  await material.sync('dark', false);
  assert.equal(material.dataset.material, 'opaque');
  await material.sync('dark', false);
  assert.equal(material.dataset.material, 'glass');
});

test('first-frame wait follows a newer appearance request before revealing', async () => {
  const completions = [];
  const material = controller(() => new Promise(resolve => completions.push(resolve)));
  material.sync('light', true);
  await tick();
  let ready = false;
  const waiting = material.wait().then(() => { ready = true; });
  material.sync('dark', false);
  completions.shift()(true);
  await tick();
  assert.equal(ready, false);
  completions.shift()(true);
  await waiting;
  assert.equal(ready, true);
});
