#![forbid(unsafe_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use nuxiva_cam_record::config::Config;
use nuxiva_cam_record::{daemon, seal};

fn open_segment(config: &Path, camera: &str, id: &str) -> ExitCode {
    let Ok(config) = Config::load(config) else {
        return ExitCode::from(3);
    };
    let Some(key_file) = &config.key_file else {
        return ExitCode::from(3);
    };
    let Ok(key) = seal::load_key(Path::new(key_file)) else {
        return ExitCode::from(3);
    };
    match seal::open(Path::new(&config.root), &key, camera, id) {
        Ok(plain) => {
            if std::io::stdout().write_all(&plain).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(_) => ExitCode::from(4),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--config", path] => {
            let halt = AtomicBool::new(false);
            daemon::run(&PathBuf::from(path), &halt);
            ExitCode::SUCCESS
        }
        ["open", "--config", path, camera, id] => open_segment(Path::new(path), camera, id),
        _ => ExitCode::from(2),
    }
}
