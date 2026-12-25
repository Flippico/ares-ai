# Ares AI

A desktop antivirus for developers, macOS first. It checks what you send to Claude Code, warns you about sensitive data such as API keys, passwords, card numbers or PESEL numbers in prompts, and hides credentials in files and command output.

## How it works

1. **Turn on** adds five hooks to `~/.claude/settings.json`: `UserPromptSubmit`, `UserPromptExpansion`, `PreToolUse`, `PostToolUse` and `PostToolUseFailure`. The original is backed up to `settings.json.ares-backup`, and other hooks are left alone. **Turn off** removes only the hooks of Ares AI.
2. Claude Code runs `ares-ai hook` with each prompt and each tool call. The hook checks the data on your Mac and exits, so protection works even when the app is closed.
3. **Prompts.** If a prompt contains sensitive data, Claude Code shows a warning. With **Block prompts with sensitive data** on, the prompt is not sent.
4. **Files and command output.** Credentials in a tool's result are replaced before Claude sees them: `GITHUB_TOKEN=ghp_…` becomes `GITHUB_TOKEN=[ares:github-token:1]`. The same value keeps its number within a session. Personal data (cards, IBAN, PESEL, NIP) is only reported. With masking off, files and command output are not checked at all.
5. **Your files.** A tool call that contains such a placeholder is stopped, so Claude can't write it over a real secret. This also works with masking off, and creates no alert.

The open app shows a notification and adds an alert for each finding. The same value from the same file or program is reported once per session.

If you used version 0.1 or 0.2, the app shows that protection needs a repair. Turn it on again to add the new hooks.

Ares AI makes no network requests. Everything it saves is in `~/Library/Application Support/ai.flippico.ares/`:

- **Alerts** keep the type of data, a masked preview, the project folder name, the time, and the file path, program name or tool name.
- **Sessions** keep a random key and keyed hashes of the values, so that they can be numbered. Files unused for 30 days are deleted.
- **Rules** keep your choices for tools and skills.
- **Usage** keeps which tools, programs, services and skills Claude Code used, how often and when. No arguments and no paths, and at most 200 names of each type.

If the settings or the rules are damaged, the app offers a reset. It keeps a copy of the damaged file (`config.json.damaged` or `policy.json.damaged`) and starts again with safe values: masking on, the starting rules on, and prompts with sensitive data **blocked**. A file that is not damaged stays as it is.

Prompts, file contents, command arguments and secrets are never saved by Ares AI. Claude Code may still keep a blocked prompt, or the original output of a tool, in its own local files.

## Control over tools and skills

For each skill, program, folder, tool and connected service (MCP), you choose **Allow**, **Ask** or **Block**. Ares AI checks this before a call runs. It only makes things stricter: it never approves a call, so the permissions of Claude Code still apply.

- **The most specific rule wins**, also when it allows something that a wider rule blocks:

  | Call | Order of the rules |
  | --- | --- |
  | Terminal command | Program with its arguments (`git push`), program (`git`), the Bash tool |
  | Tool of a connected service | That tool, its service, then **new services** if the service was never used |
  | File | The closest folder around it |
  | Skill | That skill, then the Skill tool if Claude starts it |

- **The stricter rule wins** in three cases: between the parts of a joined command, between a folder and a file tool such as Read, and between a folder and the settings files that are protected everywhere. For a settings file, a rule for exactly that file wins.
- **Bash, PowerShell and Monitor** all run commands. The rule for Bash covers the other two unless they have their own.
- **New tools of a known service** follow the choice for the service.
- **Commands that can't be read reliably**, such as `$TOOL x` or `… | sh`, get the strictest of your program rules.
- **Folders** cover reading, changing and searching with Claude Code's file tools. Links and `..` are followed first.
- **Skills that you type** can be blocked, but Claude Code can't ask about them. You get a warning instead.

It starts with a few rules that ask and block nothing. You can change each of them: the key folders `~/.ssh`, `~/.aws`, `~/.gnupg` and `~/.kube`, changes to the Claude Code settings files and to the folder of Ares AI, and the first use of a connected service. A service with the same name from a different place counts as new.

### Ways around the rules

Rules help against mistakes and simple attacks. They are not a sandbox:

- **Commands are not checked for paths.** `cat ~/.ssh/id_rsa` in the terminal is not covered by a folder rule.
- **Programs can start other programs.** A script, `python`, `make`, `npx`, an alias or a renamed copy can run a blocked program.
- **Searches from above.** A search in your home folder can also find files in a protected folder.
- **Hard links** to a protected file are not recognised.
- **Commands inside a skill file** that run while the skill loads are not checked.
- **Add-ons (mods)** of Claude Code can approve a call that Ares AI blocked, unless your company manages the settings.
- **If the saved rules are damaged**, only the starting rules apply. Claude Code shows a message once per session, and you can reset them in the app.
- **If Ares AI fails, the call continues**, also when a rule would block it. A stricter mode needs a newer version of Claude Code and comes later.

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
| `crates/ares-policy` | The rules for tools and skills, and the command reader. No I/O. |
| `src-tauri` | The app and the hook, one binary. |
| `src` | The interface: React with Desy (`@flippico/design-system`). |
| `src/brand.ts` | The white-label brand. Change it to the `ares` tenant once Desy publishes it. |

CI checks formatting, lints, runs the tests and builds an unsigned app on every pull request.
