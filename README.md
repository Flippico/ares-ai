# Ares AI

A desktop antivirus for developers, macOS first. It checks what you send to Claude Code, warns you about sensitive data such as API keys, passwords, card numbers or PESEL numbers in prompts, and hides credentials in files and command output.

## How it works

1. **Turn on** adds four hooks to `~/.claude/settings.json`: `UserPromptSubmit`, `PreToolUse`, `PostToolUse` and `PostToolUseFailure`. The original is backed up to `settings.json.ares-backup`, and other hooks are left alone. **Turn off** removes only the hooks of Ares AI.
2. Claude Code runs `ares-ai hook` with each prompt and each tool call. The hook checks the data on your Mac and exits, so protection works even when the app is closed.
3. **Prompts.** If a prompt contains sensitive data, Claude Code shows a warning. With **Block prompts with sensitive data** on, the prompt is not sent.
4. **Files and command output.** Credentials in a tool's result are replaced before Claude sees them: `GITHUB_TOKEN=ghp_…` becomes `GITHUB_TOKEN=[ares:github-token:1]`. The same value keeps its number within a session. Personal data (cards, IBAN, PESEL, NIP) is only reported. With masking off, files and command output are not checked at all.
5. **Your files.** A tool call that contains such a placeholder is stopped, so Claude can't write it over a real secret. This also works with masking off, and creates no alert.

The open app shows a notification and adds an alert for each finding. The same value from the same file or program is reported once per session.

If you used version 0.1, the app shows that protection needs a repair. Turn it on again to add the new hooks.

Ares AI makes no network requests. Everything it saves is in `~/Library/Application Support/ai.flippico.ares/`:

- **Alerts** keep the type of data, a masked preview, the project folder name, the time, and the file path, program name or tool name.
- **Sessions** keep a random key and keyed hashes of the values, so that they can be numbered. Files unused for 30 days are deleted.

Prompts, file contents, command arguments and secrets are never saved by Ares AI. Claude Code may still keep a blocked prompt, or the original output of a tool, in its own local files.

## What it covers

This applies to Claude Code in the terminal, in VS Code and in the desktop app's Code tab (local sessions).

| Data | What happens |
| --- | --- |
| Prompts you type | Warning, or blocked |
| Files Claude reads, command output, search results, MCP tools | Credentials are hidden, personal data is reported |
| Output of a **failed** command or tool | Reported only. Claude Code doesn't let a hook change it |
| Files attached with `@` | Not checked |
| `CLAUDE.md`, rules and skills | Not checked |
| Images and other encoded files | Not checked |
| Claude Code cloud sessions, claude.ai and Claude desktop chat | Not checked |

### Limits

- Masking changes only what Claude sees. The command has already run, and a command can send data itself.
- Detection is based on patterns and checksums, so it can miss things. A secret that is encoded, split into parts or of an unknown type gets through, and so does a private key that is read from the middle.
- Well-known default passwords, such as `postgres:postgres@`, are ignored on purpose.
- Data above 16 MB is not checked. You get an alert that says so, except for the placeholder check in step 5.
- If the hook fails, Claude Code continues as usual: a fault in Ares AI never stops your work.
- Text that only looks like a placeholder, for example in the source code of Ares AI, also stops a tool call.

If you set `CLAUDE_CONFIG_DIR` only in your shell, the app can't see it when opened from Finder, and it uses `~/.claude` instead.

## Development

Needs Node 24, Rust 1.92 or newer and the Xcode command line tools.

```sh
npm install
npm run tauri dev
```

| Path | What it is |
| --- | --- |
| `crates/ares-detect` | The detectors: text in, masked findings and their places out. No I/O. |
| `src-tauri` | The app and the hook, one binary. |
| `src` | The interface: React with Desy (`@flippico/design-system`). |
| `src/brand.ts` | The white-label brand. Change it to the `ares` tenant once Desy publishes it. |

CI checks formatting, lints, runs the tests and builds an unsigned app on every pull request.
