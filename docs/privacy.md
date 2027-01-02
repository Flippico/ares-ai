# What Ares AI sends, reads and saves

[Back to the README](../README.md)

**Ares AI never sends your prompts, files or findings anywhere.** There are two kinds of network requests:

- **Our own server**, only for your account, your license, the settings of the app and the list of known skills. Ares AI reads that list as a whole, so the server doesn't learn which skills you have. If you turn on **Count my approvals**, which is off, it also sends the checksums of the skills that you approved, but no names and no text. The server stores them with a keyed hash instead of your account. Other users see a number from five users on, and we see it from the first. Turning it off takes back what this Mac sent, but signing out doesn't. Ares AI sends it the model of your Mac, such as "MacBook Pro", or the name that you give it, the versions of macOS and Ares AI, and a public key. It never sends the computer's own name. To sign in, it opens a page of ours in your browser. You type your password there, so Ares AI never sees it. While you are signed in, Ares AI also answers a short ping every 30 seconds with its version, so we see whether the app is running on this Mac. It also asks whether we started an [update](accounts-and-updates.md#updates) for this Mac.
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
