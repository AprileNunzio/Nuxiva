#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use local_studio::{
    ApiKey, Capability, Endpoint, Limits, MAX_JOB_BYTES, Saved, StudioClient, StudioError,
    StudioResult, is_speech, parse_job, parse_speech_job, save_images, save_speech,
};
use serde_json::json;

const ENDPOINT_VAR: &str = "NUXIVA_STUDIO_ENDPOINT";
const KEY_VAR: &str = "NUXIVA_STUDIO_KEY";

fn read_job() -> StudioResult<Vec<u8>> {
    let mut raw = Vec::new();
    let limit = u64::try_from(MAX_JOB_BYTES.saturating_add(1)).unwrap_or(u64::MAX);
    std::io::stdin()
        .take(limit)
        .read_to_end(&mut raw)
        .map_err(|_| StudioError::Malformed("job"))?;
    Ok(raw)
}

fn client() -> StudioResult<StudioClient> {
    let endpoint = std::env::var(ENDPOINT_VAR).map_err(|_| StudioError::Invalid("endpoint"))?;
    let key = std::env::var(KEY_VAR).map_err(|_| StudioError::Invalid("api_key"))?;
    StudioClient::new(
        Endpoint::parse(&endpoint)?,
        ApiKey::new(&key)?,
        Limits::default(),
    )
}

async fn speak(raw: &[u8]) -> StudioResult<Vec<Saved>> {
    let job = parse_speech_job(raw)?;
    let mut studio = client()?;
    if !studio.discover().await?.has(Capability::Speech) {
        return Err(StudioError::Unsupported("speech"));
    }
    let audio = studio.speech(&job.request).await?;
    save_speech(&job, &audio)
}

async fn generate() -> StudioResult<Vec<Saved>> {
    let raw = read_job()?;
    if is_speech(&raw) {
        return speak(&raw).await;
    }
    let job = parse_job(&raw)?;
    let mut studio = client()?;
    if !studio.discover().await?.has(Capability::Image) {
        return Err(StudioError::Unsupported("image"));
    }
    let images = studio.image(&job.request).await?;
    save_images(&job, &images)
}

fn emit(value: &serde_json::Value) {
    let mut out = std::io::stdout().lock();
    drop(writeln!(out, "{value}"));
}

fn main() -> ExitCode {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        emit(&json!({"status": "error", "error": "studio.error.runtime"}));
        return ExitCode::from(2);
    };
    match runtime.block_on(generate()) {
        Ok(files) => {
            emit(&json!({"status": "success", "files": files}));
            ExitCode::SUCCESS
        }
        Err(error) => {
            emit(&json!({"status": "error", "error": error.to_string()}));
            ExitCode::from(2)
        }
    }
}
