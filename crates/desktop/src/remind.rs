//! Opt-in review reminders (M02, decision 41): a system notification when
//! review questions are due. Off by default; switched on in the profile.

use std::time::Duration;

use gzre_storage::Storage;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::{CmdResult, Shared, err, list_books, now_secs, profile, review_items};

/// When the last reminder was shown, in seconds since the epoch.
pub(crate) const REMINDED_KEY: &str = "review.reminded_at";
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// At most one reminder in this many seconds.
const MIN_GAP: u64 = 20 * 60 * 60;

/// Remind only when switched on, something is due and the last reminder is old enough.
fn should_remind(on: bool, due: usize, last: Option<u64>, now: u64) -> bool {
    on && due > 0 && last.is_none_or(|t| t > now || now - t >= MIN_GAP)
}

fn due_count(storage: &Storage, now: u64) -> CmdResult<usize> {
    let mut due = 0;
    for book in list_books(storage).map_err(err)? {
        due += review_items(storage, &book.record_id)?
            .iter()
            .filter(|i| i.due <= now)
            .count();
    }
    Ok(due)
}

/// Checks at start and then every hour while the app runs.
pub(crate) fn start(app: AppHandle, state: Shared) {
    std::thread::spawn(move || {
        loop {
            check(&app, &state);
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

/// Shows a reminder now if one is due. Errors are logged, never shown.
pub(crate) fn check(app: &AppHandle, state: &Shared) {
    if let Err(e) = try_check(app, state) {
        eprintln!("review reminder: {e}");
    }
    if let Err(e) = crate::study::remind(app, state) {
        eprintln!("study reminder: {e}");
    }
}

fn try_check(app: &AppHandle, state: &Shared) -> CmdResult<()> {
    let now = now_secs();
    let due = {
        let storage = state.storage()?;
        let on = profile::load_profile(&storage).reminders();
        let last = storage.setting::<u64>(REMINDED_KEY).map_err(err)?;
        let due = if on { due_count(&storage, now)? } else { 0 };
        if !should_remind(on, due, last, now) {
            return Ok(());
        }
        due
    };
    let body = if due == 1 {
        "1 question is ready to review.".to_string()
    } else {
        format!("{due} questions are ready to review.")
    };
    app.notification()
        .builder()
        .title("Time to review")
        .body(body)
        .show()
        .map_err(err)?;
    state
        .storage()?
        .set_setting(REMINDED_KEY, &now)
        .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reminders_are_opt_in_and_rate_limited() {
        let now = 1_000_000;
        assert!(!should_remind(false, 5, None, now), "off by default");
        assert!(!should_remind(true, 0, None, now), "nothing due");
        assert!(should_remind(true, 1, None, now));
        assert!(!should_remind(true, 3, Some(now - 60), now));
        assert!(should_remind(true, 3, Some(now - MIN_GAP), now));
        // A clock set back never blocks reminders.
        assert!(should_remind(true, 3, Some(now + 10), now));
    }
}
