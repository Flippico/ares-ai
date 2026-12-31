// Signs a built version of the app and sends it to the service.
// Usage: ARES_UPDATE_KEY=<32-byte seed in base64> node scripts/publish-release.mjs <archive> <version>
import { createHash, createPrivateKey, sign } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const API = 'https://ares.flippi.co/api';
/** What comes before the seed of an Ed25519 key in PKCS #8. */
const PKCS8 = Buffer.from('302e020100300506032b657004220420', 'hex');

export function describe(archive, version, key) {
  const seed = Buffer.from(key, 'base64');
  if (seed.length !== 32) throw new Error('ARES_UPDATE_KEY must be 32 bytes in base64');
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('The version must be three numbers');
  const sha256 = createHash('sha256').update(archive).digest('hex');
  const message = ['ares-ai/release/v1', 'macos-arm64', version, sha256, archive.length].join('\n');
  const privateKey = createPrivateKey({ key: Buffer.concat([PKCS8, seed]), format: 'der', type: 'pkcs8' });
  const signature = sign(null, Buffer.from(message), privateKey).toString('base64');
  return { version, sha256, size: String(archive.length), signature };
}

async function publish(file, version) {
  const config = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'));
  if (config.version !== version) throw new Error(`This is version ${config.version}, not ${version}`);
  const archive = readFileSync(file);
  const query = new URLSearchParams(describe(archive, version, process.env.ARES_UPDATE_KEY ?? ''));
  const api = process.env.ARES_API_URL || API;
  const answer = await fetch(`${api}/v1/app-releases?${query}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/gzip' },
    body: archive,
  });
  if (!answer.ok) throw new Error(`The service refused it (${answer.status}): ${await answer.text()}`);
  console.log(`Published ${version}, ${archive.length} bytes`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  await publish(process.argv[2], process.argv[3]);
}
