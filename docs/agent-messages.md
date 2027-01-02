# Messages between agents

[Back to the README](../README.md)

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

## Ways around this check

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
