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

## Before you open a pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
ARES_TEST_BUILD=1 cargo test --workspace
npm run build
node --test src-tauri/src/apps/opencode/plugin.test.js scripts/hook-frame.test.mjs
```

- Add a test for what you change, and a line in `CHANGELOG.md`.
- **Never use a real key, password or personal data**, also not an expired one. Build made-up values from parts, as the existing tests do, so that secret scanners don't report them.
- `ares-detect` and `ares-policy` do no I/O, and `ares-account` is the only crate that talks to a server. The app itself only looks up the addresses of AI providers, for the live traffic. Please keep it that way.
- Ares AI fails open: a fault in it must never stop the user's work.
- If something can't be protected, say so in the README and in the app.
- Don't tune the messages in `tests/agent-messages` or the rules until a set passes. They are for measuring.

Security problems go through [SECURITY.md](SECURITY.md), not through a pull request.

## Made-up values

Does Ares AI warn about a value that is clearly made up? Add it, or its words, to `crates/ares-detect/dummy-values.txt`. Never add a value that somebody really uses.

## License

What you contribute is licensed under the [Apache License 2.0](LICENSE), as its section 5 says.
