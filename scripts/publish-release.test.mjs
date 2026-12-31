import assert from 'node:assert/strict';
import { createPublicKey, verify } from 'node:crypto';
import { test } from 'node:test';
import { describe } from './publish-release.mjs';

const SEED = Buffer.alloc(32, 7).toString('base64');
/** The public half of the test key, after the start of an Ed25519 key in SPKI. */
const PUBLIC = Buffer.concat([
  Buffer.from('302a300506032b6570032100', 'hex'),
  Buffer.from('6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=', 'base64'),
]);

test('signs the version, the checksum and the size', () => {
  const release = describe(Buffer.from('app'), '0.9.0', SEED);
  assert.equal(release.sha256, 'a172cedcae47474b615c54d510a5d84a8dea3032e958587430b413538be3f333');
  const message = `ares-ai/release/v1\nmacos-arm64\n0.9.0\n${release.sha256}\n3`;
  const key = createPublicKey({ key: PUBLIC, format: 'der', type: 'spki' });
  assert.ok(verify(null, Buffer.from(message), key, Buffer.from(release.signature, 'base64')));
});

test('refuses a wrong key or version', () => {
  assert.throws(() => describe(Buffer.from('app'), '0.9.0', ''));
  assert.throws(() => describe(Buffer.from('app'), 'v0.9.0', SEED));
});
