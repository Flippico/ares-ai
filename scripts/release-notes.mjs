// Prints the text of a release: how to install it, and its part of the changelog.
// Usage: node scripts/release-notes.mjs <version>
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function notes(version, changelog) {
  const parts = changelog.split(/^## /m).slice(1);
  const part = parts.find((text) => text.startsWith(`${version} `));
  if (!part) throw new Error(`CHANGELOG.md has no version ${version}`);
  const changes = part.slice(part.indexOf('\n')).trim();
  return `For Macs with Apple silicon. You need an account to use it.

## Install

1. If Ares AI is running, quit it from its menu.
2. Download \`Ares-AI-${version}-macos-arm64.dmg\`, open it, and drag **Ares AI** to Applications.
3. Open it from Applications. Apple hasn’t signed this version, so macOS stops it the first time. Allow it in System Settings, under Privacy & Security, and open it again.
4. If macOS asks for your password so that Ares AI can read its key, choose **Always Allow**. If Ares AI asks you to sign in, sign in again.

At first, Ares AI only warns about sensitive data that goes to an AI provider. Turn on **Replace sensitive data** in the side menu, and AI gets placeholders instead.

## New in ${version}

${changes}
`;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.stdout.write(notes(process.argv[2], readFileSync(new URL('../CHANGELOG.md', import.meta.url), 'utf8')));
}
