//! Drawing through the learner's own Codex CLI (ADR 0008), signed in with
//! their ChatGPT account: no API key, billed to their plan. Each drawing is
//! one `codex exec` run in an empty folder, read-only, with every tool off
//! except image generation, so storyboard text (written from the book) can't
//! steer it into reading or sending anything else.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

/// Codex agent runs take longer than API calls.
const TIMEOUT: Duration = Duration::from_secs(600);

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

pub(crate) struct Cli {
    path: PathBuf,
    /// The login shell's PATH: Codex is a Node script and the app, opened
    /// from Finder, has no `node` on its own PATH.
    env_path: String,
}

/// Codex, if the learner's login shell can find it.
pub(crate) fn find() -> Option<Cli> {
    let out = Command::new("/bin/zsh")
        .args([
            "-ilc",
            r#"printf '\nGZRE_CODEX=%s\nGZRE_PATH=%s\n' "$(command -v codex)" "$PATH""#,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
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
        c.env("PATH", &self.env_path).stdin(Stdio::null());
        c
    }

    /// Whether Codex has a ChatGPT sign-in ("Logged in using ChatGPT").
    pub(crate) fn signed_in(&self) -> bool {
        self.command()
            .args(["login", "status"])
            .output()
            .map(|o| {
                let all = format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                );
                o.status.success() && all.contains("Logged in")
            })
            .unwrap_or(false)
    }
}

fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".codex")))
}

fn extension(image: &[u8]) -> &'static str {
    if image.starts_with(b"\x89PNG") {
        "png"
    } else if image.len() > 12 && &image[8..12] == b"WEBP" {
        "webp"
    } else {
        "jpg"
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
                .is_some_and(|x| x == "png" || x == "webp" || x == "jpg")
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
    let run = std::env::temp_dir().join(format!(
        "gzre-codex-{}",
        &hex::encode(Sha256::digest(prompt.as_bytes()))[..16]
    ));
    let _ = std::fs::remove_dir_all(&run);
    std::fs::create_dir_all(&run).map_err(|e| e.to_string())?;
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
    cmd.arg("-C").arg(&run);
    if let Some(image) = reference {
        let file = run.join(format!("cast.{}", extension(image)));
        std::fs::write(&file, image).map_err(|e| e.to_string())?;
        cmd.arg("-i").arg(&file);
    }
    // `-i` takes several files: `--` keeps the prompt from being read as one.
    cmd.arg("--").arg(format!(
        "Use your image generation tool once to draw the image described below as {shape}. \
         Draw it exactly as described. Reply with only the word done.\n\n{prompt}"
    ));
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start Codex: {e}"))?;
    // Read stdout on its own thread so a full pipe never stalls the run.
    let mut stdout = child.stdout.take().ok_or("Codex gave no output.")?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let mut stderr = child.stderr.take().ok_or("Codex gave no output.")?;
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&run);
            return Err("Codex took more than 10 minutes and was stopped.".into());
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let _ = std::fs::remove_dir_all(&run);
    let (thread, last) = read_events(&reader.join().unwrap_or_default());
    let errors = errors.join().unwrap_or_default();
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
        assert_eq!(extension(b"\xff\xd8\xff"), "jpg");
    }
}
