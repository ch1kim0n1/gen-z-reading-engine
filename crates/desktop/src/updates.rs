//! Tells the learner that a newer version is out (ADR 0016). It downloads and
//! installs nothing: the notice opens the release page in the browser.

use semver::Version;

use super::outside::{Service, get, is_on};
use super::*;

// shortcut: one page of 100; a finished version behind 100 newer betas would be missed.
pub(crate) const RELEASES: &str =
    "https://api.github.com/repos/ch1kim0n1/gen-z-reading-engine/releases?per_page=100";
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

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Serialize)]
pub(crate) struct Newer {
    version: String,
    url: String,
}

/// The newest release above `current`. Someone on a beta hears of betas;
/// someone on a finished version hears only of finished versions.
fn newest(current: &Version, json: &[u8]) -> CmdResult<Option<Newer>> {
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
        .filter(|(r, v)| !current.pre.is_empty() || (!r.prerelease && v.pre.is_empty()))
        .map(|(_, v)| v)
        .filter(|v| v > current)
        .max()
        .map(|v| Newer {
            url: format!("{PAGE}v{v}"),
            version: v.to_string(),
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
        if !is_on(&*shared.storage()?, Service::Github)? {
            return Ok(None);
        }
        let json = get(&shared, Service::Github, RELEASES, "new version", MAX_BYTES)?;
        newest(&app.package_info().version, &json)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn release(tag: &str, prerelease: bool, draft: bool, file: &str) -> Value {
        serde_json::json!({ "tag_name": tag, "prerelease": prerelease, "draft": draft, "assets": [{ "name": file }] })
    }

    fn found(current: &str, releases: &[Value]) -> Option<String> {
        let json = serde_json::to_vec(releases).unwrap();
        newest(&Version::parse(current).unwrap(), &json)
            .unwrap()
            .map(|n| n.version)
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
        let found = newest(&Version::new(1, 0, 0), &json.unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(found.url, format!("{PAGE}v9.0.0"));
        assert!(newest(&Version::new(1, 0, 0), b"<html>").is_err());
    }
}
