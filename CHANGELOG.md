# Changelog

## 0.10.0 (2027-01-02)

- New look: navy, white and orange, square corners and the typeface Sofia Sans, in light and dark mode, with a new app icon.
- You always see which text field is active.
- A shorter README with pictures. The details, with all limits, are in `docs/`.
- **Clear all alerts**, in the menu of Activity, also removes the alerts that still need you. **Clear history** keeps those.
- The counter of replaced values always matches the list behind it. It counts a value once for each place and session, and clearing the history sets it to zero.
- You can approve skills whose files are behind links. Ares AI follows a link out of the skill folder, checks what is there and tells you when it changes.
- You can approve a skill with a file that Ares AI can’t search, because it is over 1 MB or a program that isn’t text. Ares AI says so, and tells you when it changes.

## 0.9.0 (2027-01-01)

- A new switch, **Replace sensitive data**, in the side menu and in the settings. AI then gets placeholders instead of the keys, passwords, card numbers, IBANs and PESEL numbers that it reads in files and command output. It is off until you turn it on.
- Messages with replaced values are marked in Live traffic. In the text, you see each placeholder that the AI got and which value it stands for, in short. A session can show only these messages. For a file, you can also look at the full value: it is read from the file again and never stored.
- When you say that a value is real, Ares AI tells you what happens to it from now on. A NIP number that you call real is replaced too. Other NIP numbers stay visible, because they are public.
- A counter shows how many values were replaced, in the side menu and above Activity. Click it to see which values these were and what AI got instead.
- When you approve a skill and your approvals aren't counted, the Skills page says so and lets you turn counting on.
- With this switch on, you can also have prompts with sensitive data blocked. Ares AI can't change the text of a prompt.
- Labels, notices, buttons and menus look the same on every page.
- Ares AI comes as a disk image (DMG). Open it and drag the app to Applications.

## 0.8.0 (2026-12-31)

- We can start an update of Ares AI on your Mac from our service. The app downloads the new version, checks that it is newer and signed with our release key, replaces itself, starts again and tells you with a notification. You stay signed in. If something fails, the old version stays.
- This works from this version on, so install 0.8.0 by hand once.

## 0.7.0 (2026-12-31)

- While you are signed in, Ares AI answers a short ping of our service every 30 seconds with its version. We see from it whether the app is running on this Mac, and nothing about what you do.
- The first version with a release to download. Apple hasn’t signed it yet, so macOS stops it at the first start until you allow it in System Settings, under Privacy & Security.

## 0.6.0 (2026-12-30)

- You sign in to Ares AI in your browser. Every build now works with our service and needs an account, also one that you make yourself. Until you sign in, Ares AI checks nothing.
- The help for **Count my approvals** says who sees what: other users see a number from five users on, and we see it from the first, but not who approved.

## 0.5.0 (2026-12-29)

- The code is licensed under Apache 2.0. CI checks the licenses of the Rust packages that Ares AI uses.
- Works only with a valid license, in a build with the license service. Without one, Ares AI checks nothing, never blocks anything, and says so once per session. A week before it would stop because the Mac was offline, it warns once a day.
- Protects Codex too: prompts, the output of commands and connected services, and your rules. Codex asks you to approve the hooks once, with `/hooks`, and Ares AI shows when that is missing.
- Protects Kimi Code: prompts, your rules, skills that Kimi starts, and credentials in the first 2,000 characters of an output, which is all that Kimi Code shows to a hook.
- Protects Gemini CLI in the folders that you trust there: prompts, output, your rules, and skills that Gemini starts.
- Protects opencode 2 with a plugin: prompts, output, your rules and skills. It can ask you about a call.
- Protects GitHub Copilot, in Copilot CLI and in the Copilot harness of VS Code, with one file of its own: prompts, output, your rules and skills. It can ask you about a call. If Ares AI is missing or fails, Copilot keeps working.
- Shows which of the two Copilot products is on this Mac, and when your company or your settings turn its hooks off.
- The page of Copilot says where it isn't protected, such as the Copilot agent on GitHub's servers.
- Codex, Kimi Code and Gemini CLI can't ask you about a call. Where your rules say to ask, the call is blocked, and the message says that you can allow it in Ares AI.
- Shows when a coding tool is too old to be protected, and what doesn't work in each one.
- A rule for a skill now covers it under all its names, such as with and without the name of its plugin.
- Alerts and usage say which coding tool they came from.
- When an AI tool has seen a value, Activity asks whether it is real, and then says what to do. Alerts name the command that ran after `cd`.
- Shows a value that Claude Code has seen, when you ask. It is read from the conversation on this Mac, and Ares AI still stores no values.
- The notification about a dangerous skill says what was found, such as “A skill sends secrets out”.
- Each skill has a status from the list of the Ares AI service: malicious, suspicious or safe. It is matched by checksum on this Mac, so the service doesn’t learn which skills are installed.
- Development builds use the processor of the Mac, so they need no Rosetta, and an app that was built on this Mac recognises the hooks of the development build.
- No more warnings about made-up values, such as `Test1234!` or test card numbers. They are in a list that is easy to extend. Real values in test files are still reported.
- Finds many more secrets: tokens of about 30 more services, such as Hugging Face, SendGrid, Shopify and Telegram, keys of Azure, and passwords after `Bearer`, `--password`, `curl -u`, in XML, SQL and lists of names and values.
- Fewer false alarms: names of variables, shortened examples, the defaults of a shell variable, tokens for the next page, and database logins where the password is the user name.
- A NIP is public, so it is only listed in Activity. There is no notification about it.
- Text that is typed into a running terminal, and the values of a shell array, are no longer saved as the name of a program.
- A rule for a folder also covers its name in the other Unicode form, as with Polish letters. Rules for Agent and WebFetch cover the same tools of opencode and Gemini CLI.
- A skill with a script that can't be searched is shown as not checked, and a skill that uses files in a `.git` folder of its own gets a finding.
- **Show values** hides the values again when the window closes, and an approval counts only for the version that was shown.
- For now, Ares AI only warns about sensitive data that goes to an AI provider: in prompts, files, command output, failed commands and messages between agents. It hides and blocks nothing there. Notifications say who gets the data. Your rules and the checks of skills stay as they are.
- Ordinary code such as `token: &DeviceToken` or `Token::Name` is no longer taken for a secret.
- Live traffic: how much Claude Code, Codex, Gemini CLI, Kimi Code, opencode and GitHub Copilot send to their providers and get back, second by second. macOS counts the bytes, and Ares AI doesn’t look into them.
- The menu in the menu bar shows this traffic for each provider too, and opens the page.
- The window always fills the screen, without covering the menu bar or the Dock, and can’t be resized.
- When you close the window, Ares AI leaves the Dock and stays only in the menu bar.
- The page with the live traffic also has the sessions of Claude Code, Codex, GitHub Copilot and Gemini CLI that are open or were used in the last day, and what each one has sent to its provider. Ares AI reads it from the conversations on this Mac, stores nothing of it, and hides sensitive values in it.
- The settings files of these tools are protected by a rule that asks, when the tool is on this Mac.
- Finds and scans the skills of these tools, in your home folder and in projects.
- A notification says when an AI tool waits for your answer to a question from Ares AI, and Activity lists the question. Before, a question of your rules was not reported at all.
- The service decides which skills are known as safe: Ares AI no longer highlights them or asks before they start. Critical findings, Block mode and your rules still count.
- Shows how many users approved a skill, from five users on. Your own approvals count only if you turn that on.
- A link in a skill that leads to nothing is only a note, and no longer a high finding.
- Shows every text file of a skill, with the lines highlighted where something was found.
- Several AI tools: a page shows which ones are on this Mac, which are protected, and what works in each. You turn protection on or off for each of them, or for all at once.
- Tools that need your approval, an update or a repair, or whose settings can't be read, show up in Activity with what to do.
- Alerts, rules and skills name the AI tool, and Activity can show one tool only. Where a tool can't ask you or can't stop a skill, the app says so.
- The menu bar shows whether Ares AI protects you: the icon has another shape when something needs you or protection is off, and the menu says it in words, with the most useful action.
- Notifications when protection stops, for example because the license has ended, when it works again, and once a day in the last week before Ares AI has to connect. They come only if macOS has already asked you about notifications, and not for what you changed yourself.
- Can start at login, when you agree: at the first start, or in Settings.
- Account in Settings: your plan, license and Mac, signing out, and taking Ares AI out of your AI tools. The license key shows only its end, and can be copied. A version without a license service shows none of this.
- When the license doesn't allow checks, the app says that protection is off, why, and what to do. In the last seven days before protection would stop, it asks you to connect.
- Finds keys and passwords in messages between agents, and some known tricks. It looks at the task of a subagent, messages to other agents, and reports. A message in which it finds a credential, hidden characters, a faked origin or an order to send secrets away is stopped, and the sender is told why. Less serious orders ask you first, where the tool can ask. Ares AI never approves or changes a message.
- When another agent says that you approved something, the agent that reads it is told that only you can approve.
- A stopped message with a dangerous order, hidden characters or a faked origin stays in Activity until you mark it as done. An agent that tries again adds no second entry. A credential in a message that arrived stays there too, because an agent has seen it.
- Alerts for these messages say who wrote to whom and what was found, never the text. A message from another agent is no longer called your prompt. The check has its own setting, on by default.
- Codex encrypts most messages between its agents, so Ares AI often can't read them there. Reports from the background don't reach Ares AI in Kimi Code, opencode and GitHub Copilot.
- Messages between agents have their own alerts, a row in the overview and a switch in Settings. The app says where a tool doesn't let Ares AI check them.
- The first start lets you choose the tools to protect. Turning protection on again brings back the tools that were protected before.

## 0.4.0 (unreleased)

- A new, larger window: a sidebar with protection, activity and what Claude may use, a list, and the details beside it. In a small window, a toolbar with a view menu replaces the sidebar.
- Activity shows what needs you first, with what to do about it, and everything else under History. What needs you stays there until you mark it as done: newer alerts never push it out, and **Clear history** keeps it.
- For known tokens, the app opens the page of the provider where you can replace them.
- When nothing needs you, an overview shows your rules and what last happened for prompts, files, command output, skills, commands, folders, services and tools. It says so when something is not checked.
- Commands, Folders, Connected services and Other tools each have a page with their rules, how often they were used and what last happened.
- Skills has its own page with a list and details: what was found, which files changed, where the skill comes from, and your rule for it. The separate page for skill rules is gone.
- Approving many skills first shows how many have medium findings and what is left out. Changed skills are never included.
- Settings is split into prompts, files and command output, skills, and your rules, and says what is not checked or hidden.
- **Check a text** has a page of its own, with results that say what was found or that nothing was found, never that a text is safe.
- A first start that explains what Ares AI does and shows the skills on this Mac. **Not now** opens the app with protection off, and the app says so.
- Protection that is off, needs repair or can't read its settings says so in the sidebar and the overview, and never shows something as checked.
- The tools of a connected service are listed with the service, and a rule that can't be saved says so next to the choice.
- Search in activity, skills and rules, and arrow keys to move through the lists.
- The app uses the Ares theme of the design system 0.40.0, with the Inter and JetBrains Mono fonts.

## 0.3.0 (unreleased)

- Allow, ask about or block skills, programs, folders, tools and connected services (MCP) before Claude Code uses them. Ares AI never approves a call by itself.
- Starts with a few rules that only ask: key folders, changes to the settings of Claude Code and Ares AI, and the first use of a connected service.
- Shows which tools, programs, services and skills were used, how often and when, without arguments or paths.
- Alerts for blocked calls.
- Finds the skills on this Mac, scans them for hidden text and risky instructions, and remembers which ones you approve.
- Checks a skill each time it starts. Skills with a critical finding are blocked until you approve them. New or changed ones ask, warn or are blocked, as you choose.
- Shows what changed in a skill, and turns off skills you don't want.
- Damaged settings or rules are no longer replaced silently. Claude Code and the app say so, and the app can reset them to safe values and keep a copy.
- Protection now needs a fifth hook, for skills that you type. After an update from 0.2, turn it on again to add it.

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
- Interface in the Ares AI colours, light and dark.
