# Ares AI

A desktop antivirus for developers, macOS first. The first version watches the prompts you send to Claude Code and warns you when they contain sensitive data such as API keys, passwords, card numbers or PESEL numbers.

## How it works

1. **Turn on** adds one `UserPromptSubmit` hook to `~/.claude/settings.json`. The original is backed up to `settings.json.ares-backup`, and other hooks are left alone.
2. Claude Code runs `ares-ai hook` with each prompt before sending it. The hook checks the text on your Mac and exits, so protection works even when the app is closed.
3. If it finds something, Claude Code shows a warning, and the open app shows a notification and adds an alert. With **Block prompts with sensitive data** on, the prompt is not sent.

Ares AI makes no network requests. Alerts keep the type of data, a masked preview, the project folder name and the time, in `~/Library/Application Support/ai.flippico.ares/`. Prompts and secrets are never saved by Ares AI. Claude Code may still keep a blocked prompt in its own local history.

## What it covers

| Where you type | Checked |
| --- | --- |
| Claude Code in the terminal, in VS Code and in the desktop app's Code tab (local sessions) | Yes |
| Claude Code cloud sessions | No |
| claude.ai and Claude desktop chat | No |
| Images, `@file` contents, and files Claude reads by itself | No |

If the hook fails, the prompt is sent as usual: a fault in Ares AI never stops your work. Detection is based on patterns and checksums, so it can miss things. Well-known default passwords, such as `postgres:postgres@`, are ignored on purpose.

If you set `CLAUDE_CONFIG_DIR` only in your shell, the app can't see it when opened from Finder, and it uses `~/.claude` instead.

## Development

Needs Node 24, Rust 1.92 or newer and the Xcode command line tools.

```sh
npm install
npm run tauri dev
```

| Path | What it is |
| --- | --- |
| `crates/ares-detect` | The detectors: text in, masked findings out. No I/O. |
| `src-tauri` | The app and the hook, one binary. |
| `src` | The interface: React with Desy (`@flippico/design-system`). |
| `src/brand.ts` | The white-label brand. Change it to the `ares` tenant once Desy publishes it. |

CI checks formatting, lints, runs the tests and builds an unsigned app on every pull request.
