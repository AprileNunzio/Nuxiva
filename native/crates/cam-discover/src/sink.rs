use std::io::Write;

use nuxiva_cam_proto::StageEvent;

pub trait Sink {
    fn emit(&self, event: &StageEvent);
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NdjsonSink;

impl Sink for NdjsonSink {
    fn emit(&self, event: &StageEvent) {
        if let Ok(line) = serde_json::to_string(&serde_json::json!({ "event": event })) {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        }
    }
}
