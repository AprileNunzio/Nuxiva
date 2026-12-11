#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use mission_ledger::{Judgement, Ledger, MissionError, MissionResult, Spec, Usage, next};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_JOB_BYTES: u64 = 1 << 20;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Job {
    Open {
        spec: Spec,
        now_s: u64,
    },
    Next {
        ledger: Ledger,
        now_s: u64,
    },
    Record {
        ledger: Ledger,
        now_s: u64,
        usage: Usage,
        judgement: Judgement,
    },
    Cancel {
        ledger: Ledger,
        #[serde(default)]
        reason: String,
    },
}

fn reply(mut ledger: Ledger, now_s: u64) -> Value {
    let decision = next(&mut ledger, now_s);
    json!({"status": "success", "ledger": ledger, "decision": decision})
}

fn checked(ledger: Ledger) -> MissionResult<Ledger> {
    ledger.validate()?;
    Ok(ledger)
}

fn handle(job: Job) -> MissionResult<Value> {
    Ok(match job {
        Job::Open { spec, now_s } => reply(Ledger::open(spec, now_s)?, now_s),
        Job::Next { ledger, now_s } => reply(checked(ledger)?, now_s),
        Job::Record {
            ledger,
            now_s,
            usage,
            judgement,
        } => {
            let mut ledger = checked(ledger)?;
            ledger.record(now_s, usage, &judgement)?;
            reply(ledger, now_s)
        }
        Job::Cancel { ledger, reason } => {
            let mut ledger = checked(ledger)?;
            ledger.cancel(&reason)?;
            json!({"status": "success", "ledger": ledger})
        }
    })
}

fn run() -> MissionResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_JOB_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| MissionError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_JOB_BYTES {
        return Err(MissionError::Budget);
    }
    handle(serde_json::from_str(&raw).map_err(|_| MissionError::Malformed)?)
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
