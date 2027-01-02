# How it works

[Back to the README](../README.md)

**At first, Ares AI only warns.** Sensitive data in files and command output still goes to the AI provider, and you get a warning and a notification. Turn on **Replace sensitive data** in the side menu, and AI gets placeholders instead. Prompts can't be changed, but with that switch on you can have them blocked in the settings. Your rules, and the checks of skills and of dangerous orders, always work as described.

1. **Turn on** adds five hooks to `~/.claude/settings.json`: `UserPromptSubmit`, `UserPromptExpansion`, `PreToolUse`, `PostToolUse` and `PostToolUseFailure`. Other hooks are left alone. **Turn off** removes only the hooks of Ares AI. The original is backed up to `settings.json.ares-backup`. That copy stays after you turn protection off, and contains any keys that were in your settings, so delete it when you don't need it.
2. Claude Code runs `ares-ai hook` with each prompt and each tool call. The hook checks the data on your Mac and exits, so protection works even when the app is closed.
3. **Prompts.** If a prompt contains sensitive data, Claude Code shows a warning. With **Block prompts with sensitive data** on, the prompt is not sent. That needs **Replace sensitive data** too.
4. **Files and command output.** With **Replace sensitive data** on, keys, passwords, card numbers, IBANs and PESEL numbers in a tool's result are replaced before Claude sees them: `GITHUB_TOKEN=ghp_…` becomes `GITHUB_TOKEN=[ares:github-token:1]`. The same value keeps its number within a session. It's never a value that looks real: AI could write that over yours, and nobody would notice. With **Check files and command output** off, they are not checked at all.
5. **Your files.** A tool call that contains such a placeholder is stopped, so Claude can't write it over a real secret. This also works with the switch off, and creates no alert. A message to another agent may contain one.
6. **Messages between agents** are checked when they are sent and, where possible, when they arrive. See [Messages between agents](agent-messages.md).

**Test data.** Ares AI doesn't warn about made-up values such as `Test1234!`, the test cards of payment providers or a token with `1234567890abcdef` in it. They are listed in [dummy-values.txt](../crates/ares-detect/dummy-values.txt). Only the value counts, not the file it is in, so a real password in a test file is reported. A real password that looks made up, such as `Password123!`, is not.

**NIP.** The tax number of a company is public. Ares AI lists it in Activity, without a warning or a notification.

When Ares AI makes an AI tool ask you something, a notification says which tool waits for your answer, and the question is in Activity. That happens for each question, because the agent stops until you answer.

The open app shows a notification and adds an alert for each finding. The same value from the same file or program is reported once per session.


## What it covers

This applies to Claude Code in the terminal, in VS Code and in the desktop app's Code tab (local sessions).

| Data | What happens |
| --- | --- |
| Prompts you type | Warning, or blocked |
| Files Claude reads, command output, search results, MCP tools | You get a warning. With **Replace sensitive data** on, AI gets placeholders. A NIP is only listed, until you say that it's real |
| Output of a **failed** command or tool | Reported only. Claude Code doesn't let a hook change it |
| Files attached with `@` | Not checked |
| Skills | Checked when they start. See [Skills](skills.md) |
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

## Menu bar

A solid A in the menu bar means that protection works. The outline of an A means that it doesn't: you turned it off, or something stops it. With a dot, you have to do something. The menu says the same in words, with the most useful action, for example **Review** or **Repair**. It uses the same sources as the window. It updates at once after a change in the app, and within 30 seconds after any other.

macOS shows a notification when protection stops, when it works again, and once a day in the last week before Ares AI has to connect. It doesn't come for what you changed yourself, or before Ares AI has shown its first alert as a notification, because macOS would then ask for permission.
