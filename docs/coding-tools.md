# Coding tools

[Back to the README](../README.md)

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
