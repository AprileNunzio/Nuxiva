#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use nuxiva_cam_record::daemon;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(flag), Some(path), None) = (args.next(), args.next(), args.next()) else {
        return ExitCode::from(2);
    };
    if flag != "--config" {
        return ExitCode::from(2);
    }
    let halt = AtomicBool::new(false);
    daemon::run(&PathBuf::from(path), &halt);
    ExitCode::SUCCESS
}
