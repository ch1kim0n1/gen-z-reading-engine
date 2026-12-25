use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use gzre_domain::{ProviderId, utc_now_iso};
use gzre_storage::{ProviderPolicy, SecretStore, Storage, StorageError, UsageRecord};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Digest;
use url::Url;

pub const LOCAL_PROVIDER: &str = "local-llamacpp";
pub const CLOUD_PROVIDER: &str = "openai-compatible";
pub const VERIFICATION_PROMPT: &str =
    "Reply with exactly these two words and nothing else: foundation ready";
pub const VERIFICATION_EXPECTED: &str = "foundation ready";
const CHAT_ENVELOPE_TOKEN_MARGIN: i64 = 64;
pub const MAX_OUTPUT_TOKENS: u32 = 8192;
/// Whole-request bound so a stalled provider can never hang a caller forever.
/// Generous because a local model writing an 8k-token lesson takes minutes.
pub const CLOUD_TIMEOUT: Duration = Duration::from_secs(600);

pub type InferenceResult<T> = Result<T, InferenceError>;

#[derive(Debug, thiserror::Error)]
pub enum InferenceError {
    #[error("invalid inference request: {0}")]
    InvalidRequest(String),
    #[error("cloud provider `{0}` is not authorized")]
    CloudDenied(String),
    #[error(
        "provider budget exceeded: spent {spent_microusd} micro-USD + estimated {estimated_microusd} micro-USD > budget {budget_microusd} micro-USD"
    )]
    BudgetExceeded {
        spent_microusd: i64,
        estimated_microusd: i64,
        budget_microusd: i64,
    },
    #[error("no BYOK secret is configured for provider `{0}`")]
    MissingSecret(String),
    #[error("invalid cloud configuration: {0}")]
    InvalidCloudConfig(String),
    #[error("local inference backend error: {0}")]
    LocalBackend(String),
    #[error("local model verification failed: {0}")]
    ModelVerification(String),
    #[error("provider transport error: {0}")]
    Transport(#[from] ureq::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundationInferenceSettings {
    pub active_provider: String,
    pub local_model_path: Option<String>,
    pub cloud_base_url: String,
    pub cloud_model: String,
    pub cloud_input_price_microusd_per_million: i64,
    pub cloud_output_price_microusd_per_million: i64,
}

impl Default for FoundationInferenceSettings {
    fn default() -> Self {
        Self {
            active_provider: LOCAL_PROVIDER.to_string(),
            local_model_path: None,
            cloud_base_url: "https://api.openai.com/v1".to_string(),
            cloud_model: String::new(),
            cloud_input_price_microusd_per_million: 0,
            cloud_output_price_microusd_per_million: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub cpu_count: usize,
    pub cpu_brand: String,
    pub total_memory_bytes: u64,
}

impl HardwareProfile {
    pub fn detect() -> Self {
        let system = sysinfo::System::new_all()
            .or_else(|_| sysinfo::System::new())
            .ok();
        Self {
            os: sysinfo::System::os_version().unwrap_or_else(|_| "unknown".to_string()),
            kernel: sysinfo::System::kernel_version().unwrap_or_else(|_| "unknown".to_string()),
            arch: std::env::consts::ARCH.to_string(),
            cpu_count: system.as_ref().map(|value| value.cpus().len()).unwrap_or(0),
            cpu_brand: system
                .as_ref()
                .and_then(|value| value.cpus().first().map(|cpu| cpu.brand().to_string()))
                .unwrap_or_else(|| "unknown".to_string()),
            total_memory_bytes: system
                .as_ref()
                .map(|value| value.total_memory())
                .unwrap_or(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModel {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub likely_compatible: bool,
    pub compatibility_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelScanReport {
    pub root: PathBuf,
    pub models: Vec<LocalModel>,
    pub errors: Vec<String>,
    pub truncated: bool,
}

pub fn scan_models(root: &Path, max_depth: usize, limit: usize) -> ModelScanReport {
    let mut report = ModelScanReport {
        root: root.to_path_buf(),
        models: Vec::new(),
        errors: Vec::new(),
        truncated: false,
    };
    scan_recursive(root, 0, max_depth, limit, &mut report);
    report
        .models
        .sort_by(|left, right| left.file_name.cmp(&right.file_name));
    report
}

fn scan_recursive(
    path: &Path,
    depth: usize,
    max_depth: usize,
    limit: usize,
    report: &mut ModelScanReport,
) {
    if report.models.len() >= limit {
        report.truncated = true;
        return;
    }
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        report
            .errors
            .push(format!("cannot read {}", redacted_path(path)));
        return;
    };
    for entry in entries.flatten() {
        if report.models.len() >= limit {
            report.truncated = true;
            return;
        }
        let entry_path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&entry_path) else {
            report
                .errors
                .push(format!("cannot inspect {}", redacted_path(&entry_path)));
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            scan_recursive(&entry_path, depth + 1, max_depth, limit, report);
        } else if metadata.is_file()
            && entry_path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("gguf"))
        {
            match inspect_model(&entry_path) {
                Ok(model) => report.models.push(model),
                Err(error) => report
                    .errors
                    .push(format!("{}: {error}", redacted_path(&entry_path))),
            }
        }
    }
}

pub fn inspect_model(path: &Path) -> InferenceResult<LocalModel> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(InferenceError::InvalidRequest(
            "local model must be a regular non-symlink file".to_string(),
        ));
    }
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("gguf"))
    {
        return Err(InferenceError::InvalidRequest(
            "local model must use a .gguf extension".to_string(),
        ));
    }
    let hardware = HardwareProfile::detect();
    let size_bytes = metadata.len();
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("model.gguf")
        .to_string();
    let projection_file = file_name.to_ascii_lowercase().starts_with("mmproj");
    let estimated_required = size_bytes.saturating_add(1024 * 1024 * 1024);
    let memory_headroom =
        hardware.total_memory_bytes == 0 || estimated_required <= hardware.total_memory_bytes / 2;
    let likely_compatible = memory_headroom && !projection_file;
    let compatibility_reason = if projection_file {
        "mmproj projection GGUF is not a standalone text-generation model".to_string()
    } else if memory_headroom {
        "GGUF file with estimated memory headroom; inference verification still required"
            .to_string()
    } else {
        format!(
            "estimated requirement {estimated_required} bytes exceeds conservative half-memory budget of {} bytes",
            hardware.total_memory_bytes / 2
        )
    };
    Ok(LocalModel {
        path: path.to_path_buf(),
        file_name,
        size_bytes,
        sha256: sha256_file(path)?,
        likely_compatible,
        compatibility_reason,
    })
}

fn redacted_path(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("redacted-path")
        .to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct InferenceRequest {
    pub provider_id: ProviderId,
    pub model: String,
    pub task_kind: String,
    pub prompt: String,
    pub max_tokens: u32,
    /// 0 for deterministic checks; creative generation (lessons) uses more so
    /// that "regenerate" can actually produce a different result.
    pub temperature: f32,
    /// Ask the provider to enforce a JSON object (`response_format`). Providers
    /// that reject the parameter are retried once without it.
    pub json_mode: bool,
    /// Record ids of the books the prompt is about, for the list of what was sent.
    pub books: Vec<String>,
}

impl InferenceRequest {
    pub fn local(model_path: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            provider_id: ProviderId::local_llamacpp(),
            model: model_path.into(),
            task_kind: "interactive-check".to_string(),
            prompt: prompt.into(),
            max_tokens: 32,
            temperature: 0.0,
            json_mode: false,
            books: vec![],
        }
    }

    pub fn cloud(model: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            provider_id: ProviderId::openai_compatible(),
            model: model.into(),
            task_kind: "interactive-check".to_string(),
            prompt: prompt.into(),
            max_tokens: 32,
            temperature: 0.0,
            json_mode: false,
            books: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub provider_id: String,
    pub model_label: String,
    pub task_kind: String,
    pub output_text: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cost_microusd: i64,
    pub wall_ms: f64,
    pub request_hash: String,
    /// The provider counted `completion_tokens`; otherwise it is the limit asked for.
    #[serde(default)]
    pub tokens_counted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenUsage {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackendResponse {
    pub output_text: String,
    pub usage: Option<TokenUsage>,
    pub wall_ms: f64,
}

pub struct InferenceService<'a> {
    storage: &'a mut Storage,
    secrets: &'a dyn SecretStore,
    local_pool: &'a mut LocalBackendPool,
}

impl<'a> InferenceService<'a> {
    pub fn new(
        storage: &'a mut Storage,
        secrets: &'a dyn SecretStore,
        local_pool: &'a mut LocalBackendPool,
    ) -> Self {
        Self {
            storage,
            secrets,
            local_pool,
        }
    }

    pub fn preflight(
        &mut self,
        request: &InferenceRequest,
        cloud_settings: &FoundationInferenceSettings,
    ) -> InferenceResult<()> {
        validate_request(request)?;
        if request.provider_id.as_str() == LOCAL_PROVIDER {
            return inspect_model_metadata_only(Path::new(&request.model));
        }
        if request.provider_id.as_str() != CLOUD_PROVIDER {
            return Err(InferenceError::InvalidRequest(format!(
                "unsupported provider `{}`",
                request.provider_id
            )));
        }
        let slot = cloud_slot(&cloud_settings.cloud_base_url)?;
        let policy = self
            .storage
            .provider_policy(&slot)?
            .unwrap_or(ProviderPolicy {
                provider_id: slot,
                cloud_allowed: false,
                budget_microusd: 0,
                updated_at: utc_now_iso(),
            });
        if !policy.cloud_allowed {
            let _ = self.storage.audit(
                "permission",
                "cloud inference denied before network for openai-compatible",
            );
            return Err(InferenceError::CloudDenied(request.provider_id.to_string()));
        }
        validate_cloud_settings(cloud_settings)?;
        if cloud_settings.cloud_model != request.model {
            return Err(InferenceError::InvalidCloudConfig(
                "request model does not match configured cloud model".to_string(),
            ));
        }
        let estimated = estimate_cost_microusd(
            estimate_prompt_tokens_upper_bound(&request.prompt),
            i64::from(request.max_tokens),
            cloud_settings.cloud_input_price_microusd_per_million,
            cloud_settings.cloud_output_price_microusd_per_million,
        );
        let spent = self.storage.spent_microusd(&request.provider_id)?;
        if spent.saturating_add(estimated) > policy.budget_microusd {
            let _ = self.storage.audit(
                "budget",
                &format!(
                    "cloud inference denied before network: spent {spent} estimate {estimated} budget {}",
                    policy.budget_microusd
                ),
            );
            return Err(InferenceError::BudgetExceeded {
                spent_microusd: spent,
                estimated_microusd: estimated,
                budget_microusd: policy.budget_microusd,
            });
        }
        Ok(())
    }

    pub fn execute(
        &mut self,
        request: &InferenceRequest,
        cloud_settings: &FoundationInferenceSettings,
    ) -> InferenceResult<InferenceResponse> {
        self.preflight(request, cloud_settings)?;
        let request_hash = request_hash(request);
        if request.provider_id.as_str() == LOCAL_PROVIDER {
            let path = PathBuf::from(&request.model);
            let backend = self.local_pool.execute_json(
                &path,
                &request.prompt,
                request.max_tokens,
                request.json_mode,
            )?;
            let tokens_counted = backend.usage.is_some();
            let usage = backend.usage.unwrap_or(TokenUsage {
                prompt_tokens: estimate_prompt_tokens(&request.prompt),
                completion_tokens: i64::from(request.max_tokens),
            });
            let response = InferenceResponse {
                provider_id: request.provider_id.to_string(),
                model_label: redacted_path(&path),
                task_kind: request.task_kind.clone(),
                output_text: backend.output_text,
                prompt_tokens: usage.prompt_tokens,
                completion_tokens: usage.completion_tokens,
                cost_microusd: 0,
                wall_ms: backend.wall_ms,
                request_hash: request_hash.clone(),
                tokens_counted,
            };
            self.record_usage(&response, &request_hash)?;
            return Ok(response);
        }

        let secret = self
            .secrets
            .provider_secret(&cloud_slot(&cloud_settings.cloud_base_url)?)?
            .ok_or_else(|| InferenceError::MissingSecret(request.provider_id.to_string()))?;
        // Before sending, so a request that fails on the way is listed too.
        if leaves_computer(&cloud_settings.cloud_base_url)? {
            self.storage.log_sent(
                &cloud_host(&cloud_settings.cloud_base_url)?,
                &request.task_kind,
                &request.books,
                request.prompt.chars().count() as u64,
            )?;
        }
        let backend = execute_cloud(request, cloud_settings, &secret)?;
        let tokens_counted = backend.usage.is_some();
        let usage = backend.usage.unwrap_or(TokenUsage {
            prompt_tokens: estimate_prompt_tokens_upper_bound(&request.prompt),
            completion_tokens: i64::from(request.max_tokens),
        });
        let cost = estimate_cost_microusd(
            usage.prompt_tokens,
            usage.completion_tokens,
            cloud_settings.cloud_input_price_microusd_per_million,
            cloud_settings.cloud_output_price_microusd_per_million,
        );
        let response = InferenceResponse {
            provider_id: request.provider_id.to_string(),
            model_label: request.model.clone(),
            task_kind: request.task_kind.clone(),
            output_text: backend.output_text,
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            cost_microusd: cost,
            wall_ms: backend.wall_ms,
            request_hash: request_hash.clone(),
            tokens_counted,
        };
        self.record_usage(&response, &request_hash)?;
        Ok(response)
    }

    fn record_usage(&mut self, response: &InferenceResponse, hash: &str) -> InferenceResult<()> {
        self.storage.record_usage(&UsageRecord {
            id: uuid::Uuid::new_v4().to_string(),
            provider_id: ProviderId::parse(response.provider_id.clone()).map_err(|error| {
                InferenceError::InvalidRequest(format!("invalid response provider id: {error}"))
            })?,
            model_id: response.model_label.clone(),
            task_kind: response.task_kind.clone(),
            prompt_tokens: response.prompt_tokens,
            completion_tokens: response.completion_tokens,
            cost_microusd: response.cost_microusd,
            request_hash: hash.to_string(),
            created_at: utc_now_iso(),
        })?;
        self.storage.audit(
            "inference",
            &format!(
                "provider {} model {} task {} tokens {}/{} cost {} micro-USD",
                response.provider_id,
                response.model_label,
                response.task_kind,
                response.prompt_tokens,
                response.completion_tokens,
                response.cost_microusd
            ),
        )?;
        Ok(())
    }
}

fn validate_request(request: &InferenceRequest) -> InferenceResult<()> {
    if request.prompt.trim().is_empty() {
        return Err(InferenceError::InvalidRequest(
            "prompt cannot be empty".to_string(),
        ));
    }
    if request.prompt.chars().count() > 100_000 {
        return Err(InferenceError::InvalidRequest(
            "prompt exceeds 100k character foundation limit".to_string(),
        ));
    }
    // Lesson generation needs several thousand output tokens.
    if !(1..=MAX_OUTPUT_TOKENS).contains(&request.max_tokens) {
        return Err(InferenceError::InvalidRequest(format!(
            "max_tokens must be between 1 and {MAX_OUTPUT_TOKENS}"
        )));
    }
    if request.model.trim().is_empty() || request.task_kind.trim().is_empty() {
        return Err(InferenceError::InvalidRequest(
            "model and task kind are required".to_string(),
        ));
    }
    Ok(())
}

fn validate_cloud_settings(settings: &FoundationInferenceSettings) -> InferenceResult<()> {
    validate_cloud_base_url(&settings.cloud_base_url)?;
    if settings.cloud_model.trim().is_empty() {
        return Err(InferenceError::InvalidCloudConfig(
            "cloud model is required".to_string(),
        ));
    }
    if settings.cloud_input_price_microusd_per_million <= 0
        || settings.cloud_output_price_microusd_per_million <= 0
    {
        return Err(InferenceError::InvalidCloudConfig(
            "explicit positive input and output prices are required before cloud use".to_string(),
        ));
    }
    Ok(())
}

/// Where the key and the permission for one cloud address are kept, so neither
/// can be used for another address (ADR 0014). Spending is still counted under
/// `CLOUD_PROVIDER`, over all addresses.
pub fn cloud_slot(base_url: &str) -> InferenceResult<ProviderId> {
    let url = validate_cloud_base_url(base_url.trim())?;
    let digest = hex::encode(sha2::Sha256::digest(url.as_str().trim_end_matches('/')));
    Ok(ProviderId::parse(format!("cloud-{}", &digest[..40])).expect("lowercase hex is a valid id"))
}

/// The host a cloud address names, for telling the learner where things go.
pub fn cloud_host(base_url: &str) -> InferenceResult<String> {
    let url = validate_cloud_base_url(base_url.trim())?;
    Ok(url.host_str().unwrap_or_default().to_string())
}

/// Whether requests to this address leave the computer.
pub fn leaves_computer(base_url: &str) -> InferenceResult<bool> {
    Ok(!is_loopback(&cloud_host(base_url)?))
}

fn is_loopback(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

/// Check an API key with the provider's free `GET /models` before saving it.
/// Only a 401/403 counts as a rejected key: some providers have no `/models`
/// route, and an outage shouldn't block saving.
pub fn check_cloud_key(base_url: &str, key: &str) -> InferenceResult<()> {
    validate_cloud_base_url(base_url)?;
    let endpoint = format!("{}/models", base_url.trim_end_matches('/'));
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            // A redirect would take the key to an address the user didn't pick.
            .max_redirects(0)
            .build(),
    );
    // Anthropic's model list wants `x-api-key`; OpenAI-style APIs want Bearer.
    let Ok(response) = agent
        .get(&endpoint)
        .header("Authorization", &format!("Bearer {key}"))
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .call()
    else {
        return Ok(());
    };
    match response.status().as_u16() {
        401 | 403 => Err(InferenceError::InvalidCloudConfig(
            "the provider rejected this API key".to_string(),
        )),
        _ => Ok(()),
    }
}

fn validate_cloud_base_url(value: &str) -> InferenceResult<Url> {
    let url = Url::parse(value).map_err(|error| {
        InferenceError::InvalidCloudConfig(format!("base URL cannot be parsed: {error}"))
    })?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(InferenceError::InvalidCloudConfig(
            "base URL must not contain credentials".to_string(),
        ));
    }
    let Some(host) = url.host_str() else {
        return Err(InferenceError::InvalidCloudConfig(
            "base URL requires a host".to_string(),
        ));
    };
    if url.scheme() != "https" && !(url.scheme() == "http" && is_loopback(host)) {
        return Err(InferenceError::InvalidCloudConfig(
            "cloud base URL must use HTTPS; HTTP is allowed only for loopback tests".to_string(),
        ));
    }
    Ok(url)
}

fn estimate_prompt_tokens(prompt: &str) -> i64 {
    (prompt.chars().count() as i64 / 4).max(1)
}

fn estimate_prompt_tokens_upper_bound(prompt: &str) -> i64 {
    i64::try_from(prompt.len())
        .unwrap_or(i64::MAX)
        .saturating_add(CHAT_ENVELOPE_TOKEN_MARGIN)
        .max(1)
}

fn estimate_cost_microusd(
    prompt_tokens: i64,
    completion_tokens: i64,
    input_price_per_million: i64,
    output_price_per_million: i64,
) -> i64 {
    let input = (i128::from(prompt_tokens.max(0)) * i128::from(input_price_per_million.max(0))
        + 999_999)
        / 1_000_000;
    let output = (i128::from(completion_tokens.max(0))
        * i128::from(output_price_per_million.max(0))
        + 999_999)
        / 1_000_000;
    let total = input + output;
    i64::try_from(total).unwrap_or(i64::MAX).max(1)
}

fn request_hash(request: &InferenceRequest) -> String {
    let canonical = json!({
        "provider": request.provider_id.as_str(),
        "model": request.model,
        "task_kind": request.task_kind,
        "prompt": request.prompt,
        "max_tokens": request.max_tokens,
    });
    let mut hasher = sha2::Sha256::new();
    hasher.update(canonical.to_string().as_bytes());
    hex::encode(hasher.finalize())
}

fn execute_cloud(
    request: &InferenceRequest,
    settings: &FoundationInferenceSettings,
    secret: &str,
) -> InferenceResult<BackendResponse> {
    let endpoint = format!(
        "{}/chat/completions",
        settings.cloud_base_url.trim_end_matches('/')
    );
    let mut body = json!({
        "model": request.model,
        "messages": [{"role":"user","content":request.prompt}],
        "max_tokens": request.max_tokens,
        "temperature": request.temperature
    });
    if request.json_mode {
        body["response_format"] = json!({"type": "json_object"});
    }
    let started = Instant::now();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(CLOUD_TIMEOUT))
            .http_status_as_error(false)
            // Nor is a request followed to another address.
            .max_redirects(0)
            .build(),
    );
    let send = |body: &serde_json::Value| -> InferenceResult<(u16, serde_json::Value)> {
        let mut http = agent
            .post(&endpoint)
            .header("Authorization", &format!("Bearer {secret}"))
            .header("Content-Type", "application/json")
            .send_json(body)?;
        let status = http.status().as_u16();
        let value = http
            .body_mut()
            .read_json()
            .unwrap_or(serde_json::Value::Null);
        Ok((status, value))
    };
    let (mut status, mut response) = send(&body)?;
    if status == 400 && request.json_mode {
        // Some OpenAI-compatible providers don't accept `response_format`.
        if let Some(map) = body.as_object_mut() {
            map.remove("response_format");
        }
        (status, response) = send(&body)?;
    }
    if status >= 300 {
        // Surface the provider's own message ("model not found", "invalid
        // key"...) instead of a bare status code. Never includes the secret.
        let detail = response
            .pointer("/error/message")
            .or_else(|| response.pointer("/message"))
            .and_then(|v| v.as_str())
            .unwrap_or("no details");
        return Err(InferenceError::InvalidCloudConfig(format!(
            "provider returned HTTP {status}: {}",
            detail.chars().take(300).collect::<String>()
        )));
    }
    let output_text = response
        .pointer("/choices/0/message/content")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    if output_text.trim().is_empty() {
        return Err(InferenceError::InvalidRequest(
            "cloud provider returned an empty completion".to_string(),
        ));
    }
    Ok(BackendResponse {
        output_text,
        usage: parse_usage(&response),
        wall_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

fn parse_usage(response: &serde_json::Value) -> Option<TokenUsage> {
    Some(TokenUsage {
        prompt_tokens: response.pointer("/usage/prompt_tokens")?.as_i64()?,
        completion_tokens: response.pointer("/usage/completion_tokens")?.as_i64()?,
    })
}

#[derive(Default)]
pub struct LocalBackendPool {
    servers: HashMap<String, LlamaCppServer>,
}

impl LocalBackendPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Process ids of the running engines, to measure their memory.
    pub fn engine_pids(&self) -> Vec<u32> {
        self.servers.values().map(|s| s.child.id()).collect()
    }

    pub fn execute(
        &mut self,
        model_path: &Path,
        prompt: &str,
        max_tokens: u32,
    ) -> InferenceResult<BackendResponse> {
        self.execute_json(model_path, prompt, max_tokens, false)
    }

    /// Like `execute`, asking the server for a JSON object when `json` is set.
    pub fn execute_json(
        &mut self,
        model_path: &Path,
        prompt: &str,
        max_tokens: u32,
        json: bool,
    ) -> InferenceResult<BackendResponse> {
        inspect_model_metadata_only(model_path)?;
        let key = model_path.to_string_lossy().to_string();
        if !self.servers.contains_key(&key) {
            let server = LlamaCppServer::start(model_path)?;
            self.servers.insert(key.clone(), server);
        }
        let server = self.servers.get_mut(&key).ok_or_else(|| {
            InferenceError::LocalBackend("server missing after start".to_string())
        })?;
        match server.execute(prompt, max_tokens, json) {
            Ok(response) => Ok(response),
            Err(error) => {
                self.servers.remove(&key);
                Err(error)
            }
        }
    }

    pub fn running_servers(&self) -> usize {
        self.servers.len()
    }

    pub fn shutdown(&mut self) {
        self.servers.clear();
    }
}

/// Pool of embedding servers, separate from chat completion servers:
/// llama.cpp requires `--embeddings` at startup and the embedding model is
/// a dedicated model, not the reasoning model.
#[derive(Default)]
pub struct EmbeddingPool {
    servers: HashMap<String, LlamaCppServer>,
}

impl EmbeddingPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn embed(
        &mut self,
        model_path: &Path,
        inputs: &[String],
    ) -> InferenceResult<Vec<Vec<f32>>> {
        inspect_model_metadata_only(model_path)?;
        let key = model_path.to_string_lossy().to_string();
        if !self.servers.contains_key(&key) {
            let server = LlamaCppServer::start_with_embeddings(model_path, true)?;
            self.servers.insert(key.clone(), server);
        }
        let server = self.servers.get_mut(&key).ok_or_else(|| {
            InferenceError::LocalBackend("embedding server missing after start".to_string())
        })?;
        match server.embed(inputs) {
            Ok(vectors) => Ok(vectors),
            Err(error) => {
                self.servers.remove(&key);
                Err(error)
            }
        }
    }

    pub fn shutdown(&mut self) {
        self.servers.clear();
    }
}

fn inspect_model_metadata_only(path: &Path) -> InferenceResult<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(InferenceError::InvalidRequest(
            "local model must be a regular non-symlink file".to_string(),
        ));
    }
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("gguf"))
    {
        return Err(InferenceError::InvalidRequest(
            "local model must use a .gguf extension".to_string(),
        ));
    }
    Ok(())
}

pub fn verify_local_model(
    pool: &mut LocalBackendPool,
    model_path: &Path,
) -> InferenceResult<serde_json::Value> {
    let model = inspect_model(model_path)?;
    let started = Instant::now();
    let response = pool.execute(model_path, VERIFICATION_PROMPT, 16)?;
    if !response.output_text.contains(VERIFICATION_EXPECTED) {
        return Err(InferenceError::ModelVerification(format!(
            "output did not contain expected verification phrase; got {} characters",
            response.output_text.chars().count()
        )));
    }
    Ok(json!({
        "verified": true,
        "model_file": model.file_name,
        "model_sha256": model.sha256,
        "model_size_bytes": model.size_bytes,
        "compatibility": model.compatibility_reason,
        "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
        "output_checked": VERIFICATION_EXPECTED,
    }))
}

struct LlamaCppServer {
    child: Child,
    watchdog: Option<Watchdog>,
    port: u16,
    /// `Bearer <key>`, so other programs on this computer cannot use the model.
    bearer: String,
}

impl LlamaCppServer {
    fn start(model_path: &Path) -> InferenceResult<Self> {
        Self::start_with_embeddings(model_path, false)
    }

    fn start_with_embeddings(model_path: &Path, embeddings: bool) -> InferenceResult<Self> {
        let binary = find_llama_server()?;
        let port = unused_port()?;
        let mut command = Command::new(binary);
        let key = uuid::Uuid::new_v4().simple().to_string();
        command
            // In the environment, not in the arguments every program can list.
            .env("LLAMA_API_KEY", &key)
            .arg("--model")
            .arg(model_path)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("-c")
            // Chat needs room for a chapter of text; embeddings use short inputs.
            .arg(if embeddings { "2048" } else { "16384" })
            // Offload every layer it can to the GPU; llama.cpp falls back to the CPU.
            .arg("-ngl")
            .arg("999")
            .arg("--jinja");
        if embeddings {
            command.arg("--embeddings");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let child = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let watchdog = spawn_parent_watchdog(&child).ok();
        let mut server = Self {
            child,
            watchdog,
            port,
            bearer: format!("Bearer {key}"),
        };
        match server.wait_until_ready() {
            Ok(()) => Ok(server),
            Err(error) => {
                server.shutdown();
                Err(error)
            }
        }
    }

    fn wait_until_ready(&mut self) -> InferenceResult<()> {
        // Large models take a while to load from disk.
        let deadline = Instant::now() + Duration::from_secs(180);
        let url = format!("http://127.0.0.1:{}/health", self.port);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Err(InferenceError::LocalBackend(format!(
                    "llama-server exited during startup with status {status}"
                )));
            }
            if ureq::get(&url).call().is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        Err(InferenceError::LocalBackend(
            "llama-server did not become ready within 3 minutes".to_string(),
        ))
    }

    fn execute(
        &mut self,
        prompt: &str,
        max_tokens: u32,
        json: bool,
    ) -> InferenceResult<BackendResponse> {
        if let Ok(Some(status)) = self.child.try_wait() {
            return Err(InferenceError::LocalBackend(format!(
                "llama-server is not running; status {status}"
            )));
        }
        let url = format!("http://127.0.0.1:{}/v1/chat/completions", self.port);
        let mut body = json!({
            "model": "local",
            "messages": [{"role":"user","content":prompt}],
            "max_tokens": max_tokens,
            "temperature": 0,
            // Qwen3-style models answer directly instead of thinking first; other templates ignore it.
            "chat_template_kwargs": {"enable_thinking": false}
        });
        if json {
            body["response_format"] = json!({"type": "json_object"});
        }
        let started = Instant::now();
        let response: serde_json::Value = ureq::post(&url)
            .header("authorization", &self.bearer)
            .send_json(&body)?
            .body_mut()
            .read_json()?;
        let output_text = response
            .pointer("/choices/0/message/content")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        if output_text.trim().is_empty() {
            return Err(InferenceError::LocalBackend(
                "llama-server returned empty completion".to_string(),
            ));
        }
        Ok(BackendResponse {
            output_text,
            usage: parse_usage(&response),
            wall_ms: started.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// OpenAI-compatible embedding request against a server started with
    /// `--embeddings`. Vectors are raw model output — semantic derivative
    /// data, never evidence itself.
    fn embed(&mut self, inputs: &[String]) -> InferenceResult<Vec<Vec<f32>>> {
        if let Ok(Some(status)) = self.child.try_wait() {
            return Err(InferenceError::LocalBackend(format!(
                "llama-server is not running; status {status}"
            )));
        }
        let url = format!("http://127.0.0.1:{}/v1/embeddings", self.port);
        let body = json!({
            "model": "local",
            "input": inputs,
        });
        let response: serde_json::Value = ureq::post(&url)
            .header("authorization", &self.bearer)
            .send_json(&body)?
            .body_mut()
            .read_json()?;
        let mut vectors = Vec::with_capacity(inputs.len());
        let Some(items) = response.get("data").and_then(|value| value.as_array()) else {
            return Err(InferenceError::LocalBackend(
                "llama-server embedding response missing data array".to_string(),
            ));
        };
        for item in items {
            let Some(vector) = item.get("embedding").and_then(|value| value.as_array()) else {
                return Err(InferenceError::LocalBackend(
                    "llama-server embedding item missing vector".to_string(),
                ));
            };
            vectors.push(
                vector
                    .iter()
                    .filter_map(|value| value.as_f64().map(|v| v as f32))
                    .collect(),
            );
        }
        if vectors.len() != inputs.len() {
            return Err(InferenceError::LocalBackend(format!(
                "embedding count mismatch: {} inputs, {} vectors",
                inputs.len(),
                vectors.len()
            )));
        }
        Ok(vectors)
    }

    fn shutdown(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        #[cfg(windows)]
        drop(self.watchdog.take());
        #[cfg(not(windows))]
        if let Some(mut watchdog) = self.watchdog.take() {
            let _ = watchdog.kill();
            let _ = watchdog.wait();
        }
    }
}

impl Drop for LlamaCppServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Ends the model's server when the app is gone, however it went.
#[cfg(windows)]
type Watchdog = std::os::windows::io::OwnedHandle;
#[cfg(not(windows))]
type Watchdog = Child;

/// A job that ends what is in it when its last handle closes. The app holds the
/// only one, so Windows does this also after a crash.
#[cfg(windows)]
fn spawn_parent_watchdog(child: &Child) -> std::io::Result<Watchdog> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::*;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the new handle gets one owner at once, `limits` lives through its
    // call with its own size, and `child` keeps its handle open.
    unsafe {
        let job = OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0);
        let handle = HANDLE(job.as_raw_handle());
        SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )?;
        AssignProcessToJobObject(handle, HANDLE(child.as_raw_handle()))?;
        Ok(job)
    }
}

#[cfg(not(windows))]
fn spawn_parent_watchdog(child: &Child) -> std::io::Result<Watchdog> {
    let child_pid = child.id();
    Command::new("/bin/sh")
        .arg("-c")
        .arg(
            r#"parent="$1"; child="$2";
while kill -0 "$parent" 2>/dev/null; do
  if ! kill -0 "$child" 2>/dev/null; then exit 0; fi
  sleep 1
done
kill "$child" 2>/dev/null || true"#,
        )
        .arg("gzre-llama-watchdog")
        .arg(std::process::id().to_string())
        .arg(child_pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

static LLAMA_SERVER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Use this llama-server binary (for example one the app downloaded) before
/// looking at `GZRE_LLAMA_SERVER` and `PATH`. The first call wins.
pub fn use_llama_server(path: PathBuf) {
    let _ = LLAMA_SERVER.set(path);
}

fn find_llama_server() -> InferenceResult<PathBuf> {
    if let Some(path) = LLAMA_SERVER.get().filter(|p| p.is_file()) {
        return Ok(path.clone());
    }
    if let Some(explicit) = std::env::var_os("GZRE_LLAMA_SERVER") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Ok(path);
        }
        return Err(InferenceError::LocalBackend(
            "GZRE_LLAMA_SERVER does not point to a file".to_string(),
        ));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join(format!("llama-server{}", std::env::consts::EXE_SUFFIX));
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(InferenceError::LocalBackend(
        "llama-server not found on PATH; install llama.cpp or set GZRE_LLAMA_SERVER".to_string(),
    ))
}

fn unused_port() -> InferenceResult<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

fn sha256_file(path: &Path) -> InferenceResult<String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_storage::{MemorySecretStore, SecretStore};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tempfile::TempDir;

    fn storage_fixture(temp: &TempDir) -> (Storage, MemorySecretStore) {
        let secrets = MemorySecretStore::new();
        let key = secrets.create_database_key().expect("key");
        let storage = Storage::open(temp.path().join("db.sqlite"), &key).expect("db");
        (storage, secrets)
    }

    fn cloud_settings(base_url: String) -> FoundationInferenceSettings {
        FoundationInferenceSettings {
            active_provider: CLOUD_PROVIDER.to_string(),
            local_model_path: None,
            cloud_base_url: base_url,
            cloud_model: "test-model".to_string(),
            cloud_input_price_microusd_per_million: 1_000_000,
            cloud_output_price_microusd_per_million: 2_000_000,
        }
    }

    fn mock_server(response: &'static str) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let address = listener.local_addr().expect("addr");
        let hits = Arc::new(AtomicUsize::new(0));
        let thread_hits = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                thread_hits.fetch_add(1, Ordering::SeqCst);
                read_http_request(&mut stream);
                let bytes = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    response.len(),
                    response
                );
                let _ = stream.write_all(bytes.as_bytes());
            }
        });
        (format!("http://{address}"), hits)
    }

    fn read_http_request(stream: &mut TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut content_length = 0_usize;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0_u8; content_length];
        let _ = reader.read_exact(&mut body);
    }

    fn set_cloud_policy(storage: &mut Storage, base_url: &str, allowed: bool, budget: i64) {
        storage
            .upsert_provider_policy(&ProviderPolicy {
                provider_id: cloud_slot(base_url).expect("slot"),
                cloud_allowed: allowed,
                budget_microusd: budget,
                updated_at: utc_now_iso(),
            })
            .expect("policy");
    }

    fn allow(
        storage: &mut Storage,
        secrets: &MemorySecretStore,
        base_url: &str,
        allowed: bool,
        budget: i64,
    ) {
        set_cloud_policy(storage, base_url, allowed, budget);
        secrets
            .set_provider_secret(&cloud_slot(base_url).expect("slot"), "sk-test-secret")
            .expect("secret");
    }

    #[test]
    fn denied_cloud_makes_zero_network_requests() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        let (base_url, hits) = mock_server("{}");
        allow(&mut storage, &secrets, &base_url, false, 1_000_000_000);
        let mut pool = LocalBackendPool::new();
        let mut service = InferenceService::new(&mut storage, &secrets, &mut pool);
        let request = InferenceRequest::cloud("test-model", "hello");
        let error = service
            .execute(&request, &cloud_settings(base_url))
            .expect_err("must deny");
        assert!(matches!(error, InferenceError::CloudDenied(_)));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn over_budget_cloud_makes_zero_network_requests() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        let (base_url, hits) = mock_server("{}");
        allow(&mut storage, &secrets, &base_url, true, 0);
        let mut pool = LocalBackendPool::new();
        let mut service = InferenceService::new(&mut storage, &secrets, &mut pool);
        let request = InferenceRequest::cloud("test-model", "hello");
        let error = service
            .execute(&request, &cloud_settings(base_url))
            .expect_err("must deny");
        assert!(matches!(error, InferenceError::BudgetExceeded { .. }));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn missing_cloud_secret_makes_zero_network_requests() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        let (base_url, hits) = mock_server("{}");
        set_cloud_policy(&mut storage, &base_url, true, 1_000_000_000);
        let mut pool = LocalBackendPool::new();
        let mut service = InferenceService::new(&mut storage, &secrets, &mut pool);
        let request = InferenceRequest::cloud("test-model", "hello");
        let error = service
            .execute(&request, &cloud_settings(base_url))
            .expect_err("must deny");
        assert!(matches!(error, InferenceError::MissingSecret(_)));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn one_address_has_one_slot_however_it_is_written() {
        let slot = |url| cloud_slot(url).expect("valid");
        assert_eq!(
            slot("https://api.one.com/v1"),
            slot(" HTTPS://API.one.com:443/v1/ ")
        );
        assert_ne!(
            slot("https://api.one.com/v1"),
            slot("https://api.two.com/v1")
        );
        assert_ne!(
            slot("https://api.one.com/v1"),
            slot("https://api.one.com/v2")
        );
        assert_ne!(slot("http://127.0.0.1:1234"), slot("http://127.0.0.1:1235"));
    }

    #[test]
    fn a_key_and_permission_for_one_address_never_reach_another() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        let (first, first_hits) = mock_server("{}");
        let (second, second_hits) = mock_server("{}");
        allow(&mut storage, &secrets, &first, true, 1_000_000_000);
        let mut pool = LocalBackendPool::new();
        let request = InferenceRequest::cloud("test-model", "hello");
        let mut service = InferenceService::new(&mut storage, &secrets, &mut pool);
        let error = service
            .execute(&request, &cloud_settings(second.clone()))
            .expect_err("must deny");
        assert!(matches!(error, InferenceError::CloudDenied(_)), "{error}");
        assert_eq!(second_hits.load(Ordering::SeqCst), 0);
        assert_eq!(first_hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_redirect_is_not_followed_with_the_key_or_the_prompt() {
        for status in [302, 307] {
            let (other, other_hits) = mock_server("{}");
            let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
            let from = format!("http://{}", listener.local_addr().expect("addr"));
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { break };
                    read_http_request(&mut stream);
                    let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 {status} Moved\r\nlocation: {other}/x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                    )
                    .as_bytes(),
                );
                }
            });
            let _ = check_cloud_key(&from, "made-up");
            let request = InferenceRequest::cloud("test-model", "hello");
            assert!(execute_cloud(&request, &cloud_settings(from), "made-up").is_err());
            assert_eq!(other_hits.load(Ordering::SeqCst), 0);
        }
    }

    #[test]
    fn cloud_success_records_usage_and_redacts_secret() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        let response_body = r#"{"choices":[{"message":{"content":"cloud ok"}}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#;
        let (base_url, hits) = mock_server(response_body);
        allow(&mut storage, &secrets, &base_url, true, 1_000_000_000);
        let mut pool = LocalBackendPool::new();
        let response = {
            let mut service = InferenceService::new(&mut storage, &secrets, &mut pool);
            service
                .execute(
                    &InferenceRequest::cloud("test-model", "hello"),
                    &cloud_settings(base_url),
                )
                .expect("cloud response")
        };
        assert_eq!(response.output_text, "cloud ok");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(response.cost_microusd > 0);
        assert_eq!(
            storage
                .spent_microusd(&ProviderId::openai_compatible())
                .expect("spent"),
            response.cost_microusd
        );
        let audit = storage.audit_messages().expect("audit").join("\n");
        assert!(!audit.contains("sk-test-secret"));
        // An AI at this computer's own address is not "left this computer".
        assert!(storage.sent().expect("sent").is_empty());
    }

    #[test]
    fn a_request_that_fails_on_the_way_is_listed_and_a_refused_one_is_not() {
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        // A name that never resolves, so nothing is sent in this test.
        let base_url = "https://ai.example.invalid/v1".to_string();
        let mut pool = LocalBackendPool::new();
        let mut ask = |storage: &mut Storage| {
            InferenceService::new(storage, &secrets, &mut pool).execute(
                &InferenceRequest::cloud("test-model", "hello"),
                &cloud_settings(base_url.clone()),
            )
        };
        assert!(ask(&mut storage).is_err());
        assert!(storage.sent().expect("sent").is_empty());
        allow(&mut storage, &secrets, &base_url, true, 1_000_000_000);
        assert!(ask(&mut storage).is_err());
        let sent = storage.sent().expect("sent");
        assert_eq!(
            (sent.len(), &*sent[0].to, sent[0].chars),
            (1, "ai.example.invalid", 5)
        );
    }

    #[test]
    fn cloud_preflight_prompt_estimate_is_conservative_for_dense_unicode() {
        let prompt = "\u{754c}".repeat(100);
        let upper_bound = estimate_prompt_tokens_upper_bound(&prompt);
        assert!(upper_bound >= prompt.len() as i64);
        assert!(upper_bound > estimate_prompt_tokens(&prompt));
    }

    #[test]
    fn https_cloud_url_required_except_loopback() {
        assert!(validate_cloud_base_url("https://api.openai.com/v1").is_ok());
        assert!(validate_cloud_base_url("http://127.0.0.1:1234").is_ok());
        assert!(validate_cloud_base_url("http://example.com").is_err());
        assert!(validate_cloud_base_url("https://user:pass@example.com").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn the_server_ends_when_the_app_lets_go_of_it() {
        let mut child = Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let watchdog = spawn_parent_watchdog(&child).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(child.try_wait().unwrap().is_none());
        drop(watchdog);
        let ended = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            child.try_wait().unwrap().is_some()
        });
        let _ = child.kill();
        assert!(ended);
    }

    #[test]
    fn scan_models_finds_regular_gguf_and_skips_symlink() {
        let temp = TempDir::new().expect("temp");
        let root = temp.path().join("models");
        fs::create_dir_all(&root).expect("mkdir");
        fs::write(root.join("small.gguf"), b"gguf").expect("model");
        fs::write(root.join("mmproj-vision.gguf"), b"gguf").expect("projection");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("small.gguf"), root.join("link.gguf"))
                .expect("symlink");
        }
        let report = scan_models(&root, 2, 10);
        assert_eq!(report.models.len(), 2);
        assert!(
            report
                .models
                .iter()
                .any(|model| model.file_name == "small.gguf" && model.likely_compatible)
        );
        assert!(
            report
                .models
                .iter()
                .any(|model| model.file_name == "mmproj-vision.gguf" && !model.likely_compatible)
        );
    }

    #[test]
    #[ignore = "requires GZRE_TEST_GGUF to point at an authorized local GGUF model"]
    fn real_local_gguf_executes_through_production_router() {
        let path = std::env::var_os("GZRE_TEST_GGUF").expect("GZRE_TEST_GGUF");
        let path = PathBuf::from(path);
        let temp = TempDir::new().expect("temp");
        let (mut storage, secrets) = storage_fixture(&temp);
        let mut pool = LocalBackendPool::new();
        let verification = verify_local_model(&mut pool, &path).expect("verify real model");
        assert_eq!(
            verification.get("verified").and_then(|v| v.as_bool()),
            Some(true)
        );
        let response = {
            let mut service = InferenceService::new(&mut storage, &secrets, &mut pool);
            service
                .execute(
                    &InferenceRequest::local(
                        path.to_string_lossy().to_string(),
                        VERIFICATION_PROMPT,
                    ),
                    &FoundationInferenceSettings::default(),
                )
                .expect("local inference")
        };
        assert!(response.output_text.contains(VERIFICATION_EXPECTED));
        assert_eq!(response.cost_microusd, 0);
        assert!(pool.running_servers() <= 1);
    }

    #[test]
    fn local_model_path_must_be_gguf() {
        let temp = TempDir::new().expect("temp");
        let path = temp.path().join("model.bin");
        fs::write(&path, b"not a model").expect("write");
        let mut pool = LocalBackendPool::new();
        assert!(pool.execute(&path, "hello", 1).is_err());
    }
}

#[cfg(test)]
mod server_key_tests {
    use super::*;

    /// Needs llama-server on PATH and `scripts/fetch-embed-model.sh`.
    #[test]
    #[ignore]
    fn the_local_server_refuses_a_request_without_its_key() {
        let model = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/embed-models/nomic-embed-text-v1.5.Q4_K_M.gguf");
        let mut server = LlamaCppServer::start_with_embeddings(&model, true).unwrap();
        assert_eq!(server.embed(&["a line".to_string()]).unwrap().len(), 1);
        let url = format!("http://127.0.0.1:{}/v1/embeddings", server.port);
        let refused = ureq::post(&url).send_json(json!({"model": "local", "input": "a line"}));
        assert!(
            matches!(refused, Err(ureq::Error::StatusCode(401))),
            "{refused:?}"
        );
        server.shutdown();
    }
}
