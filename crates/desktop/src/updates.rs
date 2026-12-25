//! Tells the learner that a newer version is out (ADR 0016), and which
//! versions they hear of (ADR 0020). It downloads and installs nothing:
//! `install` does that, after the learner asked for it.

use std::sync::{Once, OnceLock};

use semver::Version;

use super::outside::{Service, get, is_on};
use super::*;

// shortcut: one page of 100; a finished version behind 100 newer betas would be missed.
pub(crate) const RELEASES: &str =
    "https://api.github.com/repos/ch1kim0n1/gen-z-reading-engine/releases?per_page=100";
pub(crate) const DOWNLOADS: &str =
    "https://github.com/ch1kim0n1/gen-z-reading-engine/releases/download/";
const PAGE: &str = "https://github.com/ch1kim0n1/gen-z-reading-engine/releases/tag/";
const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// A release counts once the installer for this system is uploaded.
const INSTALLERS: &[&str] = if cfg!(target_os = "macos") {
    &[".dmg"]
} else if cfg!(windows) {
    &[".msi", ".exe"]
} else {
    &[".AppImage", ".deb", ".rpm"]
};

/// The list of releases, and where their files are. A debug build can use a
/// test server on this computer in their place.
pub(crate) fn places() -> &'static [&'static str; 2] {
    static PLACES: OnceLock<[&str; 2]> = OnceLock::new();
    PLACES.get_or_init(|| {
        let test = std::env::var("GZRE_UPDATE_SERVER").ok();
        match test.filter(|t| cfg!(debug_assertions) && t.starts_with("http://127.0.0.1:")) {
            Some(test) => {
                [format!("{test}/releases.json"), format!("{test}/download/")].map(|s| &*s.leak())
            }
            None => [RELEASES, DOWNLOADS],
        }
    })
}

const CHANNEL: &str = "update-channel-v1";
/// The last version whose changes the learner was shown.
const SEEN: &str = "seen-version-v1";
/// What changed in each version, built into the app.
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");
const MAX_NOTES: usize = 12;
const MAX_NOTE: usize = 300;

/// The points of the list under a "## heading" line, up to the next heading.
fn notes(text: &str, heading: &str) -> Vec<String> {
    let here = |line: &str| {
        line.strip_prefix("## ").is_some_and(|h| {
            h.trim()
                .replace('\u{2019}', "'")
                .eq_ignore_ascii_case(heading)
        })
    };
    text.lines()
        .skip_while(|l| !here(l))
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("- ").or_else(|| l.strip_prefix("* "))
        })
        .map(|l| {
            let l = l.trim();
            match l.char_indices().nth(MAX_NOTE) {
                Some((end, _)) => format!("{}…", &l[..end]),
                None => l.to_string(),
            }
        })
        .filter(|l| !l.is_empty())
        .take(MAX_NOTES)
        .collect()
}

/// Which versions the learner hears of.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Channel {
    Finished,
    /// Test versions too.
    Test,
}

impl Channel {
    pub(crate) fn has(self, version: &Version) -> bool {
        self == Channel::Test || version.pre.is_empty()
    }
}

/// What the learner chose. Without a choice, someone on a test version hears
/// of test versions.
pub(crate) fn channel(storage: &Storage, current: &Version) -> CmdResult<Channel> {
    Ok(storage.setting(CHANNEL).map_err(err)?.unwrap_or({
        if current.pre.is_empty() {
            Channel::Finished
        } else {
            Channel::Test
        }
    }))
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
    /// The release notes. Their "What's new" list is shown before updating.
    #[serde(default)]
    body: Option<String>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Serialize)]
pub(crate) struct Newer {
    version: String,
    url: String,
    /// The app can put this version in its own place.
    installs: bool,
    /// What changes, from the release notes.
    notes: Vec<String>,
}

/// The newest release above `current` in the channel.
fn newest(current: &Version, channel: Channel, json: &[u8]) -> CmdResult<Option<Newer>> {
    let releases: Vec<Release> =
        serde_json::from_slice(json).map_err(|_| "GitHub's answer can't be read.")?;
    Ok(releases
        .iter()
        .filter(|r| !r.draft)
        .filter(|r| {
            r.assets
                .iter()
                .any(|a| INSTALLERS.iter().any(|end| a.name.ends_with(end)))
        })
        .filter_map(|r| Some((r, Version::parse(r.tag_name.strip_prefix('v')?).ok()?)))
        .filter(|(r, v)| channel.has(v) && (channel == Channel::Test || !r.prerelease))
        .filter(|(_, v)| v > current)
        .max_by(|(_, a), (_, b)| a.cmp(b))
        .map(|(r, v)| {
            let file = install::file_name(&v);
            let has = |name: &str| r.assets.iter().any(|a| a.name == name);
            Newer {
                url: format!("{PAGE}v{v}"),
                version: v.to_string(),
                installs: has(&file) && has(&format!("{file}.sig")),
                notes: notes(r.body.as_deref().unwrap_or(""), "what's new"),
            }
        }))
}

/// None when this is the newest version, or when the check is turned off.
#[tauri::command]
pub(crate) async fn newer_version(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
) -> CmdResult<Option<Newer>> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        // The first question of the window. An update that gets here works.
        static READY: Once = Once::new();
        READY.call_once(|| {
            if let Err(e) = install::window_ready(shared.data_dir(), install::VERSION) {
                eprintln!("update: {e}");
            }
        });
        let current = &app.package_info().version;
        let channel = {
            let storage = shared.storage()?;
            if !is_on(&storage, Service::Github)? {
                return Ok(None);
            }
            channel(&storage, current)?
        };
        let json = get(
            &shared,
            Service::Github,
            places()[0],
            "new version",
            MAX_BYTES,
        )?;
        let mut found = newest(current, channel, &json)?;
        if let Some(newer) = &mut found {
            newer.installs &= install::can_install(shared.data_dir());
        }
        Ok(found)
    })
    .await
    .map_err(err)?
}

/// The changes of the version that runs, shown once.
#[derive(Serialize, PartialEq, Debug)]
pub(crate) struct WhatsNew {
    version: String,
    notes: Vec<String>,
    /// No version was shown before: a new library, or one from before this list.
    first: bool,
}

fn shown_once(
    storage: &mut Storage,
    version: &str,
    changelog: &str,
) -> CmdResult<Option<WhatsNew>> {
    let seen: Option<String> = storage.setting(SEEN).map_err(err)?;
    if seen.as_deref() == Some(version) {
        return Ok(None);
    }
    storage.set_setting(SEEN, &version).map_err(err)?;
    let notes = notes(changelog, version);
    Ok((!notes.is_empty()).then(|| WhatsNew {
        version: version.to_string(),
        notes,
        first: seen.is_none(),
    }))
}

/// The same list on request, from the version text. Empty when nothing is written down.
#[tauri::command]
pub(crate) fn release_notes() -> WhatsNew {
    WhatsNew {
        version: install::VERSION.to_string(),
        notes: notes(CHANGELOG, install::VERSION),
        first: false,
    }
}

/// None when this version's changes were shown, or are not written down.
#[tauri::command]
pub(crate) fn whats_new(state: State<'_, Shared>) -> CmdResult<Option<WhatsNew>> {
    shown_once(&mut *state.storage()?, install::VERSION, CHANGELOG)
}

#[derive(Serialize)]
pub(crate) struct UpdateView {
    channel: Channel,
    /// The version to go back to, if there is one.
    before: Option<String>,
    /// Going back also brings back the library from before the update.
    brings_library: bool,
    /// That library was deleted or restored, so there is no way back.
    library_gone: bool,
}

#[tauri::command]
pub(crate) fn update_view(state: State<'_, Shared>) -> CmdResult<UpdateView> {
    let before = install::Before::find(state.data_dir());
    let current = Version::parse(install::VERSION).map_err(err)?;
    let storage = state.storage()?;
    let layout = storage.schema_version().map_err(err)?;
    let brings = before.as_ref().filter(|b| b.needs_copy(Some(layout)));
    Ok(UpdateView {
        channel: channel(&storage, &current)?,
        brings_library: brings.is_some(),
        library_gone: brings.is_some_and(|b| !b.has_copy()),
        before: before.map(|b| b.version().to_string()),
    })
}

#[tauri::command]
pub(crate) fn set_update_channel(
    state: State<'_, Shared>,
    channel: Channel,
) -> CmdResult<UpdateView> {
    state
        .storage()?
        .set_setting(CHANNEL, &channel)
        .map_err(err)?;
    update_view(state)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn release(tag: &str, prerelease: bool, draft: bool, file: &str) -> Value {
        serde_json::json!({ "tag_name": tag, "prerelease": prerelease, "draft": draft, "assets": [{ "name": file }] })
    }

    fn found_in(channel: Channel, current: &str, releases: &[Value]) -> Option<String> {
        let json = serde_json::to_vec(releases).unwrap();
        newest(&Version::parse(current).unwrap(), channel, &json)
            .unwrap()
            .map(|n| n.version)
    }

    /// Without a choice of the learner.
    fn found(current: &str, releases: &[Value]) -> Option<String> {
        let storage =
            Storage::open(std::path::Path::new(":memory:"), &StorageKey::generate()).unwrap();
        let channel = channel(&storage, &Version::parse(current).unwrap()).unwrap();
        found_in(channel, current, releases)
    }

    #[test]
    fn notes_are_the_list_under_their_heading() {
        let text = "intro\r\n## What\u{2019}s new\r\n\r\n- One\r\n* Two \r\nnot a point\r\n-\r\n## Install\r\n- Three\n";
        assert_eq!(notes(text, "what's new"), ["One", "Two"]);
        assert!(notes(text, "known limits").is_empty());
        let long = format!("## 1.0.0\n{}", "- x\n".repeat(40));
        assert_eq!(notes(&long, "1.0.0").len(), MAX_NOTES);
        let cut = notes(&format!("## a\n- {}", "é".repeat(400)), "a");
        assert_eq!(cut[0].chars().count(), MAX_NOTE + 1);
        assert!(cut[0].ends_with('…'));
        // The release notes come with the list of new versions.
        let json = serde_json::json!([{ "tag_name": "v2.0.0", "prerelease": false, "draft": false,
            "assets": [{ "name": format!("x{}", INSTALLERS[0]) }], "body": "## What's new\n- Faster" }]);
        let newer = newest(
            &Version::new(1, 0, 0),
            Channel::Finished,
            &serde_json::to_vec(&json).unwrap(),
        );
        assert_eq!(newer.unwrap().unwrap().notes, ["Faster"]);
    }

    #[test]
    fn each_version_shows_its_changes_once() {
        let mut storage =
            Storage::open(std::path::Path::new(":memory:"), &StorageKey::generate()).unwrap();
        let log = "## 1.1.0\n- New\n## 1.0.0\n- Old\n";
        let first = shown_once(&mut storage, "1.0.0", log).unwrap().unwrap();
        assert!(first.first && first.notes == ["Old"]);
        assert_eq!(shown_once(&mut storage, "1.0.0", log).unwrap(), None);
        let next = shown_once(&mut storage, "1.1.0", log).unwrap().unwrap();
        assert!(!next.first && next.notes == ["New"]);
        // A version with nothing written down shows nothing, and still counts as seen.
        assert_eq!(shown_once(&mut storage, "1.2.0", log).unwrap(), None);
        assert_eq!(shown_once(&mut storage, "1.2.0", log).unwrap(), None);
        // Each released version says what changed: add its part to CHANGELOG.md.
        assert!(
            !notes(CHANGELOG, install::VERSION).is_empty(),
            "CHANGELOG.md has no points under ## {}",
            install::VERSION
        );
    }

    #[test]
    fn the_channel_decides_what_counts_as_new() {
        let file = format!("Reading-Engine{}", INSTALLERS[0]);
        let all = [
            release("v1.0.0", false, false, &file),
            release("v1.1.0-beta.1", true, false, &file),
        ];
        let test = |now| found_in(Channel::Test, now, &all);
        let finished = |now| found_in(Channel::Finished, now, &all);
        assert_eq!(test("1.0.0").as_deref(), Some("1.1.0-beta.1"));
        assert_eq!(finished("1.0.0"), None);
        assert_eq!(finished("1.0.0-beta.1").as_deref(), Some("1.0.0"));
        // Never back to an older version, also after changing the channel.
        assert_eq!(finished("1.1.0-beta.1"), None);
        assert!(!Channel::Finished.has(&Version::parse("2.0.0-beta.1").unwrap()));
    }

    #[test]
    fn a_version_installs_only_with_its_own_signed_file() {
        let version = Version::new(2, 0, 0);
        let file = install::file_name(&version);
        let installs = |names: &[&str]| {
            let mut assets = vec![serde_json::json!({ "name": format!("x{}", INSTALLERS[0]) })];
            assets.extend(names.iter().map(|n| serde_json::json!({ "name": n })));
            let json = serde_json::json!([{ "tag_name": "v2.0.0", "prerelease": false, "draft": false, "assets": assets }]);
            newest(
                &Version::new(1, 0, 0),
                Channel::Finished,
                &serde_json::to_vec(&json).unwrap(),
            )
            .unwrap()
            .unwrap()
            .installs
        };
        let signature = format!("{file}.sig");
        assert!(installs(&[&file, &signature]));
        assert!(!installs(&[]) && !installs(&[&file]) && !installs(&[&signature]));
        assert!(!installs(&[
            "Reading-Engine-1.0.0-mac-arm64.app.tar.gz",
            &signature
        ]));
    }

    #[test]
    fn only_a_newer_release_with_an_installer_counts() {
        let file = format!("Reading-Engine{}", INSTALLERS[0]);
        let beta = |n: u32| release(&format!("v1.0.0-beta.{n}"), true, false, &file);
        let newer = |now, all: &[Value]| found(now, all);
        assert_eq!(newer("1.0.0-beta.1", &[beta(1)]), None);
        // By number, not by spelling or by the order in the list.
        assert_eq!(
            newer("1.0.0-beta.1", &[beta(2), beta(10), beta(1)]).as_deref(),
            Some("1.0.0-beta.10")
        );
        let done = release("v1.0.0", false, false, &file);
        assert_eq!(
            newer("1.0.0-beta.2", &[beta(3), done.clone()]).as_deref(),
            Some("1.0.0")
        );
        let next_beta = release("v1.1.0-beta.1", true, false, &file);
        let marked = release("v1.1.0", true, false, &file);
        assert_eq!(newer("1.0.0", &[next_beta, marked, done]), None);
        for not_ready in [
            release("v2.0.0", false, true, &file),
            release("v2.0.0", false, false, "Reading-Engine.sha256"),
            release("../../evil", false, false, &file),
            release("v2", false, false, &file),
        ] {
            assert_eq!(
                newer("1.0.0", std::slice::from_ref(&not_ready)),
                None,
                "{not_ready}"
            );
        }
    }

    #[test]
    fn the_notice_opens_this_project_and_an_unreadable_answer_is_an_error() {
        let json = serde_json::to_vec(&[release(
            "v9.0.0",
            false,
            false,
            &format!("x{}", INSTALLERS[0]),
        )]);
        let found = newest(&Version::new(1, 0, 0), Channel::Finished, &json.unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(found.url, format!("{PAGE}v9.0.0"));
        assert!(newest(&Version::new(1, 0, 0), Channel::Finished, b"<html>").is_err());
    }
}
