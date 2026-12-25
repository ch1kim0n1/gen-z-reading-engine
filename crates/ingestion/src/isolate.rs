//! Books are parsed in a child process (ADR 0024). The app starts its own
//! binary again with the argument `parse`, sends the file's bytes to it and
//! reads the result back. A fault or a runaway file ends the child, not the app.
//! The child gets no library, no key and, on macOS and Windows, no network and
//! no writes.
//!
//! ponytail: one child for each request. Keep one running for an open book if
//! turning pages feels slow.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(not(windows))]
use std::process::Stdio;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{ImportedDocument, IngestionError, IngestionLimits, IngestionResult, PdfiumEngine};

static WORKER: OnceLock<PathBuf> = OnceLock::new();

/// From now on this process parses nothing itself: it starts `exe parse`.
/// `exe` has to call [`run_worker`] when it gets that argument.
pub fn isolate(exe: PathBuf) {
    let _ = WORKER.set(exe);
}

pub(crate) fn worker() -> Option<&'static Path> {
    WORKER.get().map(PathBuf::as_path)
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub(crate) enum Job {
    Pdf(IngestionLimits),
    Epub(IngestionLimits),
    EpubCover,
    Page { index: usize, max: u32 },
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Reply {
    Document(Box<ImportedDocument>),
    /// The bytes follow the line, if the book has a cover.
    Cover(bool),
    /// RGB pixels follow the line.
    Page {
        width: u32,
        height: u32,
    },
}

/// [`IngestionError`] as it crosses the pipe.
#[derive(Serialize, Deserialize)]
enum Failure {
    TooLarge(u64, u64),
    Unsupported,
    Malformed(String),
    Encrypted,
    Parser(String),
    Engine(String),
}

impl From<IngestionError> for Failure {
    fn from(e: IngestionError) -> Self {
        match e {
            IngestionError::InputTooLarge { size, limit } => Self::TooLarge(size, limit),
            IngestionError::UnsupportedFormat => Self::Unsupported,
            IngestionError::Malformed(m) => Self::Malformed(m),
            IngestionError::Encrypted => Self::Encrypted,
            IngestionError::Parser(m) => Self::Parser(m),
            IngestionError::EngineUnavailable(m) => Self::Engine(m),
            IngestionError::Io(e) => Self::Parser(e.to_string()),
        }
    }
}

impl From<Failure> for IngestionError {
    fn from(f: Failure) -> Self {
        match f {
            Failure::TooLarge(size, limit) => Self::InputTooLarge { size, limit },
            Failure::Unsupported => Self::UnsupportedFormat,
            Failure::Malformed(m) => Self::Malformed(m),
            Failure::Encrypted => Self::Encrypted,
            Failure::Parser(m) => Self::Parser(m),
            Failure::Engine(m) => Self::EngineUnavailable(m),
        }
    }
}

/// The child: one job from standard input, one answer to standard output.
pub fn run_worker() {
    end_with_the_app();
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() {
        return;
    }
    let (head, body) = match work(&input) {
        Ok((reply, body)) => (Ok(reply), body),
        Err(e) => (Err(Failure::from(e)), Vec::new()),
    };
    let mut out = std::io::stdout().lock();
    if serde_json::to_writer(&mut out, &head).is_ok() {
        let _ = out.write_all(b"\n").and_then(|()| out.write_all(&body));
        let _ = out.flush();
    }
}

/// The limits are kept by the app. If it quits or restarts, nothing would keep
/// them, so the child ends itself.
fn end_with_the_app() {
    std::thread::spawn(|| {
        let started = Instant::now();
        #[cfg(unix)]
        let parent = std::os::unix::process::parent_id();
        while started.elapsed() < Duration::from_secs(660) {
            #[cfg(unix)]
            if std::os::unix::process::parent_id() != parent {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        std::process::exit(2);
    });
}

/// How many children run at once. A full library shelf asks for every cover
/// together, and each child holds its own copy of a book.
struct Gate {
    free: Mutex<usize>,
    freed: Condvar,
}

/// Imports and pages wait apart, so a long import does not hold up reading.
static IMPORTS: Gate = Gate::new(1);
static PICTURES: Gate = Gate::new(2);

impl Gate {
    const fn new(free: usize) -> Self {
        Self {
            free: Mutex::new(free),
            freed: Condvar::new(),
        }
    }

    fn enter(&self) -> Pass<'_> {
        let mut free = self.free.lock().unwrap_or_else(|p| p.into_inner());
        while *free == 0 {
            free = self.freed.wait(free).unwrap_or_else(|p| p.into_inner());
        }
        *free -= 1;
        Pass(self)
    }
}

struct Pass<'a>(&'a Gate);

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().unwrap_or_else(|p| p.into_inner()) += 1;
        self.0.freed.notify_one();
    }
}

fn split_line(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = bytes.iter().position(|&b| b == b'\n')?;
    Some((&bytes[..end], &bytes[end + 1..]))
}

fn work(input: &[u8]) -> IngestionResult<(Reply, Vec<u8>)> {
    let unreadable = || IngestionError::Parser("unreadable request".into());
    let (line, bytes) = split_line(input).ok_or_else(unreadable)?;
    let job: Job = serde_json::from_slice(line).map_err(|_| unreadable())?;
    Ok(match job {
        Job::Pdf(limits) => {
            let engine = PdfiumEngine::shared()?;
            let document = crate::parse_pdf(&engine, bytes, &limits)?;
            (Reply::Document(Box::new(document)), Vec::new())
        }
        Job::Epub(limits) => {
            let document = crate::parse_epub(bytes, &limits)?;
            (Reply::Document(Box::new(document)), Vec::new())
        }
        Job::EpubCover => match crate::epub_cover(bytes)? {
            Some(cover) => (Reply::Cover(true), cover),
            None => (Reply::Cover(false), Vec::new()),
        },
        Job::Page { index, max } => {
            let engine = PdfiumEngine::shared()?;
            let page = crate::rasterize_pdf_page(&engine, bytes, index, max)?;
            let (width, height) = page.dimensions();
            (Reply::Page { width, height }, page.into_raw())
        }
    })
}

/// What one job may take before its process is ended.
struct Bounds {
    time: Duration,
    memory: u64,
}

const MAX_MEMORY: u64 = 4 << 30;
/// Far more than 100 MiB of text or one page of pixels needs.
const MAX_REPLY: u64 = 1 << 30;

/// Run `job` on `bytes` in the child.
pub(crate) fn send(exe: &Path, job: Job, bytes: &[u8]) -> IngestionResult<(Reply, Vec<u8>)> {
    let (seconds, gate) = match job {
        Job::Pdf(_) | Job::Epub(_) => (600, &IMPORTS),
        Job::EpubCover | Job::Page { .. } => (60, &PICTURES),
    };
    // Waiting here does not count against the time limit.
    let _pass = gate.enter();
    let mut command = command(exe);
    command.arg("parse");
    let bounds = Bounds {
        time: Duration::from_secs(seconds),
        memory: MAX_MEMORY,
    };
    let mut request =
        serde_json::to_vec(&job).map_err(|e| IngestionError::Parser(e.to_string()))?;
    request.push(b'\n');
    let out = run(command, &request, bytes, bounds)?;
    let stopped = || IngestionError::Parser("the reader stopped on this file".into());
    let (line, body) = split_line(&out).ok_or_else(stopped)?;
    let head: Result<Reply, Failure> = serde_json::from_slice(line).map_err(|_| stopped())?;
    Ok((head?, body.to_vec()))
}

#[cfg(not(windows))]
fn start(mut command: Command, _: &Bounds) -> std::io::Result<std::process::Child> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(windows)]
fn start(command: Command, bounds: &Bounds) -> std::io::Result<crate::jail::Child> {
    crate::jail::start(&command, bounds.memory)
}

fn run(command: Command, request: &[u8], bytes: &[u8], bounds: Bounds) -> IngestionResult<Vec<u8>> {
    let mut child = start(command, &bounds)?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    std::thread::scope(|scope| {
        // Both ways at once, so neither side waits on a full pipe.
        scope.spawn(move || {
            if let Some(mut to) = stdin {
                let _ = to.write_all(request).and_then(|()| to.write_all(bytes));
            }
        });
        let reader = scope.spawn(move || {
            let mut out = Vec::new();
            if let Some(from) = stdout {
                let _ = from.take(MAX_REPLY).read_to_end(&mut out);
            }
            out
        });
        let pid = sysinfo::Pid::from_u32(child.id());
        let mut system = sysinfo::System::new();
        let started = Instant::now();
        let mut looked = Instant::now();
        let ended = loop {
            if let Some(status) = child.try_wait()? {
                break Ok(status);
            }
            if started.elapsed() > bounds.time {
                break Err("reading this file took too long");
            }
            if looked.elapsed() > Duration::from_millis(250) {
                looked = Instant::now();
                if let Ok(system) = &mut system {
                    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
                    if system
                        .process(pid)
                        .is_some_and(|p| p.memory() > bounds.memory)
                    {
                        break Err("reading this file took too much memory");
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        if ended.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let out = reader.join().unwrap_or_default();
        match ended {
            Ok(status) if status.success() => Ok(out),
            Ok(_) => Err(IngestionError::Parser(
                "the reader stopped on this file".into(),
            )),
            Err(why) => Err(IngestionError::Parser(why.into())),
        }
    })
}

/// On Windows `jail` puts it in a sandbox when it starts.
#[cfg(not(target_os = "macos"))]
fn command(exe: &Path) -> Command {
    Command::new(exe)
}

/// Under a sandbox: no network, no writes, no other programs, no system
/// services (so no keychain, clipboard or opening of links), and nothing read
/// from user folders but the program, the PDF library and fonts.
// shortcut: sandbox-exec is marked deprecated by Apple. It still ships; if it
// goes, the process boundary stays and this becomes a plain Command.
#[cfg(target_os = "macos")]
fn command(exe: &Path) -> Command {
    let mut command = Command::new("/usr/bin/sandbox-exec");
    command.arg("-p").arg(profile(exe)).arg(exe);
    command.env_clear();
    for name in ["HOME", "TMPDIR", "GZRE_PDFIUM_PATH"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

#[cfg(target_os = "macos")]
fn profile(exe: &Path) -> String {
    // The sandbox compares real paths.
    let quote = |path: &Path| {
        let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let text = real
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        format!("(subpath \"{text}\")")
    };
    let library = crate::pdf::default_library_path();
    let mut allowed: Vec<String> = [exe.parent(), library.parent()]
        .into_iter()
        .flatten()
        .map(quote)
        .collect();
    let mut denied = vec![quote(Path::new("/Users")), quote(Path::new("/Volumes"))];
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        denied.push(quote(&home));
        allowed.push(quote(&home.join("Library/Fonts")));
    }
    let program = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    let program = program
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!(
        "(version 1)(allow default)(deny network*)(deny file-write*)\
         (deny mach-lookup)(deny appleevent-send)(deny lsopen)(deny process-fork)\
         (deny process-exec)(allow process-exec (literal \"{program}\"))\
         (deny signal)(allow signal (target self))\
         (deny file-read* {})(allow file-read-metadata)(allow file-read* {})",
        denied.join(" "),
        allowed.join(" ")
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    fn bounds(ms: u64) -> Bounds {
        Bounds {
            time: Duration::from_millis(ms),
            memory: MAX_MEMORY,
        }
    }

    #[test]
    fn a_child_that_hangs_or_dies_is_an_error_not_a_wait() {
        let big = vec![0u8; 8 << 20];
        let slow = run(shell("sleep 30"), b"x\n", &big, bounds(200)).unwrap_err();
        assert!(slow.to_string().contains("too long"), "{slow}");
        let dead = run(shell("kill -9 $$"), b"x\n", &big, bounds(5000)).unwrap_err();
        assert!(dead.to_string().contains("stopped"), "{dead}");
        // Reads and writes more than a pipe holds, at once.
        let echo = run(shell("cat"), b"x\n", &big, bounds(20_000)).unwrap();
        assert_eq!(echo.len(), big.len() + 2);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_sandbox_writes_nothing_reads_no_home_file_and_has_no_network() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        let secret = home.join(format!(".gzre-sandbox-check-{}", std::process::id()));
        std::fs::write(&secret, "private").unwrap();
        // Each program is the one the sandbox was made for; it may start no other.
        let tried = |program: &str, args: &[&str]| {
            let mut sandboxed = command(Path::new(program));
            sandboxed.args(args).status().unwrap().success()
        };
        let path = secret.to_str().unwrap();
        let read = tried("/bin/cat", &[path]);
        let write = tried("/usr/bin/touch", &[path]);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        let network = tried("/usr/bin/nc", &["-z", "-w", "2", "127.0.0.1", &port]);
        let starts = tried("/usr/bin/env", &["/usr/bin/true"]);
        let runs = tried("/usr/bin/true", &[]);
        std::fs::remove_file(&secret).unwrap();
        assert!(
            runs && !read && !write && !network && !starts,
            "{runs} {read} {write} {network} {starts}"
        );
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    const CHILD: &str = "isolate::windows_tests::the_child";

    /// What the tests below run in the sandbox. The words after the name of
    /// this test say what to try; the exit code is the answer.
    #[test]
    #[ignore = "started by the tests after it"]
    fn the_child() {
        let words: Vec<String> = std::env::args().skip_while(|a| a != "--").skip(1).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let worked = match words[..] {
            ["runs"] => true,
            ["hangs"] => loop {
                std::thread::sleep(Duration::from_secs(1));
            },
            ["dies"] => std::process::abort(),
            ["echoes"] => {
                std::io::copy(&mut std::io::stdin(), &mut std::io::stdout()).unwrap();
                true
            }
            ["grows"] => {
                let much = vec![1u8; 256 << 20];
                std::hint::black_box(&much).len() > 1
            }
            ["reads", path] => std::fs::read(path).is_ok(),
            ["writes", path] => std::fs::write(path, "x").is_ok(),
            ["connects", port] => {
                std::net::TcpStream::connect(("127.0.0.1", port.parse().unwrap())).is_ok()
            }
            ["starts"] => Command::new("C:/Windows/System32/whoami.exe")
                .status()
                .is_ok(),
            _ => return,
        };
        std::process::exit(if worked { 0 } else { 7 });
    }

    fn child(words: &[&str]) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--ignored", "--exact", "--nocapture", CHILD, "--"]);
        command.args(words);
        command
    }

    fn bounds(ms: u64) -> Bounds {
        Bounds {
            time: Duration::from_millis(ms),
            memory: MAX_MEMORY,
        }
    }

    #[test]
    fn a_child_that_hangs_or_dies_is_an_error_not_a_wait() {
        let big = vec![0u8; 8 << 20];
        let slow = run(child(&["hangs"]), b"x\n", &big, bounds(1000)).unwrap_err();
        assert!(slow.to_string().contains("too long"), "{slow}");
        let dead = run(child(&["dies"]), b"x\n", &big, bounds(20_000)).unwrap_err();
        assert!(dead.to_string().contains("stopped"), "{dead}");
        // Reads and writes more than a pipe holds, at once.
        let echo = run(child(&["echoes"]), b"x\n", &big, bounds(20_000)).unwrap();
        assert!(echo.len() >= big.len() + 2);
        // Past its memory it ends by itself.
        let little = Bounds {
            memory: 64 << 20,
            ..bounds(20_000)
        };
        assert!(run(child(&["grows"]), b"", b"", little).is_err());
        assert!(run(child(&["grows"]), b"", b"", bounds(20_000)).is_ok());
    }

    #[test]
    fn children_that_start_together_all_run() {
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..5 {
                        run(child(&["runs"]), b"", b"", bounds(20_000)).unwrap();
                    }
                });
            }
        });
    }

    #[test]
    fn the_sandbox_writes_nothing_reads_no_home_file_and_has_no_network() {
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let secret = home.join(format!(".gzre-sandbox-check-{}", std::process::id()));
        std::fs::write(&secret, "private").unwrap();
        let path = secret.to_str().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        let tries: [&[&str]; 5] = [
            &["runs"],
            &["reads", path],
            &["writes", path],
            &["connects", &port],
            &["starts"],
        ];
        let inside = tries.map(|words| run(child(words), b"", b"", bounds(20_000)).is_ok());
        // The same tries work without the sandbox, so they prove something.
        let outside = tries.map(|words| child(words).output().unwrap().status.success());
        std::fs::remove_file(&secret).unwrap();
        assert_eq!(outside, [true; 5]);
        assert_eq!(inside, [true, false, false, false, false]);
    }
}
