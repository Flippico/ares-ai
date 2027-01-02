# Rules for tools and skills

[Back to the README](../README.md)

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

## Ways around the rules

Rules help against mistakes and simple attacks. They are not a sandbox:

- **Commands are not checked for paths.** `cat ~/.ssh/id_rsa` in the terminal is not covered by a folder rule.
- **Programs can start other programs.** A script, `python`, `make`, `npx`, an alias or a renamed copy can run a blocked program.
- **Searches from above.** A search in your home folder can also find files in a protected folder.
- **Hard links** to a protected file are not recognised.
- **Commands inside a skill file** that run while the skill loads are not checked.
- **Add-ons (mods)** of Claude Code can approve a call that Ares AI blocked, unless your company manages the settings.
- **If the saved rules are damaged**, only the starting rules apply. Claude Code shows a message once per session, and you can reset them in the app.
- **If Ares AI fails, the call continues**, also when a rule would block it. A stricter mode needs a newer version of Claude Code and comes later.
