use std::io::Read;

use nuxiva_cam_discover::Settings;
use nuxiva_cam_discover::apply::{ApplyRequest, run};
use nuxiva_cam_net::Guard;
use nuxiva_cam_onvif::StdHttp;
use nuxiva_cam_proto::CamError;

fn fail(error: &CamError) -> ! {
    println!("{}", serde_json::json!({ "error": error.code() }));
    std::process::exit(0)
}

fn main() {
    let mut input = String::new();
    if std::io::stdin()
        .take(8192)
        .read_to_string(&mut input)
        .is_err()
    {
        fail(&CamError::InvalidInput);
    }
    let Ok(request) = serde_json::from_str::<ApplyRequest>(&input) else {
        fail(&CamError::InvalidInput)
    };
    let guard = Guard::from_request(&request.access).unwrap_or_else(|error| fail(&error));
    match run(&StdHttp::default(), &guard, &Settings::default(), &request) {
        Ok(result) => println!("{}", serde_json::json!({ "result": result })),
        Err(error) => fail(&error),
    }
}
