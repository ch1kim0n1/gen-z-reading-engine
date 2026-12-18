//! Drawing through the learner's own Codex CLI (ADR 0008), signed in with
//! their ChatGPT account: no API key, billed to their plan. Each drawing is
//! one `codex exec` run in an empty folder, read-only, with every tool off
//! except image generation, so storyboard text (written from the book) can't
//! steer it into reading or sending anything else.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Codex agent runs take longer than API calls.
const TIMEOUT: Duration = Duration::from_secs(600);
/// Finding Codex runs the login shell, which runs the learner's rc files.
const QUICK: Duration = Duration::from_secs(10);

/// Tools Codex turns off for a drawing. Image generation goes through its
/// code-mode host, so that one stays on.
const OFF: [&str; 11] = [
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "memories",
    "multi_agent",
    "hooks",
    "view_image",
];

/// A new empty folder for one run, removed when dropped, on every path out.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gzre-codex-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run to the end or until `limit`, then kill it. Output goes to files, not
/// pipes, so a helper process that keeps a pipe open can't stall the read.
fn run(
    mut cmd: Command,
    dir: &Path,
    limit: Duration,
) -> Result<(ExitStatus, String, String), String> {
    let out = dir.join("stdout");
    let err = dir.join("stderr");
    let file = |p: &Path| std::fs::File::create(p).map_err(|e| e.to_string());
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(file(&out)?)
        .stderr(file(&err)?)
        .spawn()
        .map_err(|e| {
            format!(
                "Couldn't start {}: {e}",
                cmd.get_program().to_string_lossy()
            )
        })?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("stopped after {} seconds", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let read =
        |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    Ok((status, read(&out), read(&err)))
}

pub(crate) struct Cli {
    path: PathBuf,
    /// The login shell's PATH: Codex is a Node script and the app, opened
    /// from Finder, has no `node` on its own PATH.
    env_path: String,
}

/// Codex, if the learner's login shell finds it within a few seconds.
/// Blocking: call it off the async runtime and without the storage lock.
pub(crate) fn find() -> Option<Cli> {
    let dir = Scratch::new().ok()?;
    let mut cmd = Command::new("/bin/zsh");
    cmd.args([
        "-ilc",
        r#"printf '\nGZRE_CODEX=%s\nGZRE_PATH=%s\n' "$(command -v codex)" "$PATH""#,
    ]);
    let (_, text, _) = run(cmd, &dir.0, QUICK).ok()?;
    let field = |name: &str| {
        text.lines()
            .rev()
            .find_map(|l| l.strip_prefix(name))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let path = PathBuf::from(field("GZRE_CODEX=")?);
    path.is_file().then(|| Cli {
        path,
        env_path: field("GZRE_PATH=").unwrap_or_default(),
    })
}

impl Cli {
    fn command(&self) -> Command {
        let mut c = Command::new(&self.path);
        c.env("PATH", &self.env_path);
        c
    }

    /// Whether Codex has a ChatGPT sign-in ("Logged in using ChatGPT").
    pub(crate) fn signed_in(&self) -> bool {
        let Ok(dir) = Scratch::new() else {
            return false;
        };
        let mut cmd = self.command();
        cmd.args(["login", "status"]);
        run(cmd, &dir.0, QUICK)
            .map(|(status, out, err)| {
                status.success() && format!("{out}{err}").contains("Logged in")
            })
            .unwrap_or(false)
    }
}

fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".codex")))
}

/// The image type from its first bytes: Codex answers PNG, the API WebP.
pub(crate) fn extension(image: &[u8]) -> &'static str {
    if image.starts_with(b"\x89PNG") {
        "png"
    } else if image.len() > 12 && &image[8..12] == b"WEBP" {
        "webp"
    } else {
        "jpeg"
    }
}

/// What a run said: its thread id and its last message.
fn read_events(jsonl: &str) -> (Option<String>, Option<String>) {
    let mut thread = None;
    let mut last = None;
    for line in jsonl.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match v["type"].as_str() {
            Some("thread.started") => thread = v["thread_id"].as_str().map(str::to_string),
            Some("item.completed") if v["item"]["type"] == "agent_message" => {
                last = v["item"]["text"].as_str().map(str::to_string)
            }
            _ => {}
        }
    }
    (thread, last)
}

fn newest_image(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x == "png" || x == "webp" || x == "jpg" || x == "jpeg")
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// One drawing. `size` is the API's "WxH"; Codex gets it as a shape.
pub(crate) fn draw(
    cli: &Cli,
    prompt: &str,
    size: &str,
    reference: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    let shape = if size.starts_with("1024x1536") {
        "a portrait image, 2:3"
    } else {
        "a landscape image, 3:2"
    };
    let scratch = Scratch::new()?;
    // Codex works in an empty folder of its own; its output files sit next to it.
    let work = scratch.0.join("work");
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut cmd = cli.command();
    cmd.args([
        "exec",
        "--json",
        "--ephemeral",
        "--skip-git-repo-check",
        "--ignore-user-config",
        "--ignore-rules",
        "-s",
        "read-only",
        "-c",
        "web_search=\"disabled\"",
        "--enable",
        "image_generation",
    ]);
    for f in OFF {
        cmd.args(["--disable", f]);
    }
    cmd.arg("-C").arg(&work);
    if let Some(image) = reference {
        let file = work.join(format!("cast.{}", extension(image)));
        std::fs::write(&file, image).map_err(|e| e.to_string())?;
        cmd.arg("-i").arg(&file);
    }
    // `-i` takes several files: `--` keeps the prompt from being read as one.
    cmd.arg("--").arg(format!(
        "Use your image generation tool once to draw the image described below as {shape}. \
         Draw it exactly as described. Reply with only the word done.\n\n{prompt}"
    ));
    let (status, events, errors) = run(cmd, &scratch.0, TIMEOUT).map_err(|e| {
        if e.starts_with("stopped") {
            format!("Codex took too long and was {e}.")
        } else {
            e
        }
    })?;
    let (thread, last) = read_events(&events);
    let said = last
        .or_else(|| {
            errors
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with("Reading additional input"))
                .map(str::to_string)
        })
        .unwrap_or_else(|| "no message".into());
    let image = thread
        .and_then(|t| newest_image(&codex_home()?.join("generated_images").join(t)))
        .ok_or_else(|| {
            if status.success() {
                format!("Codex didn't draw the page. It said: {said}")
            } else {
                format!("Codex stopped with an error. It said: {said}")
            }
        })?;
    std::fs::read(image).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_give_the_thread_and_last_message() {
        let jsonl = r#"{"type":"thread.started","thread_id":"t-1"}
{"type":"item.completed","item":{"id":"item_0","type":"error","message":"x"}}
not json
{"type":"item.completed","item":{"id":"item_1","type":"agent_message","text":"Drawing it."}}
{"type":"item.completed","item":{"id":"item_2","type":"agent_message","text":"done"}}"#;
        assert_eq!(
            read_events(jsonl),
            (Some("t-1".into()), Some("done".into()))
        );
        assert_eq!(read_events(""), (None, None));
    }

    #[test]
    fn reference_files_get_their_real_extension() {
        assert_eq!(extension(b"\x89PNG\r\n\x1a\n"), "png");
        assert_eq!(extension(b"RIFF\0\0\0\0WEBPVP8 "), "webp");
        assert_eq!(extension(b"\xff\xd8\xff"), "jpeg");
    }

    #[test]
    fn a_slow_command_is_stopped_and_its_folder_removed() {
        let dir = Scratch::new().unwrap();
        let path = dir.0.clone();
        let mut cmd = Command::new("/bin/sleep");
        cmd.arg("5");
        let started = Instant::now();
        assert!(
            run(cmd, &path, Duration::from_millis(300))
                .unwrap_err()
                .contains("stopped")
        );
        assert!(started.elapsed() < Duration::from_secs(3));
        let mut echo = Command::new("/bin/echo");
        echo.arg("hi");
        assert_eq!(run(echo, &path, QUICK).unwrap().1, "hi\n");
        drop(dir);
        assert!(!path.exists());
    }
}
