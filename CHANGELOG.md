# Changelog

## 0.2.0 (unreleased)

- Hides credentials in files that Claude reads and in the output of commands and tools, before Claude sees them. Each value becomes a numbered placeholder, such as `[ares:github-token:1]`.
- Stops tool calls that contain a placeholder, so it never replaces a real secret in your files.
- Reports what Claude did see: personal data, output of failed commands, and data too large to check.
- Alerts say where the data came from: a prompt, a file, a program or a tool.
- Setting to turn masking off, on by default.
- Protection now needs four hooks. After an update from 0.1, turn it on again to add them.

## 0.1.0 (unreleased)

First version, for macOS.

- Checks every Claude Code prompt on this Mac for sensitive data, before it is sent.
- Finds private keys, API keys and tokens, passwords, connection strings, payment cards, IBANs, PESEL and NIP numbers.
- Warns in Claude Code, with a macOS notification and in the app's alert list.
- Optional blocking: the prompt is stopped instead of sent.
- Turns protection on and off in the Claude Code settings, with a backup and without touching other hooks.
- Interface built with Desy's white-label tenant in the Ares AI colours, light and dark.
