#![forbid(unsafe_code)]

use std::io::Read;
use std::process::ExitCode;

use serde::Deserialize;
use serde_json::{Value, json};

use nuxiva_cam_detect::covered::Visibility;
use nuxiva_cam_detect::obs::Obs;
use nuxiva_cam_detect::{approach, color, covered, cry, fall, parked, plate};
use nuxiva_cam_zone::Polygon;

const MAX_INPUT: u64 = 4_194_304;

#[derive(Deserialize)]
#[serde(tag = "detector", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Plate {
        text: String,
        ocr: f32,
    },
    Colors {
        pixels: Vec<[u8; 3]>,
        top: usize,
    },
    Fall {
        obs: Vec<Obs>,
    },
    Approach {
        obs: Vec<Obs>,
        zone: Polygon,
    },
    Parked {
        obs: Vec<Obs>,
        zone: Polygon,
        dwell_ms: u64,
    },
    Covered {
        visibility: Visibility,
    },
    Cry {
        samples: Vec<f32>,
        rate: u32,
    },
}

fn answer(request: Request) -> Value {
    match request {
        Request::Plate { text, ocr } => match plate::parse(&text) {
            Some(p) => json!({ "plate": p, "confidence": plate::confidence(&p, ocr) }),
            None => json!({ "plate": null }),
        },
        Request::Colors { pixels, top } => json!({ "colors": color::dominant(&pixels, top) }),
        Request::Fall { obs } => json!({ "fall": fall::detect(&obs) }),
        Request::Approach { obs, zone } => json!({ "approach": approach::detect(&obs, &zone) }),
        Request::Parked {
            obs,
            zone,
            dwell_ms,
        } => json!({ "parked": parked::detect(&obs, &zone, dwell_ms) }),
        Request::Covered { visibility } => json!({ "covering": covered::detect(visibility) }),
        Request::Cry { samples, rate } => json!({ "cry": cry::detect(&samples, rate) }),
    }
}

fn main() -> ExitCode {
    let mut raw = String::new();
    if std::io::stdin()
        .take(MAX_INPUT)
        .read_to_string(&mut raw)
        .is_err()
    {
        return ExitCode::from(2);
    }
    let reply = serde_json::from_str::<Request>(&raw)
        .map_or_else(|_| json!({ "error": "detect.input.invalid" }), answer);
    println!("{reply}");
    ExitCode::SUCCESS
}
