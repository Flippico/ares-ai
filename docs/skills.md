# Skills

[Back to the README](../README.md)

A skill is a folder of instructions, and sometimes scripts, that Claude Code follows. Ares AI finds the skills on this Mac: your own, those of your projects, plugins and claude.ai, and command files. It also finds the ones of Codex, Kimi Code, Gemini CLI, opencode and GitHub Copilot, in `~/.agents/skills`, `~/.codex/skills`, `~/.kimi-code/skills`, `~/.gemini/skills`, `~/.config/opencode/skills`, `~/.copilot/skills` (`.github/skills` in a project) and the same folders of the projects that Claude Code knows. It does three things:

1. **Scans** them for hidden text, risky commands and suspicious instructions.
2. **Remembers** what you approve, as a SHA-256 checksum of the whole folder, without `.git` and `.DS_Store`. If a link leads to a file or folder outside, that is checked and covered too, and the link is a high finding. A file over 1 MB, or a program that isn't text, is covered but not searched, which is a high finding as well. An approval belongs to one skill in one place, and also accepts what was found in it. If a new critical or high finding appears later, for example after an update of Ares AI, the skill counts as changed.
3. **Checks** the checksum again each time a skill starts:

   | Skill | Warn (default) | Block |
   | --- | --- | --- |
   | Approved | Runs | Runs |
   | New, or changed since you approved it | Claude starts it: asks you. You type it: warns and runs | Blocked |
   | Critical finding, not approved | Blocked | Blocked |
   | Can't be checked | Warns and runs | Blocked, except skills that come with Claude Code |

If a rule for the skill is stricter, the rule applies.

**After an update, every skill is new.** To avoid a warning for each one, only critical findings count until you have opened the list of skills or approved a skill.

**When a skill can't be checked:** a file can't be read, the folder has more than 5,000 files or 200 MB, `SKILL.md` is over 1 MB, a link leads into a `.git` folder or to a folder around the skill, or the name fits two skills. Skills of connected services and of added folders have no known place, so they can't be checked either.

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

## Findings

There are 20 rules. Only a **critical** finding blocks a skill that you have not approved:

| Severity | Rules |
| --- | --- |
| Critical | `hidden-text`, `secret-exfiltration`, `known-malicious` |
| High | `ignore-rules`, `hide-from-user`, `download-and-run`, `runs-on-load`, `adds-hooks`, `outside-folder`, `not-searched`, `git-folder` |
| Medium | `broad-tools`, `odd-link`, `encoded-block`, `lookalike-name`, `known-suspicious` |
| Info | `secret-path`, `outside-link`, `broken-link`, `invisible-characters`, `known-safe` |

Two rules are only medium in mild cases: `ignore-rules` when the whole phrase is in quotation marks or backticks, because skills about security quote it, and `runs-on-load` when the command only reads, such as `git status`, `ls` or `date`.

**Characters that you can't see** are critical as `hidden-text` when they can carry a message or change what you read:

- Unicode tag characters, except in the flags of England, Scotland and Wales
- Characters that turn the order of text around, unless they surround right-to-left text
- Eight or more zero-width characters within 64 characters, four in a row of at least two kinds, or 32 of several kinds in one file
- A word split by invisible characters so that another rule doesn't find it

Any other zero-width character is only a note, `invisible-characters`. Emoji, and scripts that need such characters, cause no finding.
