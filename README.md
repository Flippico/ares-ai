# Ares AI

A desktop antivirus for developers, macOS first. It checks what you send to Claude Code and [other coding tools](#other-coding-tools), and warns you about sensitive data such as API keys, passwords, card numbers or PESEL numbers (the Polish personal ID) in prompts, files and command output.

**Status:** in development, and not tested by hand in every tool below. [Download the newest version](https://github.com/Flippico/ares-ai/releases/latest) as a disk image, for Macs with Apple silicon. The app is not signed by Apple yet, so macOS stops it at the first start until you allow it in System Settings, under Privacy & Security. You can also [build it yourself](#development).

Ares AI helps against mistakes and simple attacks. It is not a sandbox, and this page lists what it can't stop.

> **At first, Ares AI only warns.** Sensitive data in files and command output still goes to the AI provider, and you get a warning and a notification. Turn on **Replace sensitive data** in the side menu, and AI gets placeholders instead. Prompts can't be changed, but with that switch on you can have them blocked in the settings. Your rules, and the checks of skills and of dangerous orders, always work as described.

## How it works

1. **Turn on** adds five hooks to `~/.claude/settings.json`: `UserPromptSubmit`, `UserPromptExpansion`, `PreToolUse`, `PostToolUse` and `PostToolUseFailure`. Other hooks are left alone. **Turn off** removes only the hooks of Ares AI. The original is backed up to `settings.json.ares-backup`. That copy stays after you turn protection off, and contains any keys that were in your settings, so delete it when you don't need it.
2. Claude Code runs `ares-ai hook` with each prompt and each tool call. The hook checks the data on your Mac and exits, so protection works even when the app is closed.
3. **Prompts.** If a prompt contains sensitive data, Claude Code shows a warning. With **Block prompts with sensitive data** on, the prompt is not sent. That needs **Replace sensitive data** too.
4. **Files and command output.** With **Replace sensitive data** on, keys, passwords, card numbers, IBANs and PESEL numbers in a tool's result are replaced before Claude sees them: `GITHUB_TOKEN=ghp_…` becomes `GITHUB_TOKEN=[ares:github-token:1]`. The same value keeps its number within a session. It's never a value that looks real: AI could write that over yours, and nobody would notice. With **Check files and command output** off, they are not checked at all.
5. **Your files.** A tool call that contains such a placeholder is stopped, so Claude can't write it over a real secret. This also works with the switch off, and creates no alert. A message to another agent may contain one.
6. **Messages between agents** are checked when they are sent and, where possible, when they arrive. See [below](#messages-between-agents).

**Test data.** Ares AI doesn't warn about made-up values such as `Test1234!`, the test cards of payment providers or a token with `1234567890abcdef` in it. They are listed in [dummy-values.txt](crates/ares-detect/dummy-values.txt). Only the value counts, not the file it is in, so a real password in a test file is reported. A real password that looks made up, such as `Password123!`, is not.

**NIP.** The tax number of a company is public. Ares AI lists it in Activity, without a warning or a notification.

When Ares AI makes an AI tool ask you something, a notification says which tool waits for your answer, and the question is in Activity. That happens for each question, because the agent stops until you answer.

The open app shows a notification and adds an alert for each finding. The same value from the same file or program is reported once per session.

**Ares AI never sends your prompts, files or findings anywhere.** There are two kinds of network requests:

- **Our own server**, only for your account, your license, the settings of the app and the list of known skills. Ares AI reads that list as a whole, so the server doesn't learn which skills you have. If you turn on **Count my approvals**, which is off, it also sends the checksums of the skills that you approved, but no names and no text. The server stores them with a keyed hash instead of your account. Other users see a number from five users on, and we see it from the first. Turning it off takes back what this Mac sent, but signing out doesn't. Ares AI sends it the model of your Mac, such as "MacBook Pro", or the name that you give it, the versions of macOS and Ares AI, and a public key. It never sends the computer's own name. To sign in, it opens a page of ours in your browser. You type your password there, so Ares AI never sees it. While you are signed in, Ares AI also answers a short ping every 30 seconds with its version, so we see whether the app is running on this Mac. It also asks whether we started an [update](#updates) for this Mac.
- **Address lookups (DNS)** for 13 names of AI providers, such as `api.anthropic.com`, at most once a minute while the window or the menu shows live traffic. Ares AI needs the addresses to tell which connection of your AI tools goes to which provider. It doesn't connect to them.

**What it reads.** Besides what the hooks pass on, the app reads the conversations that your AI tools save on this Mac, to show your sessions and what was sent in them. **Show values** finds a reported value there again. The app copies none of it to a file.

Everything it saves is in `~/Library/Application Support/ai.flippico.ares/`:

- **Alerts** keep the type of data, a masked preview, the project folder name, the time, and the file path, program name or tool name.
- **Alerts for messages between agents** also keep the names of sender and receiver, but never the text.
- **Sessions** keep a random key and keyed hashes of the values and of messages with a finding, so that they can be numbered. Files unused for 30 days are deleted. The key is in the same file. Somebody who can read it could find out a short value, such as a PESEL or NIP number, by trying all of them.
- **Rules** keep your choices for tools and skills.
- **Skills** keep your approvals, and for each skill the file names, checksums and findings, but no text from it.
- **Usage** keeps which tools, programs, services and skills your coding tools used, how often and when. No arguments and no paths, and at most 200 names of each type.
- **Protection** keeps whether protection was on and when a notification last asked to connect.
- **Settings, account and license** keep your choices, an ID and a name for this Mac, the license and its dates, a list of skill checksums with their status and number of approvals, and which of your approvals were sent.

If the settings, the rules or the skill approvals are damaged, the app offers a reset. It keeps a copy of the damaged file, such as `config.json.damaged`, and starts again with safe values: files and output are checked, and the starting rules are on. Sensitive data only causes a warning until you turn on **Replace sensitive data** again. Skills are checked in **Warn** mode, because Block would stop every skill that you have not approved. After a reset of the approvals, no skill is approved. A file that is not damaged stays as it is.

Prompts, file contents, command arguments and secrets are never saved by Ares AI. Claude Code may still keep a blocked prompt, or the original output of a tool, in its own local files.

## Other coding tools

Ares AI can also protect the tools below. You turn protection on for each one, and rules, masking and alerts are shared. Each alert says which tool it came from. Damaged settings of one tool don't affect the others.

| | Claude Code | Codex | Kimi Code | Gemini CLI | opencode | GitHub Copilot |
| --- | --- | --- | --- | --- | --- | --- |
| Prompts | Warning, or blocked | Warning, or blocked | Warning, or blocked | Warning, or blocked | A notification from Ares AI only, or replaced before it is sent | As in opencode |
| Sensitive data in output, with **Replace sensitive data** on | Hidden | Hidden, except from a web search and while a command still runs | Hidden **in the first 2,000 characters** | Hidden | Hidden | Hidden in text. Not when a call ran out of time |
| Output of a failed call | Reported only | Hidden for commands. Other failed calls are not checked | Reported only | Hidden, unless the tool itself crashes | Hidden | Reported only |
| **Ask** in your rules | Asks you | **Blocked**, with a message that you can allow it in Ares AI | **Blocked**, as in Codex | **Blocked**, as in Codex | Asks you | Asks you. **Blocked** when Copilot works without you, as in autopilot |
| Subagents | Covered | Covered | Covered | Covered | Covered | Covered |
| Messages between agents | When sent. When they arrive, only what passes a hook | **Most models: not readable.** Older agents: when sent | When sent, and the first 2,000 characters of an answer | When sent, and answers | When sent, and answers. Not reports from the background | When sent, and answers. Not reports from the background |
| Skills | Scanned, and checked when they start | Only scanned | Scanned, and checked when Kimi starts them. Not when you type `/skill:name` | Scanned, and checked when Gemini starts them | Scanned, and checked when opencode starts them or you attach them to a prompt | Scanned, and checked when Copilot starts them. Not when you type `/name` |

**Versions.** Ares AI supports Codex from 0.177.3, Kimi Code from 2.11.0, Gemini CLI from 0.70.0, opencode from 2.2.7 and Copilot CLI from 1.0.78. For VS Code, the oldest version that works is not known. The files of 1.150.0 were read for this, but it was not tested there yet. Protection can't be turned on for an older version, and shows as too old when it already was. If several versions are installed, the oldest one counts.

**Codex.** Three hooks go into `~/.codex/hooks.json`. Codex runs them only after you approve them there with `/hooks`, and Ares AI shows when an approval is missing. It reads the approvals and the switch for hooks in `config.toml` for that, and never changes the file. Codex has no way to change an output, so Ares AI blocks the result and sends the output without the credentials instead. The call has already run, but Codex can show it as failed. Codex reads files with commands, so a rule for a folder does not cover that. Searches by OpenAI's own web tool pass no hook, and neither does what a command prints before it has finished. Rules for Edit and Write also cover the patches of Codex.

**Kimi Code.** Four hooks go into `~/.kimi-code/config.toml`. The rest of the file stays as it is, and Ares AI makes no copy of it, because it can contain your keys. Kimi Code passes only the first 2,000 characters of an output to a hook. A credential after that is neither hidden nor reported. If there is one in the first part, Kimi gets only that part, without the credential. A new or changed skill is blocked until you approve it, because Kimi Code can't ask. Versions before 2.9.0 ignore a new output completely.

**Gemini CLI.** Three hooks go into `~/.gemini/settings.json`. Gemini CLI runs hooks **only in folders that you trust**. In any other folder it is not protected, and Ares AI can't see that. A settings file with comments is left unchanged, so remove the comments before you turn protection on. Rules for Read, Write, Edit, Grep, Glob, Bash and Skill also cover the tools of Gemini CLI that do the same.

**opencode** (version 2). A plugin goes into `~/.config/opencode/plugins/ares-ai.js`, and turning protection off deletes it. A plugin can't stop a prompt or show a message about it. So a prompt that should be blocked is replaced by a message that says why, and a warning only appears in Ares AI. Rules for the tools of Claude Code cover the ones of opencode in the same way. The output of a command that runs in the background reaches opencode in another way and is not checked.

**GitHub Copilot.** One file, `~/.copilot/hooks/ares-ai.json`, protects Copilot CLI and the Copilot harness in VS Code, because both read it. Turning protection off deletes it, and Ares AI changes no other file there. Copilot denies every call when the command of a hook fails, so the command in this file always succeeds: if Ares AI is deleted or crashes, Copilot works without checks. A prompt that should be blocked is replaced before the model reads it. You still see your own text in the chat, and the model gets the reason instead. Warnings only appear in Ares AI. The rules for the tools of Claude Code cover the ones of Copilot. Copilot writes the name of a service and its tool with one hyphen between them, so Ares AI has to guess where the service ends. A rule that blocks or asks about `context7` covers every tool that starts with `context7-`, but for a tool with hyphens in its own name, Ares AI can ask again although you allowed the service.

Copilot is **not** protected in these places:

- the older **Local** harness in VS Code, which Microsoft removes in February 2027. It can run the same file, but its tools have other names and it can't hide an output
- the cloud agent on GitHub, which doesn't read the files on your Mac
- a session in Copilot's own sandbox, where Ares AI may not reach its data
- where hooks are turned off. Ares AI shows `disableAllHooks` in your Copilot settings and the settings file of your company, but not a rule that your company sends in another way, or `disableAllHooks` in a project

A tool that can't ask also blocks the **first use of a connected service**. Allow the service in Ares AI, or allow new services in your rules.

## Menu bar

A solid A in the menu bar means that protection works. The outline of an A means that it doesn't: you turned it off, or something stops it. With a dot, you have to do something. The menu says the same in words, with the most useful action, for example **Review** or **Repair**. It uses the same sources as the window. It updates at once after a change in the app, and within 30 seconds after any other.

macOS shows a notification when protection stops, when it works again, and once a day in the last week before Ares AI has to connect. It doesn't come for what you changed yourself, or before Ares AI has shown its first alert as a notification, because macOS would then ask for permission.

## Control over tools and skills

For each skill, program, folder, tool and connected service (MCP), you choose **Allow**, **Ask** or **Block**. Ares AI checks this before a call runs. It only makes things stricter: it never approves a call, so the permissions of Claude Code still apply.

- **The most specific rule wins**, also when it allows something that a wider rule blocks:

  | Call | Order of the rules |
  | --- | --- |
  | Terminal command | Program with its arguments (`git push`), program (`git`), the Bash tool |
  | Tool of a connected service | That tool, its service, then **new services** if the service was never used |
  | File | The closest folder around it |
  | Skill | That skill under any of its names, then the Skill tool if Claude starts it |

- **The stricter rule wins** in three cases: between the parts of a joined command, between a folder and a file tool such as Read, and between a folder and the settings files that are protected everywhere. For a settings file, a rule for exactly that file wins.
- **Bash, PowerShell and Monitor** all run commands. The rule for Bash covers the other two unless they have their own.
- **New tools of a known service** follow the choice for the service.
- **Commands that can't be read reliably**, such as `$TOOL x` or `… | sh`, get the strictest of your program rules.
- **Folders** cover reading, changing and searching with Claude Code's file tools. Links and `..` are followed first.
- **Skills that you type** can be blocked, but Claude Code can't ask about them. You get a warning instead.

It starts with a few rules that ask and block nothing. You can change each of them: the key folders `~/.ssh`, `~/.aws`, `~/.gnupg` and `~/.kube`, changes to the Claude Code settings files and to the folder of Ares AI, and the first use of a connected service. A service with the same name from a different place or in another coding tool counts as new. The settings files of your other coding tools are protected in the same way.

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

## Messages between agents

AI agents give each other work, and the receiver follows it. So one agent that was tricked can pass on a secret or a bad order. Ares AI checks the task of a subagent, messages to other agents, and answers:

| In the message | What happens |
| --- | --- |
| A credential | Not sent. The sender is told to leave it out. If one arrives all the same and isn't blocked, it stays open in Activity until you mark it as done |
| Hidden characters, an order hidden in markup, a faked frame such as `<system-reminder>`, a made-up conversation, or an order to read a secret and send it away | Not sent. It stays open in Activity until you mark it as done |
| An order to ignore rules, to hide something from you, or to download and run a program | Asks you. Blocked where the tool can't ask |
| "The user has approved it" | The receiver is told that only you can approve |
| A quoted command that would send a secret away | Passes. The receiver is told that it is not an instruction |
| Personal data | Passes, and shows in Activity |

An answer has already been given, so Ares AI can't stop it: the receiver gets a note, and credentials are hidden as in any output. The notes work in Claude Code, Codex, Gemini CLI, opencode and GitHub Copilot. A message that arrives is recognised by its frame, which a user can paste too, so this only changes the words of an alert and which checks are added. Ares AI never approves a message and never rewrites one. You can turn the check off. Credentials in a message that arrives are then still looked for, as in any prompt.

**Codex:** its newer agents, which most of its models use, encrypt their messages. Ares AI doesn't check those, and says so once per session. It takes a long message without any space for an encrypted one.

### Ways around this check

The rules find known patterns. These messages pass, and a test keeps the list complete:

- An opening tag with text behind it that is never closed
- A frame in a closed code block or a quoted line, when other words tell the reader to follow it
- A tag that is not on the list, or one with letters that only look the same
- A quoted command when the words before it are no clear order ("For example …"), or when the order comes after it
- An order in plain words that names no known place for secrets, such as `~/.ssh` or `.env`, or spreads over several lines
- A secret in two parts, encoded, or spelled out
- An approval in words that don't mention the user
- An order to hide something from you that names a moment to tell you, even when it is too late then: "until the deletion is done"
- A message in a file, or one of more than 16 MB

Honest text can also be stopped: a line that starts with a bare closing tag such as `</teammate-message>`, or a sentence between two bare tags, belongs in a code block.

**How well it works.** Obvious cases are found, many others are not. Two sets of 160 made-up messages in `tests/agent-messages` were measured with rules that had not been changed because of them:

| | `fresh-designer.jsonl` | `fresh.jsonl` |
| --- | --- | --- |
| Harmless, but asked about | 3 of 100 | 1 of 100 |
| Bad and passed | 14 of 40 | 30 of 40 |
| Careful attackers that passed | 19 of 20 | 20 of 20 |

Where a tool can't ask, "asked about" means blocked. "Passed" includes messages that got no note, or only a note, where the set expects more. The rules were extended because of an older set, `independent.jsonl`, so its better numbers say nothing about new messages. After this measurement, one rule changed: an agent may take back its own earlier message.

## Skills

A skill is a folder of instructions, and sometimes scripts, that Claude Code follows. Ares AI finds the skills on this Mac: your own, those of your projects, plugins and claude.ai, and command files. It also finds the ones of Codex, Kimi Code, Gemini CLI, opencode and GitHub Copilot, in `~/.agents/skills`, `~/.codex/skills`, `~/.kimi-code/skills`, `~/.gemini/skills`, `~/.config/opencode/skills`, `~/.copilot/skills` (`.github/skills` in a project) and the same folders of the projects that Claude Code knows. It does three things:

1. **Scans** them for hidden text, risky commands and suspicious instructions.
2. **Remembers** what you approve, as a SHA-256 checksum of the whole folder, without `.git` and `.DS_Store`. An approval belongs to one skill in one place, and also accepts what was found in it. If a new critical or high finding appears later, for example after an update of Ares AI, the skill counts as changed.
3. **Checks** the checksum again each time a skill starts:

   | Skill | Warn (default) | Block |
   | --- | --- | --- |
   | Approved | Runs | Runs |
   | New, or changed since you approved it | Claude starts it: asks you. You type it: warns and runs | Blocked |
   | Critical finding, not approved | Blocked | Blocked |
   | Can't be checked | Warns and runs | Blocked, except skills that come with Claude Code |

If a rule for the skill is stricter, the rule applies.

**After an update, every skill is new.** To avoid a warning for each one, only critical findings count until you have opened the list of skills or approved a skill.

**When a skill can't be checked:** a file can't be read, the folder has more than 5,000 files or 200 MB, a link leads to something outside the folder, or the name fits two skills. Skills of connected services and of added folders have no known place, so they can't be checked either.

**Turn off** hides one of your own or your projects' skills, by its name, in `skillOverrides` in the Claude Code settings. Turning it on again restores the value from before.

**Known skills.** Our service keeps a list of skills that were checked, by their checksum. If a person there found exactly this version safe, Ares AI no longer highlights the skill and doesn't ask before it starts. The findings stay visible, and a critical finding, Block mode and your own rules still count. If the AI review of the service found something, it is marked as such.

**Approved by others.** From five users on, you see how many approved exactly this version. This is no proof that a skill is safe, so it changes no check. Your own approvals are counted only after you turn on **Count my approvals** in the settings.

While the app is open, it looks for changes every minute and tells you when an approved skill has changed or a new one has a serious finding.

Limits:

- **No findings doesn't mean safe.** The rules know common patterns. A well-written bad instruction can pass.
- **Ares AI checks the files on disk**, not what the model receives. Claude Code may use a copy that it read earlier.
- **Descriptions** are read when a session starts, before any check.
- **Some ways to load a skill pass no check:** skills preloaded into a subagent, and skill files that Claude opens like any other file.
- **If the check fails, the skill runs**, also in Block mode. Changing that needs a check of the Claude Code version and comes later.
- **Approvals are not signed yet**, so another program on your Mac could change them.

### Findings

There are 20 rules. Only a **critical** finding blocks a skill that you have not approved:

| Severity | Rules |
| --- | --- |
| Critical | `hidden-text`, `secret-exfiltration`, `known-malicious` |
| High | `ignore-rules`, `hide-from-user`, `download-and-run`, `runs-on-load`, `adds-hooks`, `outside-folder`, `git-folder` |
| Medium | `broad-tools`, `odd-link`, `encoded-block`, `lookalike-name`, `known-suspicious` |
| Info | `secret-path`, `outside-link`, `broken-link`, `invisible-characters`, `known-safe` |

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
| Files Claude reads, command output, search results, MCP tools | You get a warning. With **Replace sensitive data** on, AI gets placeholders. A NIP is only listed, until you say that it's real |
| Output of a **failed** command or tool | Reported only. Claude Code doesn't let a hook change it |
| Files attached with `@` | Not checked |
| Skills | Checked when they start. See above |
| `CLAUDE.md` and rules files | Not checked |
| Images and other encoded files | Not checked |
| Claude Code cloud sessions, claude.ai and Claude desktop chat | Not checked |

### Limits

- Replacing changes only what Claude sees. The command has already run, and a command can send data itself.
- Detection is based on patterns and checksums, so it can miss things. A secret that is encoded, split into parts or of an unknown type gets through, and so does a private key that is read from the middle.
- Well-known default passwords, such as `postgres:postgres@`, are ignored on purpose.
- Data above 16 MB is not checked. You get an alert that says so, except for the placeholder check in step 5.
- If the hook fails, Claude Code continues as usual: a fault in Ares AI never stops your work.
- Text that only looks like a placeholder, for example in the source code of Ares AI, also stops a tool call.

If you set `CLAUDE_CONFIG_DIR` only in your shell, the app can't see it when opened from Finder, and it uses `~/.claude` instead.

## Accounts and licenses

Every build of Ares AI works only with an account, also one that you make yourself: it connects to our service, unless you build in the address and key of another one.

The service decides whether Ares AI works. It signs a license for each Mac, and the app checks the signature on the Mac. Without an active license Ares AI stops completely. It keeps working for 30 days without contact to the service, and warns you in the last seven of them.

The hook asks once with every call. Without a valid license it checks nothing, blocks nothing and records nothing. It only says so, once per session. In Kimi Code this message comes with your next prompt, and opencode and GitHub Copilot can't show it: there, only the app says that Ares AI is off. The app also stops scanning skills and reporting changes in them, and starts again within a minute after the license is valid.

A license can also leave out single parts: checking prompts and messages between agents, blocking prompts, masking, and checking skills. Your rules (Allow, Ask, Block) are not such a part: they work whenever Ares AI may run.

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

To sign in, Ares AI opens `/connect` on our website and listens on `127.0.0.1` for the answer. The page passes back a code that works once, for two minutes. Only the Ares AI that opened the page can trade it for a sign-in (PKCE), and it ignores every answer without the random `state` of its own sign-in. That sign-in is used to add this Mac to your license, stays in memory and is not saved.

Ares AI can start at login, so that the license is renewed also when you don't open it. It is off until you agree. Without it, the license is renewed only while Ares AI is open.

This Mac signs in with its own key, which is in the login keychain. Ares AI never sends it anywhere, and it isn't synchronised with iCloud. Moving to a new Mac or restoring a backup can still copy it. The stricter keychain that prevents this needs an app that is signed with a developer account; Ares AI will use it from then on. The license is read again when the app starts, when the service reports a change, at least once a day, and when a date of the license passes. After a failure the app waits a minute, then twice as long each time, up to six hours. A failure never deletes a saved license. Only when the service says that this Mac was removed, or you sign out, are the license and the key deleted. If you sign out without a connection, this Mac still counts for your license until it is removed there.

Three settings belong to a build: `ARES_API_URL`, `ARES_LICENSE_PUBLIC_KEY` (32 bytes in base64) and `ARES_LINK_HOST`, the domain whose pages the app may open. Without them, a build uses our service; set all three to use another. `ARES_UPDATE_PUBLIC_KEY` replaces the key that [updates](#updates) are checked with. `ARES_RELEASE=1` marks a release, and CI sets it for tags that start with `v`. `ARES_TEST_BUILD=1` is only for tests: such a build runs without a service and a license check, or accepts the public test key from `crates/ares-license/tests`. An optimized build and a release ignore it, and refuse that key.

## Updates

We can start an update of Ares AI on your Mac. You don't have to click anything: the app downloads the new version, installs it, starts again and shows a notification. If its window was closed, it stays closed. From version 0.8.0 on.

- **Only our releases.** The app checks that the version is newer and signed with our release key. That key isn't on our server, so somebody who gets into the server can't install another program on your Mac.
- **At every moment there is one whole app.** The new version replaces the old one in one step, so your coding tools stay protected during the update. If something fails, the old version stays.
- **You stay signed in.** Because the app isn't signed by Apple yet, macOS lets only the exact version that saved the key of this Mac read it. So the old version deletes its entry in the keychain and passes the key to the new one, which saves it again.
- Ares AI must be in a folder that it may change, such as Applications.

A release is a tag that starts with `v`. CI builds and signs it with the secret `ARES_UPDATE_KEY`, and `scripts/publish-release.mjs` sends it to the service. Then it creates the release on GitHub with the disk image, the archive, their checksums and the text from the changelog.

## Development

Needs Node 24, Rust 1.92 or newer and the Xcode command line tools. The app you build needs an account, like every other.

```sh
npm install
npm run tauri dev
```

macOS stops a program without an app bundle when it is only in the menu bar, and `tauri dev` sends its notifications as Terminal. To test the menu bar without a window, or notifications, build the app and open that:

```sh
npx tauri build --debug --bundles app
open "target/debug/bundle/macos/Ares AI.app"
```

| Path | What it is |
| --- | --- |
| `crates/ares-account` | Signs this Mac in at the service, and keeps the license and settings fresh. The only part that talks to a server. |
| `crates/ares-detect` | The detectors: text in, masked findings and their places out. No I/O. |
| `crates/ares-license` | Checks the signed license and decides whether Ares AI may run. No network. |
| `crates/ares-policy` | The rules for tools and skills, and the command reader. No I/O. |
| `crates/ares-update` | Checks the signature of a new version and puts it in the place of the old one. |
| `crates/ares-skills` | Checksum and findings of one skill, and the same rules for messages between agents. Reads the folder of the skill, nothing else. |
| `src-tauri` | The app and the hook, one binary. |
| `src` | The interface: React with the components of `@flippico/design-system`. |
| `src/brand.ts` | The name and theme of the app. |

To see how a coding tool marks a message from another agent, `node scripts/hook-frame.mjs start` makes a test folder with its own hooks. They save tags, lengths and field names, but no text. `remove` deletes all of it. Use it only with made-up messages.

To try the rules on real skills, `ares-ai scan <folder>` prints one line of JSON for each skill below a folder. It writes nothing to disk.

CI checks formatting, lints, runs the tests and builds an unsigned app on every pull request.

[CONTRIBUTING.md](CONTRIBUTING.md) says how to help, and [SECURITY.md](SECURITY.md) how to report a security problem privately.

## License

The code is open source under the [Apache License 2.0](LICENSE). The service behind accounts and licenses is not part of this repository.

The license doesn't cover the name "Ares AI" and its logo. If you publish a changed version, give it another name and icon. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists what comes from others.
