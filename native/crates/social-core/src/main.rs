#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use serde::Deserialize;
use serde_json::{Value, json};
use social_core::{PlanRequest, Platform, SocialError, SocialResult, adapt, plan};

const MAX_JOB_BYTES: u64 = 1 << 20;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Job {
    Adapt {
        text: String,
        platforms: Vec<Platform>,
        #[serde(default)]
        hashtags: Vec<String>,
    },
    Plan {
        request: PlanRequest,
    },
}

fn handle(job: Job) -> SocialResult<Value> {
    Ok(match job {
        Job::Adapt {
            text,
            platforms,
            hashtags,
        } => {
            if platforms.is_empty() || platforms.len() > 8 || hashtags.len() > 50 {
                return Err(SocialError::Invalid("platforms"));
            }
            let variants = platforms
                .iter()
                .map(|p| adapt(&text, *p, &hashtags))
                .collect::<SocialResult<Vec<_>>>()?;
            json!({"status": "success", "variants": variants})
        }
        Job::Plan { request } => json!({"status": "success", "entries": plan(&request)?}),
    })
}

fn run() -> SocialResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_JOB_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| SocialError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_JOB_BYTES {
        return Err(SocialError::Budget);
    }
    handle(serde_json::from_str(&raw).map_err(|_| SocialError::Malformed)?)
}

fn main() -> ExitCode {
    let (value, code) = match run() {
        Ok(value) => (value, ExitCode::SUCCESS),
        Err(error) => (
            json!({"status": "error", "error": error.to_string()}),
            ExitCode::from(2),
        ),
    };
    let mut out = std::io::stdout().lock();
    drop(writeln!(out, "{value}"));
    code
}
