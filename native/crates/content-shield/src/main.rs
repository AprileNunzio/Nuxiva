use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use nuxiva_content_shield::inspect;

const MAX_INPUT: u64 = 256 * 1024 * 1024;

fn read_input(source: &str) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    if source == "-" {
        std::io::stdin()
            .lock()
            .take(MAX_INPUT)
            .read_to_end(&mut data)?;
    } else {
        std::fs::File::open(source)?
            .take(MAX_INPUT)
            .read_to_end(&mut data)?;
    }
    Ok(data)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut name = None;
    let mut source = None;
    while let Some(arg) = args.next() {
        if arg == "--name" {
            name = args.next();
        } else {
            source = Some(arg);
        }
    }
    let Some(source) = source else {
        eprintln!("uso: nuxiva-scan [--name NOME] FILE|-");
        return ExitCode::from(2);
    };
    let label = name.unwrap_or_else(|| {
        Path::new(&source)
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    });
    let data = match read_input(&source) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("nuxiva-scan: {error}");
            return ExitCode::from(2);
        }
    };
    let report = inspect(&label, &data);
    match serde_json::to_string(&report) {
        Ok(json) => println!("{json}"),
        Err(error) => {
            eprintln!("nuxiva-scan: {error}");
            return ExitCode::from(2);
        }
    }
    ExitCode::from(report.exit_code())
}
