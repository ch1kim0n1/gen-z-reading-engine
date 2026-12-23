# Security

## Report a problem

Do not put a security problem in a public issue. Use "Report a vulnerability" under the repository's Security tab. If that button is not there, open an issue that says only that you have a security report and asks for a private way to send it.

Include the app version, the macOS version and the steps. Leave out book text, keys and personal paths.

## What is supported

Only the newest release and the `main` branch get fixes. This is a one-person project with no promised response time.

## What the app protects

This describes the `main` branch. The 1.0.0-beta.1 download is older: it does not encrypt book files and reads books inside the app itself.

The library, its files and its keys stay on your Mac, encrypted. Books are read by a separate process with no network and no file writes (macOS). Nothing is sent to a cloud service unless you set one up and allow it.
