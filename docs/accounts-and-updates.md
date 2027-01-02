# Accounts, licenses and updates

[Back to the README](../README.md)

## Accounts and licenses

Every build of Ares AI works only with an account, also one that you make yourself: it connects to our service, unless you build in the address and key of another one.

The service decides whether Ares AI works. It signs a license for each Mac, and the app checks the signature on the Mac. Without an active license Ares AI stops completely. It keeps working for 30 days without contact to the service, and warns you in the last seven of them.

The hook asks once with every call. Without a valid license it checks nothing, blocks nothing and records nothing. It only says so, once per session. In Kimi Code this message comes with your next prompt, and opencode and GitHub Copilot can't show it: there, only the app says that Ares AI is off. The app also stops scanning skills and reporting changes in them, and starts again within a minute after the license is valid.

A license can also leave out single parts: checking prompts and messages between agents, blocking prompts, masking, and checking skills. Your rules (Allow, Ask, Block) are not such a part: they work whenever Ares AI may run.

| Answer | When |
| --- | --- |
| Allowed | The license is active and was read in the last 30 days |
| Ended, suspended, not started | As the service or the dates say |
| Too long offline | The app must read the license again |
| No license | Nobody signed in on this Mac |
| Damaged | The files were changed, are for another Mac, or need a newer version of the app |

`license.json` holds the license as the service sent it. `license-seen` holds the latest time that Ares AI saw, saved at most once an hour, so a clock that is set back doesn't extend a license. This can't be noticed on the Mac:

- A clock that is set back by up to an hour, or again and again. The time then stands still.
- Older copies of both files together with a clock that is set back
- A changed app, or a hook that was removed from Claude Code
- A license that was suspended while the Mac has no contact, for up to 30 days

To sign in, Ares AI opens `/connect` on our website and listens on `127.0.0.1` for the answer. The page passes back a code that works once, for two minutes. Only the Ares AI that opened the page can trade it for a sign-in (PKCE), and it ignores every answer without the random `state` of its own sign-in. That sign-in is used to add this Mac to your license, stays in memory and is not saved.

Ares AI can start at login, so that the license is renewed also when you don't open it. It is off until you agree. Without it, the license is renewed only while Ares AI is open.

This Mac signs in with its own key, which is in the login keychain. Ares AI never sends it anywhere, and it isn't synchronised with iCloud. Moving to a new Mac or restoring a backup can still copy it. The stricter keychain that prevents this needs an app that is signed with a developer account; Ares AI will use it from then on. The license is read again when the app starts, when the service reports a change, at least once a day, and when a date of the license passes. After a failure the app waits a minute, then twice as long each time, up to six hours. A failure never deletes a saved license. Only when the service says that this Mac was removed, or you sign out, are the license and the key deleted. If you sign out without a connection, this Mac still counts for your license until it is removed there.

Three settings belong to a build: `ARES_API_URL`, `ARES_LICENSE_PUBLIC_KEY` (32 bytes in base64) and `ARES_LINK_HOST`, the domain whose pages the app may open. Without them, a build uses our service; set all three to use another. `ARES_UPDATE_PUBLIC_KEY` replaces the key that [updates](#updates) are checked with. `ARES_RELEASE=1` marks a release, and CI sets it for tags that start with `v`. `ARES_TEST_BUILD=1` is only for tests: such a build runs without a service and a license check, or accepts the public test key from `crates/ares-license/tests`. An optimized build and a release ignore it, and refuse that key.

## Updates

We can start an update of Ares AI on your Mac. You don't have to click anything: the app downloads the new version, installs it, starts again and shows a notification. If its window was closed, it stays closed. From version 0.8.0 on.

- **Only our releases.** The app checks that the version is newer and signed with our release key. That key isn't on our server, so somebody who gets into the server can't install another program on your Mac.
- **At every moment there is one whole app.** The new version replaces the old one in one step, so your coding tools stay protected during the update. If something fails, the old version stays.
- **You stay signed in.** Because the app isn't signed by Apple yet, macOS lets only the exact version that saved the key of this Mac read it. So the old version deletes its entry in the keychain and passes the key to the new one, which saves it again.
- Ares AI must be in a folder that it may change, such as Applications.

A release is a tag that starts with `v`. CI builds and signs it with the secret `ARES_UPDATE_KEY`, and `scripts/publish-release.mjs` sends it to the service. Then it creates the release on GitHub with the disk image, the archive, their checksums and the text from the changelog.
