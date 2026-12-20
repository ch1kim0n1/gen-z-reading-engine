# ADR 0020: The app installs signed updates itself and can go back to the version before

Date: 2026-12-19
Status: Accepted by the owner on 2026-12-20 ("Accept both", answering whether to accept case P-06 and approve ADR 0020).
Related: issue #50 (P06), decisions 103 and 121, ADR 0009, ADR 0011, ADR 0016, ADR 0018

## Problem

The app says when a newer version is out (ADR 0016), but the learner has to download and install it by hand. If the new version does not work, there is no way back inside the app. An older version also refuses a library that a newer one has changed.

## Limits

- The owner approved test signing for drills. Production signing and release are not approved.
- The app is not signed by Apple. An update has to work without an Apple developer account.
- Everything the app fetches goes through the gate in `outside.rs`, with its address list and audit line (ADR 0009).
- No cryptography of our own.

## Choice

**Off until there is a key.** The public key for updates is built into the app from `GZRE_UPDATE_KEY`. A build without it behaves as today: the button opens the release page. No key is set for release builds, so this ADR turns nothing on by itself.

**What is fetched.** Nothing before the learner presses "Update and restart". Then the app fetches two files of that release from GitHub: the app as `Reading-Engine-<version>-mac-arm64.app.tar.gz`, and its signature. GitHub sends downloads on to its file server, so that address is allowed for these two files only. No name, id or current version is sent.

**What is checked, in this order.** The first failure stops the update, and nothing has changed by then.

1. The version is newer than the one that runs, and the channel allows it.
2. The signature fits the file and the built-in key (minisign, Ed25519).
3. The file name in the signed part of the signature is exactly the one for this version and this kind of Mac. An older signed file offered under a newer number is refused here.
4. The unpacked app starts on this Mac and answers with that version. It opens no window and no library for this.

**Swap.** The new app and the running one change places in one step of the file system. There is never a moment without an app. The version before is kept in the data folder.

**Library.** Before the swap the app sets a copy of the library aside, the same way a restore does. It appears in Settings, Backups. On the disk format of current Macs the copied files take no extra space until something changes. The next update replaces that copy, and the learner can delete it sooner.

**Going back.**

| When | What the learner sees |
|---|---|
| The new version can't open or update the library | A message with "Go back to <version>" |
| The new version stopped before its window was ready | The same question at the next start |
| The new version works and the learner wants the old one | Settings, Backups, "Version before" |

Going back is the same swap again. If the new version has not changed the layout of the library, the library of now stays in use, with everything added since. If it has, the old version can't read it. Then the copy from before the update comes back, and the library of now is set aside. The question says so first. Internet access, cloud permission and automatic backups are off after that, and the AI and plugin settings start over, as after any restore that can't read the library of now (ADR 0011). When the layout can't be read at all, for example because the keychain question was refused, the copy comes back if the new version has a newer layout. If that copy was deleted, the app says there is no way back.

**Channels.** "Finished versions" or "Finished and test versions", in Settings, Internet. Without a choice it stays as in ADR 0016: a test version hears of both, a finished version only of finished ones. Someone on a test version who chooses finished versions stays on it until a finished one is newer.

## Alternatives

- **The Tauri updater plugin.** It checks the same kind of signature. It has its own network code beside our gate and audit, does not compare the announced version with what was signed, and keeps no version to go back to. We use Tauri's command line tool to sign, so the files have its format.
- **Sparkle.** Established on macOS, but a second framework in another language, for one system only.
- **A signed list of versions.** It would also stop someone from hiding a new version. It needs one more file to sign and publish. It can be added later.
- **Swap in two renames.** Simpler, but a crash between them leaves no app.

## Dependencies

- `minisign-verify` 0.2.5, MIT, no dependencies of its own. The Tauri updater uses the same one.
- `rustix` 1.1.6, already in the app through other libraries, now named directly for the one-step swap.

## Security

- Whoever has the private key can put code on every Mac that updates. It must never be in the repository, in CI logs or on GitHub. Losing it means the app can't accept updates any more, and everyone installs once by hand.
- Someone who controls the GitHub account but not the key can hide or withhold updates. They cannot install anything through the app.
- The file is untrusted until step 2. It is not unpacked before that.
- An installed app can be changed by any program of the same user, as before. Updates don't make that better or worse.

## Consequences

- macOS ties access to the keychain to the exact program. Without an Apple certificate macOS can ask again after each update. That is already so when updating by hand.
- An app that runs from the installer window, or that macOS runs from a hidden read-only place because it was never moved after the download, can't replace itself. Then the button opens the release page.
- Windows and Intel Macs keep the release page.
- The version before takes about 55 MB until the next update. Settings, Storage lists it.
- On macOS 27.2 an app without an Apple signature could replace itself in Applications, without a question from macOS. That was measured with a test copy that was not downloaded by a browser.
- Two open copies of the app are not protected from each other, as in ADR 0011.

## Before this is turned on for real

The owner makes the production key and decides where it is kept, approves the download from GitHub, and publishes a release with the signed file.

## Going back on this decision

Build without `GZRE_UPDATE_KEY`. The button opens the release page again.
