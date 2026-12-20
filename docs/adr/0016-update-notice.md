# ADR 0016: The app asks GitHub whether a newer version is out

Date: 2026-12-19
Status: Accepted by the owner on 2026-12-19 (request: "when new update is ready and released on github app automatically picks it up and showcases a little 'update available'").
Related: issue #175, ADR 0009, issue #50 (P06, signed updates)

## Problem

The first beta has no way to tell anyone that a newer one exists. Production signing is not approved, so the app cannot install updates by itself yet.

## Choice

The app reads the public list of releases and shows "Update available" in the top bar. The button opens the release page in the browser. Nothing is downloaded or installed.

- **Address:** `https://api.github.com/repos/ch1kim0n1/gen-z-reading-engine/releases`, through the same gate, audit line and redirect rule as the other services.
- **When:** at the start, every 6 hours while the app is open, and when the learner turns the check back on.
- **What is sent:** a plain request with the program name "gen-z-reading-engine". No version, no id, no account. GitHub sees the internet address, as any website does.
- **What counts:** a release that is not a draft, is newer by version number and has an installer for this system. A beta hears of betas and finished versions. A finished version hears only of finished versions.
- **The address that opens** is built from the parsed version number. It is never taken from the answer.

## The exception to ADR 0009

ADR 0009 keeps every outside service off until the learner turns it on. This check starts on, because the owner asked for it to happen by itself. Settings, Internet names it, says what is sent and has the switch. The setting is stored apart from the other services, so an older version of the app can still read its own.

After a restore the switch stays as it is now. If the library could not be read, the check is off, like the other services.

## Alternatives

- **The Tauri updater.** It installs signed updates. That is P06 and needs production signing.
- **Off until turned on.** It keeps ADR 0009 whole, but most people would never hear of a fix.

## Dependencies

`semver` 1.0.28 is now named directly. Tauri already brought it in, so nothing new is linked.

## Consequences

- With no internet the app says nothing and asks again later.
- A release must be tagged `v<version>`. It shows up once its installer is uploaded.
- GitHub allows 60 such requests an hour from one address. People who share an address may miss a check.
- Keep the repository name. After a rename GitHub answers with a redirect to an address the gate refuses, and installed apps would silently stop hearing of new versions.
- The icon keeps turning while the notice is up, as the owner asked. Reading settings, Motion and the system setting for reduced motion stop it.
- To go back: turn the switch off, or remove `updates.rs` and `Updates.tsx`.
