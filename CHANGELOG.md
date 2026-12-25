# Changelog

## 0.1.0 (unreleased)

First version, for macOS.

- Checks every Claude Code prompt on this Mac for sensitive data, before it is sent.
- Finds private keys, API keys and tokens, passwords, connection strings, payment cards, IBANs, PESEL and NIP numbers.
- Warns in Claude Code, with a macOS notification and in the app's alert list.
- Optional blocking: the prompt is stopped instead of sent.
- Turns protection on and off in the Claude Code settings, with a backup and without touching other hooks.
- Interface built with Desy's white-label tenant in the Ares AI colours, light and dark.
