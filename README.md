# Ares AI

[![CI](https://github.com/Flippico/ares-ai/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Flippico/ares-ai/actions/workflows/ci.yml)
[![Newest release](https://img.shields.io/github/v/release/Flippico/ares-ai)](https://github.com/Flippico/ares-ai/releases/latest)
[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)

See what your AI coding agent takes with it. Ares AI is a Mac app that checks prompts, files and command output for API keys, passwords, card numbers and personal data, before they reach the AI provider. It works with Claude Code, Codex, Kimi Code, Gemini CLI, opencode and GitHub Copilot.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/traffic-dark.webp">
  <img src="docs/images/traffic-light.webp" alt="Live traffic in Ares AI: how much goes to Anthropic right now, and a session in which 3 values were replaced">
</picture>

With one switch on, your agent gets a placeholder instead of the secret, and can still do its work:

```diff
- GITHUB_TOKEN=ghp_…
+ GITHUB_TOKEN=[ares:github-token:1]
```

> [!IMPORTANT]
> **At first, Ares AI only warns.** Sensitive data still goes to the AI provider until you turn on **Replace sensitive data**. Ares AI helps against mistakes and simple attacks. It is not a sandbox: see [what it can't stop](#what-it-cant-stop).

## What it does

- **Replaces secrets** in files and command output, before the AI gets them. In prompts it warns you, or blocks them if you want.
- **Shows live traffic**: which AI provider gets data right now, and what each session has sent.
- **Follows your rules.** Allow, ask about or block a command, a folder, a tool, a skill or a connected service (MCP).
- **Checks skills** for hidden text, risky commands and suspicious instructions, and notices when one that you approved has changed.
- **Checks messages between agents**, so that one tricked agent can't easily pass on a secret or a bad order.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/activity-dark.webp">
  <img src="docs/images/activity-light.webp" alt="Activity in Ares AI: the skill pdf-tools is blocked, because its files changed after it was approved">
</picture>

## Install

You need a Mac with Apple silicon, macOS 13.3 or later, and an account with a license for our service.

1. [Download the newest version](https://github.com/Flippico/ares-ai/releases/latest) as a disk image (DMG), open it and drag Ares AI to Applications.
2. Open it. Apple hasn't signed the app yet, so macOS stops it the first time. Allow it in System Settings, under Privacy & Security.
3. Sign in, and turn on protection for your coding tools.
4. Turn on **Replace sensitive data** in the side menu.

Ares AI is in development, and not tested by hand in every coding tool.

## What works in which tool

| | Claude Code | Codex | Kimi Code | Gemini CLI | opencode | GitHub Copilot |
| --- | --- | --- | --- | --- | --- | --- |
| Checks your prompts | Yes | Yes | Yes | Yes | Partly | Partly |
| Replaces secrets in files and output | Yes | Partly | Partly | Yes | Partly | Partly |
| Replaces secrets when a command fails | No | Partly | No | Partly | Yes | No |
| Follows your rules | Yes | Partly | Yes | Yes | Yes | Partly |
| Asks you first | Yes | No | No | No | Yes | Partly |
| Stops skills you haven’t approved | Yes | No | Partly | Partly | Partly | Partly |
| Checks helper agents | Yes | Yes | Yes | Yes | Yes | Yes |
| Checks messages between agents | Partly | No | Partly | Yes | Partly | Partly |

[Coding tools](docs/coding-tools.md) explains each limit, and lists the versions that Ares AI supports.

## Your data

**Ares AI never sends your prompts, files or findings anywhere.** The checks run on your Mac, also when the app is closed.

It does contact our service for your account, your license, updates, the settings of the app and the list of known skills. While you are signed in, it also answers a short ping every 30 seconds with its version. [What Ares AI sends, reads and saves](docs/privacy.md) lists everything.

## What it can't stop

- A command can send data itself. Replacing only changes what the AI sees.
- Detection uses patterns and checksums. A secret that is encoded, split or of an unknown type gets through.
- Files that you attach with `@` in Claude Code, `CLAUDE.md`, and images are not checked.
- A folder rule doesn't cover commands in the terminal, and a script can start a program that you blocked.
- If Ares AI fails, your coding tool continues without the check.

The pages below list every limit that we know.

## Documentation

| Page | What it explains |
| --- | --- |
| [How it works](docs/how-it-works.md) | The hooks, what is replaced, what is covered, the menu bar |
| [Coding tools](docs/coding-tools.md) | What works in each tool, and why some things don't |
| [Rules](docs/rules.md) | Which rule wins, and the ways around them |
| [Skills](docs/skills.md) | Scans, approvals and the 20 findings |
| [Messages between agents](docs/agent-messages.md) | What is stopped, and how well it works, in numbers |
| [Privacy](docs/privacy.md) | What Ares AI sends, reads and saves |
| [Accounts, licenses and updates](docs/accounts-and-updates.md) | What the service decides, and how a build can use another one |

## Build it yourself

Needs Node 24, Rust 1.92 or newer and the Xcode command line tools. The app you build needs an account, like every other.

```sh
git clone https://github.com/Flippico/ares-ai.git
cd ares-ai
npm install
npm run tauri dev
```

[CONTRIBUTING.md](CONTRIBUTING.md) explains the code, the checks and how to test notifications and the menu bar.

## Contributing

Bug reports, missed secrets and false alarms are welcome as [issues](https://github.com/Flippico/ares-ai/issues). Never include a real key or password. Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request, and report security problems privately, as [SECURITY.md](SECURITY.md) says.

## License

The code is open source under the [Apache License 2.0](LICENSE). The service behind accounts and licenses is not part of this repository.

The license doesn't cover the name "Ares AI" and its logo. If you publish a changed version, give it another name and icon. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists what comes from others.
