#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use nuxiva_nvr_argo::{admin, daemon, live, probe};
use nuxiva_nvr_calibrate::{CameraDecl, Mode, Priority, calibrate};

fn probe_cmd(root: &Path) -> ExitCode {
    let sheet = probe::measure(root);
    let cams = [CameraDecl {
        id: "demo".to_owned(),
        priority: Priority::Entrance,
        main_kbps: 4_000,
        sub_stream: true,
    }];
    let profile = calibrate(&sheet, &cams, Mode::Balanced).ok();
    println!(
        "{}",
        serde_json::json!({ "sheet": sheet, "demo_profile": profile })
    );
    ExitCode::SUCCESS
}

fn print_result(result: nuxiva_nvr_argo::ArgoResult<String>) -> ExitCode {
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", e.code());
            ExitCode::from(1)
        }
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
        ["probe", root] => probe_cmd(Path::new(root)),
        ["settings-show", "--state", state] => print_result(admin::show(Path::new(state))),
        ["settings-set", "--state", state] => {
            print_result(admin::set(Path::new(state), std::io::stdin()))
        }
        ["events", "--state", state, limit] => print_result(
            limit
                .parse::<usize>()
                .map_err(|_| nuxiva_nvr_argo::ArgoError::Settings)
                .and_then(|n| admin::list_events(Path::new(state), n)),
        ),
        ["publish-plan", "--state", state, since] => print_result(
            since
                .parse::<u64>()
                .map_err(|_| nuxiva_nvr_argo::ArgoError::Settings)
                .and_then(|n| admin::publish_plan(Path::new(state), n)),
        ),
        ["telegram-plan", "--state", state, since] => print_result(
            since
                .parse::<u64>()
                .map_err(|_| nuxiva_nvr_argo::ArgoError::Settings)
                .and_then(|n| admin::telegram_plan(Path::new(state), n)),
        ),
        ["search", "--state", state] => {
            print_result(admin::search_events(Path::new(state), std::io::stdin()))
        }
        ["live", "--config", config, "--state", state, camera] => {
            match live::run(Path::new(config), Path::new(state), camera) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{}", e.code());
                    ExitCode::from(1)
                }
            }
        }
        ["--config", config, "--state", state] => {
            let halt = AtomicBool::new(false);
            match daemon::run(&PathBuf::from(config), &PathBuf::from(state), &halt) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{}", e.code());
                    ExitCode::from(1)
                }
            }
        }
        _ => ExitCode::from(2),
    }
}
