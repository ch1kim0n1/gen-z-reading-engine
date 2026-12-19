# ADR 0014: A provider key and its permission belong to one address

Date: 2026-12-18
Status: Proposed. The owner asked for the fix of issue #163 on 2026-12-18. This record waits for the owner's approval.
Related: issues #163 and #49 (P05), decision 92, ADR 0001, ADR 0003

## Problem

Any OpenAI-compatible address can be the cloud provider. The app kept one key and one permission for all of them. After a change of address, the next request sent the old key and book text to the new one. A test on the old code showed it.

Saving a key also checked it over the network before anything was locked. An older save that was still waiting could put back a permission the learner had just removed. If the keychain refused the key, the new address was already in use.

## Choice

- **One slot per address.** The key and the permission are stored under an id made from the SHA-256 of the base URL. Letter case, the default port and a last slash make no difference. Another path is another address. A request looks up only the slot of the address it goes to.
- **One limit, counted over all addresses.** Spending is still added up in one place, so a change of address does not start a new budget.
- **A save is all or nothing.** Settings, permission and key are written together. The key is written first, outside the database transaction, because macOS may ask the learner about the keychain and other work must be able to write meanwhile. If the keychain refuses, nothing changes. If the database refuses afterwards, the old key is put back. If that also fails, the new key stays in the slot of its own address, with the permission unchanged.
- **A late save is refused.** Each provider has a counter. The Settings form gets it with the values it shows and sends it back on save. If it changed, from another window or the older egui app included, the save stops and the learner is told that nothing was saved. The desktop form then shows the current values; the egui app shows them after a restart. Comic and YouTube keys use the same save; there the counter is read before the key check.
- **A local model gives no cloud permission.** Choosing one keeps the permission and its limit as they were, or lowers them.
- **A limit of 0 sends nothing.** Not even a new key, to check it.
- **No redirects.** A key check, a cloud request or a comic drawing does not follow a redirect. For a key check on an Anthropic address, a redirect could have taken the key along.

## Keys saved by an earlier version

The old key has no address, and the app cannot tell which provider it is from. It is never sent on its own. Settings offers it, the learner says which provider it belongs to, and it is then checked and stored like a new key. The earlier spending limit is shown, but it permits nothing until the settings are saved again. That save also turns off the old permission, so an earlier version of the app cannot use it.

## Alternatives

- Move the old key to the address in the settings without asking. Rejected: the earlier fault could have left a key from another provider there.
- Store the address next to the key in one slot. Rejected: changing provider would mean pasting the key again each time.
- Keep the storage lock during the key check. Rejected: the app would stop for up to 15 seconds.

## Consequences

- After the update, a learner with a cloud provider must open Settings once, confirm the key and save.
- Keys for addresses used before stay in the keychain until the learner removes them. Settings has a button for that.
- The keychain entry shows a hash, not the provider's name.
- Going back to an earlier version works, but cloud requests stay off there until its settings are saved again.
- No change to the database schema and no new dependency.
