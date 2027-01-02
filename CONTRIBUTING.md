# Contributing

Thank you for helping. For anything bigger than a small fix, open an issue first, so that we can agree on the way before you spend time on it.

## Setup

You need a Mac, Node 24, Rust 1.92 or newer and the Xcode command line tools.

```sh
npm install
npm run tauri dev
```

Your own build uses our service, so you sign in to it like to every other. Only a test build (`ARES_TEST_BUILD=1`) runs without.

**Turning protection on in a development build changes the real settings of your AI tools.** They then run the program in `target/debug`, and a new build takes effect at once. Turn protection off before you delete the folder.

macOS stops a program without an app bundle when it is only in the menu bar, and `tauri dev` sends its notifications as Terminal. To test the menu bar without a window, or notifications, build the app and open that:

```sh
npx tauri build --debug --bundles app
open "target/debug/bundle/macos/Ares AI.app"
```

## Where things are

| Path | What it is |
| --- | --- |
| `crates/ares-account` | Signs this Mac in at the service, and keeps the license and settings fresh. The only part that talks to a server. |
| `crates/ares-detect` | The detectors: text in, masked findings and their places out. No I/O. |
| `crates/ares-license` | Checks the signed license and decides whether Ares AI may run. No network. |
| `crates/ares-policy` | The rules for tools and skills, and the command reader. No I/O. |
| `crates/ares-update` | Checks the signature of a new version and puts it in the place of the old one. |
| `crates/ares-skills` | Checksum and findings of one skill, and the same rules for messages between agents. Reads the folder of the skill and what its links lead to, nothing else. |
| `src-tauri` | The app and the hook, one binary. |
| `src` | The interface: React with the components of `@flippico/design-system`. |
| `src/brand.ts` | The name and theme of the app. |

To see how a coding tool marks a message from another agent, `node scripts/hook-frame.mjs start` makes a test folder with its own hooks. They save tags, lengths and field names, but no text. `remove` deletes all of it. Use it only with made-up messages.

To try the rules on real skills, `ares-ai scan <folder>` prints one line of JSON for each skill below a folder. It writes nothing to disk.

## Before you open a pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
ARES_TEST_BUILD=1 cargo test --workspace
npm run build
node --test src-tauri/src/apps/opencode/plugin.test.js scripts/*.test.mjs
```

CI runs the same checks and builds an unsigned app on every pull request.

- Add a test for what you change, and a line in `CHANGELOG.md`.
- **Never use a real key, password or personal data**, also not an expired one. Build made-up values from parts, as the existing tests do, so that secret scanners don't report them.
- `ares-detect` and `ares-policy` do no I/O, and `ares-account` is the only crate that talks to a server. The app itself only looks up the addresses of AI providers, for the live traffic. Please keep it that way.
- Ares AI fails open: a fault in it must never stop the user's work.
- If something can't be protected, say so in `docs/`, in the app, and in the README if it matters to everyone.
- Don't tune the messages in `tests/agent-messages` or the rules until a set passes. They are for measuring.

Security problems go through [SECURITY.md](SECURITY.md), not through a pull request.

## Made-up values

Does Ares AI warn about a value that is clearly made up? Add it, or its words, to `crates/ares-detect/dummy-values.txt`. Never add a value that somebody really uses.

## License

What you contribute is licensed under the [Apache License 2.0](LICENSE), as its section 5 says.
