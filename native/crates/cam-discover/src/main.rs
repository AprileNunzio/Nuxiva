use std::io::Read;

use nuxiva_cam_discover::{Engine, NdjsonSink, Settings, StdRtsp};
use nuxiva_cam_net::Guard;
use nuxiva_cam_onvif::StdHttp;
use nuxiva_cam_proto::{AccessRequest, CamError};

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
    let Ok(request) = serde_json::from_str::<AccessRequest>(&input) else {
        fail(&CamError::InvalidInput)
    };
    let guard = Guard::from_request(&request).unwrap_or_else(|error| fail(&error));
    let (http, rtsp, sink) = (StdHttp::default(), StdRtsp::default(), NdjsonSink);
    let engine = Engine {
        http: &http,
        rtsp: &rtsp,
        sink: &sink,
        settings: Settings::default(),
    };
    match engine.run(&request, &guard) {
        Ok(result) => println!("{}", serde_json::json!({ "result": result })),
        Err(error) => fail(&error),
    }
}
