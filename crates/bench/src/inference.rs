use std::fs;
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use sha2::Digest;

use crate::InferenceMode;

const PROMPT: &str = "Reply with exactly: foundation ready";
const EXPECTED: &str = "foundation ready";

#[derive(Debug, thiserror::Error)]
pub enum InferenceBenchError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("http error: {0}")]
    Http(#[from] ureq::Error),
    #[error("invalid model path: {0}")]
    InvalidModel(String),
    #[error("backend did not become ready")]
    BackendNotReady,
    #[error("inference output did not contain expected text")]
    UnexpectedOutput,
    #[error("invalid digest: {0}")]
    Digest(#[from] hex::FromHexError),
}

pub type Result<T> = std::result::Result<T, InferenceBenchError>;

pub fn run(mode: InferenceMode, model: PathBuf, iterations: usize, output: PathBuf) -> Result<()> {
    validate_model(&model)?;
    if iterations == 0 {
        return Err(InferenceBenchError::InvalidModel(
            "iterations must be positive".to_string(),
        ));
    }
    let checksum = sha256_file(&model)?;
    let report = match mode {
        InferenceMode::LlamaCli => bench_cli(&model, iterations, &checksum)?,
        InferenceMode::LlamaServer => bench_server(&model, iterations, &checksum)?,
    };
    write_report(&output, &report)?;
    println!("wrote {}", output.display());
    Ok(())
}

fn validate_model(model: &Path) -> Result<()> {
    if !model.is_file() {
        return Err(InferenceBenchError::InvalidModel(format!(
            "{} is not a regular file",
            model.display()
        )));
    }
    if model.extension().and_then(|value| value.to_str()) != Some("gguf") {
        return Err(InferenceBenchError::InvalidModel(
            "only .gguf model files are accepted by this spike".to_string(),
        ));
    }
    Ok(())
}

fn bench_cli(model: &Path, iterations: usize, checksum: &str) -> Result<serde_json::Value> {
    let mut samples = Vec::new();
    for _ in 0..iterations {
        let started = Instant::now();
        let output = Command::new("llama-cli")
            .arg("-m")
            .arg(model)
            .arg("-p")
            .arg(PROMPT)
            .arg("-n")
            .arg("16")
            .arg("--no-display-prompt")
            .arg("--single-turn")
            .arg("--simple-io")
            .arg("--no-show-timings")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()?;
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() || !stdout.contains(EXPECTED) {
            return Err(InferenceBenchError::UnexpectedOutput);
        }
        samples.push(json!({
            "wall_ms": elapsed_ms,
            "output_verified": true,
            "process_exit": output.status.code(),
        }));
    }
    Ok(json!({
        "schema_version": 1,
        "benchmark": "inference-backend",
        "backend": "llama.cpp llama-cli subprocess",
        "model": redacted_model_name(model),
        "model_sha256": checksum,
        "hardware": hardware_json(),
        "iterations": iterations,
        "samples": samples,
        "summary": summarize_wall_times(&samples),
        "limitations": ["process startup and model load included in every sample", "stdout parsing is brittle", "not a final model selection"]
    }))
}

fn bench_server(model: &Path, iterations: usize, checksum: &str) -> Result<serde_json::Value> {
    let port = unused_port()?;
    let mut child = ChildGuard::new(
        Command::new("llama-server")
            .arg("-m")
            .arg(model)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("-c")
            .arg("2048")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    wait_for_server(port)?;
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    let mut samples = Vec::new();
    for _ in 0..iterations {
        let body = json!({
            "model": "local",
            "messages": [{"role":"user","content":PROMPT}],
            "max_tokens": 16,
            "temperature": 0
        });
        let started = Instant::now();
        let response: serde_json::Value =
            ureq::post(&url).send_json(&body)?.body_mut().read_json()?;
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let content = response
            .pointer("/choices/0/message/content")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if !content.contains(EXPECTED) {
            return Err(InferenceBenchError::UnexpectedOutput);
        }
        samples.push(json!({
            "wall_ms": elapsed_ms,
            "output_verified": true,
            "usage": response.get("usage").cloned().unwrap_or(serde_json::Value::Null),
            "timings": response.get("timings").cloned().unwrap_or(serde_json::Value::Null),
        }));
    }
    child.kill_and_wait();
    Ok(json!({
        "schema_version": 1,
        "benchmark": "inference-backend",
        "backend": "llama.cpp llama-server localhost OpenAI-compatible API",
        "model": redacted_model_name(model),
        "model_sha256": checksum,
        "hardware": hardware_json(),
        "iterations": iterations,
        "samples": samples,
        "summary": summarize_wall_times(&samples),
        "limitations": ["server startup excluded after readiness", "localhost loopback only", "not a final model selection"]
    }))
}

fn redacted_model_name(model: &Path) -> String {
    model
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("redacted-local-model")
        .to_string()
}

fn summarize_wall_times(samples: &[serde_json::Value]) -> serde_json::Value {
    let mut values: Vec<f64> = samples
        .iter()
        .filter_map(|sample| sample.get("wall_ms").and_then(|value| value.as_f64()))
        .collect();
    values.sort_by(f64::total_cmp);
    let mean = values.iter().sum::<f64>() / values.len().max(1) as f64;
    let p95 = percentile(&values, 0.95);
    json!({
        "mean_wall_ms": mean,
        "p95_wall_ms": p95,
        "min_wall_ms": values.first().copied().unwrap_or_default(),
        "max_wall_ms": values.last().copied().unwrap_or_default(),
    })
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() - 1) as f64 * fraction).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn wait_for_server(port: u16) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let url = format!("http://127.0.0.1:{port}/health");
    while Instant::now() < deadline {
        if ureq::get(&url).call().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(InferenceBenchError::BackendNotReady)
}

fn unused_port() -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

struct ChildGuard {
    child: Child,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child }
    }

    fn kill_and_wait(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        self.kill_and_wait();
    }
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn hardware_json() -> serde_json::Value {
    let system = sysinfo::System::new_all()
        .or_else(|_| sysinfo::System::new())
        .ok();
    json!({
        "os": sysinfo::System::os_version().unwrap_or_else(|_| "unknown".to_string()),
        "kernel": sysinfo::System::kernel_version().unwrap_or_else(|_| "unknown".to_string()),
        "arch": std::env::consts::ARCH,
        "cpu_count": system.as_ref().map(|value| value.cpus().len()).unwrap_or(0),
        "cpu_brand": system
            .as_ref()
            .and_then(|value| value.cpus().first().map(|cpu| cpu.brand()))
            .unwrap_or("unknown"),
        "total_memory_bytes": system.as_ref().map(|value| value.total_memory()).unwrap_or(0),
    })
}

fn write_report(path: &Path, value: &serde_json::Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(value)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn rejects_non_gguf_model_path() {
        let temp = TempDir::new().expect("temp");
        let path = temp.path().join("model.bin");
        fs::write(&path, b"not a gguf").expect("write");
        assert!(matches!(
            validate_model(&path),
            Err(InferenceBenchError::InvalidModel(_))
        ));
    }

    #[test]
    fn missing_model_is_rejected() {
        assert!(matches!(
            validate_model(Path::new("/definitely/missing/model.gguf")),
            Err(InferenceBenchError::InvalidModel(_))
        ));
    }

    #[test]
    fn percentile_handles_single_sample() {
        assert_eq!(percentile(&[42.0], 0.95), 42.0);
    }

    #[test]
    fn report_model_name_is_redacted_to_file_name() {
        assert_eq!(
            redacted_model_name(Path::new("/Users/example/models/example.gguf")),
            "example.gguf"
        );
    }
}
