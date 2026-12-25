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

**Your prompts, files and findings never leave your Mac.** Ares AI contacts only our own server, and only for your account, your license and the settings of the app. It sends the model of your Mac, such as "MacBook Pro", or the name that you give it, the versions of macOS and Ares AI, and a public key. It never sends the computer's own name. This is not connected yet: today Ares AI makes no network requests at all.

Everything it saves is in `~/Library/Application Support/ai.flippico.ares/`:

- **Alerts** keep the type of data, a masked preview, the project folder name, the time, and the file path, program name or tool name.
- **Sessions** keep a random key and keyed hashes of the values, so that they can be numbered. Files unused for 30 days are deleted.
- **Rules** keep your choices for tools and skills.
- **Skills** keep your approvals, and for each skill the file names, checksums and findings, but no text from it.
- **Usage** keeps which tools, programs, services and skills Claude Code used, how often and when. No arguments and no paths, and at most 200 names of each type.

If the settings, the rules or the skill approvals are damaged, the app offers a reset. It keeps a copy of the damaged file, such as `config.json.damaged`, and starts again with safe values: masking on, the starting rules on, and prompts with sensitive data **blocked**. Skills are checked in **Warn** mode, because Block would stop every skill that you have not approved. After a reset of the approvals, no skill is approved. A file that is not damaged stays as it is.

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

## Skills

A skill is a folder of instructions, and sometimes scripts, that Claude Code follows. Ares AI finds the skills on this Mac: your own, those of your projects, plugins and claude.ai, and command files. It does three things:

1. **Scans** them for hidden text, risky commands and suspicious instructions.
2. **Remembers** what you approve, as a SHA-256 checksum of the whole folder. An approval belongs to one skill in one place, and also accepts what was found in it. If a new critical or high finding appears later, for example after an update of Ares AI, the skill counts as changed.
3. **Checks** the checksum again each time a skill starts:

   | Skill | Warn (default) | Block |
   | --- | --- | --- |
   | Approved | Runs | Runs |
   | New, or changed since you approved it | Claude starts it: asks you. You type it: warns and runs | Blocked |
   | Critical finding, not approved | Blocked | Blocked |
   | Can't be checked | Warns and runs | Blocked, except skills that come with Claude Code |

If a rule for the skill is stricter, the rule applies.

**After an update, every skill is new.** To avoid a warning for each one, only critical findings count until you have opened the list of skills or approved a skill.

**When a skill can't be checked:** a file can't be read, the folder has more than 5,000 files or 200 MB, a link leads out of the folder, or the name fits two skills. Skills of connected services and of added folders have no known place, so they can't be checked either.

**Turn off** hides one of your own or your projects' skills, by its name, in `skillOverrides` in the Claude Code settings. Turning it on again restores the value from before.

While the app is open, it looks for changes every minute and tells you when an approved skill has changed or a new one has a serious finding.

Limits:

- **No findings doesn't mean safe.** The rules know common patterns. A well-written bad instruction can pass.
- **Ares AI checks the files on disk**, not what the model receives. Claude Code may use a copy that it read earlier.
- **Descriptions** are read when a session starts, before any check.
- **Some ways to load a skill pass no check:** skills preloaded into a subagent, and skill files that Claude opens like any other file.
- **If the check fails, the skill runs**, also in Block mode. Changing that needs a check of the Claude Code version and comes later.
- **Approvals are not signed yet**, so another program on your Mac could change them.

### Findings

There are 18 rules. Only a **critical** finding blocks a skill that you have not approved:

| Severity | Rules |
| --- | --- |
| Critical | `hidden-text`, `secret-exfiltration`, `known-malicious` |
| High | `ignore-rules`, `hide-from-user`, `download-and-run`, `runs-on-load`, `adds-hooks`, `outside-folder` |
| Medium | `broad-tools`, `odd-link`, `encoded-block`, `lookalike-name`, `known-suspicious` |
| Info | `secret-path`, `outside-link`, `invisible-characters`, `known-safe` |

Two rules are only medium in mild cases: `ignore-rules` when the whole phrase is in quotation marks or backticks, because skills about security quote it, and `runs-on-load` when the command only reads, such as `git status`, `ls` or `date`.

**Characters that you can't see** are critical as `hidden-text` when they can carry a message or change what you read:

- Unicode tag characters, except in the flags of England, Scotland and Wales
- Characters that turn the order of text around, unless they surround right-to-left text
- Eight or more zero-width characters within 64 characters, four in a row of at least two kinds, or 32 of several kinds in one file
- A word split by invisible characters so that another rule doesn't find it

Any other zero-width character is only a note, `invisible-characters`. Emoji, and scripts that need such characters, cause no finding.

## What it covers

This applies to Claude Code in the terminal, in VS Code and in the desktop app's Code tab (local sessions).

| Data | What happens |
| --- | --- |
| Prompts you type | Warning, or blocked |
| Files Claude reads, command output, search results, MCP tools | Credentials are hidden, personal data is reported |
| Output of a **failed** command or tool | Reported only. Claude Code doesn't let a hook change it |
| Files attached with `@` | Not checked |
| Skills | Checked when they start. See above |
| `CLAUDE.md` and rules files | Not checked |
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

## License

The service decides whether Ares AI works. It signs a license for each Mac, and the app checks the signature on the Mac. Without an active license Ares AI stops completely. It keeps working for 30 days without contact to the service.

**This is not connected yet.** `crates/ares-license` answers the question and `crates/ares-account` talks to the service, but nothing in the app or the hook uses them. A license can also leave out single parts, such as masking. Your rules (Allow, Ask, Block) are not such a part: they work whenever Ares AI may run.

| Answer | When |
| --- | --- |
| Allowed | The license is active and was read in the last 30 days |
| Ended, suspended, not started | As the service or the dates say |
| Too long offline | The app must read the license again |
| No license | Nobody signed in on this Mac |
| Damaged | The files were changed, are for another Mac, or need a newer version of the app |

`license.json` holds the license as the service sent it. `license-seen` holds the latest time that Ares AI saw, saved at most once an hour, so a clock that is set back doesn't extend a license. This can't be noticed on the Mac:

- A clock that is set back by up to an hour, or again and again. The time then stands still.
- Older copies of both files together with a clock that is set back
- A changed app, or a hook that was removed from Claude Code
- A license that was suspended while the Mac has no contact, for up to 30 days

In the last seven days before that, the app warns.

**Nobody can sign in yet.** Amadeus, our sign-in service, first has to support a safe browser sign-in for apps. A build with the license service says so.

Ares AI can start at login, so that the license is renewed also when you don't open it. It is off until you agree. Without it, the license is renewed only while Ares AI is open.

This Mac signs in with its own key, which is in the login keychain. Ares AI never sends it anywhere, and it isn't synchronised with iCloud. Moving to a new Mac or restoring a backup can still copy it. The stricter keychain that prevents this needs an app that is signed with a developer account; Ares AI will use it from then on. The license is read again when the app starts, when the service reports a change, at least once a day, and when a date of the license passes. After a failure the app waits a minute, then twice as long each time, up to six hours. A failure never deletes a saved license. Only when the service says that this Mac was removed, or you sign out, are the license and the key deleted. If you sign out without a connection, this Mac still counts for your license until it is removed there.

Three settings belong to a build: `ARES_API_URL`, `ARES_LICENSE_PUBLIC_KEY` (32 bytes in base64) and `ARES_LINK_HOST`, the domain whose pages the app may open. A build without them runs without a license check and says so in Settings. A build with `ARES_RELEASE=1` fails without them. CI sets it for tags that start with `v` and takes the values from the variables of the repository.

## Development

Needs Node 24, Rust 1.92 or newer and the Xcode command line tools.

```sh
npm install
npm run tauri dev
```

| Path | What it is |
| --- | --- |
| `crates/ares-account` | Signs this Mac in at the service, and keeps the license and settings fresh. The only part that uses the network. |
| `crates/ares-detect` | The detectors: text in, masked findings and their places out. No I/O. |
| `crates/ares-license` | Checks the signed license and decides whether Ares AI may run. No network. |
| `crates/ares-policy` | The rules for tools and skills, and the command reader. No I/O. |
| `crates/ares-skills` | Checksum and findings of one skill. Reads its folder, nothing else. |
| `src-tauri` | The app and the hook, one binary. |
| `src` | The interface: React with Desy (`@flippico/design-system`). |
| `src/brand.ts` | The white-label brand. Change it to the `ares` tenant once Desy publishes it. |

To try the rules on real skills, `ares-ai scan <folder>` prints one line of JSON for each skill below a folder. It writes nothing to disk.

CI checks formatting, lints, runs the tests and builds an unsigned app on every pull request.
