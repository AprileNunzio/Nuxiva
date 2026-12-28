use std::collections::BTreeMap;

use crate::*;

struct Fake {
    name: &'static str,
    result: Result<Vec<Detection>, InferError>,
}

impl Detector for Fake {
    fn name(&self) -> &str {
        self.name
    }

    fn detect(&mut self, _: &Frame<'_>) -> Result<Vec<Detection>, InferError> {
        self.result.clone()
    }
}

fn det(class: &str, score: u16, x: u16) -> Detection {
    Detection {
        class: class.to_owned(),
        score_permille: score,
        x,
        y: 100,
        w: 200,
        h: 200,
    }
}

fn thresholds() -> Thresholds {
    let mut per_class = BTreeMap::new();
    per_class.insert("person".to_owned(), 400);
    Thresholds {
        default_permille: 600,
        per_class,
    }
}

fn chain(list: Vec<Fake>) -> ProviderChain {
    ProviderChain::new(
        list.into_iter()
            .map(|f| Box::new(f) as Box<dyn Detector>)
            .collect(),
        thresholds(),
    )
}

const DATA: [u8; 16] = [0; 16];

fn frame() -> Frame<'static> {
    Frame {
        width: 4,
        height: 4,
        data: &DATA,
    }
}

#[test]
fn falls_back_when_first_provider_fails() {
    let mut c = chain(vec![
        Fake {
            name: "gpu",
            result: Err(InferError::Unavailable),
        },
        Fake {
            name: "cpu",
            result: Ok(vec![det("person", 800, 100)]),
        },
    ]);
    let out = c.run(&frame()).unwrap_or_else(|_| unreachable!());
    assert_eq!(out.provider, "cpu");
    assert!(out.fell_back);
    assert_eq!(out.detections.len(), 1);
}

#[test]
fn thresholds_and_nms_apply() {
    let mut c = chain(vec![Fake {
        name: "cpu",
        result: Ok(vec![
            det("person", 500, 100),
            det("person", 900, 110),
            det("car", 500, 600),
            det("car", 700, 700),
        ]),
    }]);
    let out = c.run(&frame()).unwrap_or_else(|_| unreachable!());
    assert_eq!(out.detections.len(), 2);
    assert_eq!(out.detections.first().map(|d| d.score_permille), Some(900));
    assert!(!out.fell_back);
}

#[test]
fn invalid_output_is_not_trusted() {
    let bad = Detection {
        class: "person".to_owned(),
        score_permille: 900,
        x: 900,
        y: 0,
        w: 500,
        h: 10,
    };
    let mut c = chain(vec![
        Fake {
            name: "bad",
            result: Ok(vec![bad]),
        },
        Fake {
            name: "ok",
            result: Ok(vec![]),
        },
    ]);
    let out = c.run(&frame()).unwrap_or_else(|_| unreachable!());
    assert_eq!(out.provider, "ok");
}

#[test]
fn all_failing_or_bad_frame_errors() {
    let mut c = chain(vec![Fake {
        name: "x",
        result: Err(InferError::Unavailable),
    }]);
    assert_eq!(c.run(&frame()), Err(InferError::NoProvider));
    let short = Frame {
        width: 4,
        height: 4,
        data: &[0; 3],
    };
    assert_eq!(c.run(&short), Err(InferError::BadFrame));
}
