import assert from 'node:assert/strict';
import { test } from 'node:test';
import { notes } from './release-notes.mjs';

const CHANGELOG = '# Changelog\n\n## 0.9.0 (2027-01-02)\n\n- New.\n\n## 0.8.0 (2026-12-31)\n\n- Old.\n';

test('has the changes of one version', () => {
  const text = notes('0.9.0', CHANGELOG);
  assert.match(text, /Ares-AI-0\.9\.0-macos-arm64\.dmg/);
  assert.ok(text.endsWith('## New in 0.9.0\n\n- New.\n'));
  assert.ok(!text.includes('Old'));
  assert.throws(() => notes('0.9', CHANGELOG));
});
