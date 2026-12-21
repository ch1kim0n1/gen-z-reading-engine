# Guide errors inside the active dialog (#217)

The guide sent failed settings lookups and failed external link opens to the app-level error toast. The toast rendered outside the modal and could not be reached while the guide was open.

## Fix

`Guide` keeps its own problem state. Failed settings lookups on the AI step and a failed Project Gutenberg link on the book step show a `role="alert"` region inside the dialog, with Try again and Dismiss controls. The current step, the AI choice and the ready state stay in place. Dismiss clears the problem. Changing steps or closing the guide clears it.

The guide no longer calls the app-level `fail` handler, so no stale or duplicate toast remains after closing.

## Checks run

- `cd ui && npm run build`: pass.
- Browser harness with a failing `get_settings` call: step 4 shows the alert inside the dialog, keeps the AI choices, and Try again clears the alert after the lookup succeeds.
- Browser harness with a failing `open_page` call: step 5 shows the alert inside the dialog, keeps the Project Gutenberg button and the step, and Escape closes the guide with no toast left on the library page.
- Accessibility tree showed the alert with `live=assertive` and the Try again and Dismiss buttons in the dialog.

## Not run

- Desktop Mac window retest at 900 x 600.
- VoiceOver by ear.
- Full Tab loop at 900 x 600 in the desktop app.
