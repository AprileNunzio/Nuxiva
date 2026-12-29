use crate::*;

fn sample(id: &str, col: u8, row: u8, w: u8, h: u8) -> Widget {
    Widget {
        id: id.to_owned(),
        title_key: format!("widgets.{id}.title"),
        kind: Kind::Events,
        placement: Placement {
            col,
            row,
            width: w,
            height: h,
        },
        visible_ms: 10_000,
        hidden_ms: 5_000,
        offset_ms: 0,
    }
}

#[test]
fn default_board_is_valid() {
    let board = default_board().expect("board");
    assert_eq!(board.widgets().len(), 5);
}

#[test]
fn rejects_overlap_duplicates_and_out_of_grid() {
    assert!(Board::new(vec![sample("a", 0, 0, 4, 2), sample("b", 3, 1, 4, 2)]).is_err());
    assert!(Board::new(vec![sample("a", 0, 0, 2, 2), sample("a", 4, 0, 2, 2)]).is_err());
    assert!(Board::new(vec![sample("a", 10, 0, 4, 2)]).is_err());
    assert!(Board::new(vec![sample("a", 0, 0, 0, 2)]).is_err());
    assert!(Board::new(vec![sample("a", 0, 0, 2, 2), sample("b", 2, 0, 2, 2)]).is_ok());
}

#[test]
fn rejects_zero_visibility() {
    let mut w = sample("a", 0, 0, 2, 2);
    w.visible_ms = 0;
    assert!(Board::new(vec![w]).is_err());
}

#[test]
fn phase_follows_the_cycle() {
    let w = sample("a", 0, 0, 2, 2);
    assert_eq!(
        phase_at(&w, 0),
        Phase {
            visible: true,
            remaining_ms: 10_000
        }
    );
    assert_eq!(
        phase_at(&w, 9_000),
        Phase {
            visible: true,
            remaining_ms: 1_000
        }
    );
    assert_eq!(
        phase_at(&w, 12_000),
        Phase {
            visible: false,
            remaining_ms: 3_000
        }
    );
    assert!(phase_at(&w, 15_000).visible);
}

#[test]
fn offset_shifts_the_cycle() {
    let mut w = sample("a", 0, 0, 2, 2);
    w.offset_ms = 10_000;
    assert!(!phase_at(&w, 0).visible);
}

#[test]
fn always_visible_never_hides() {
    let mut w = sample("a", 0, 0, 2, 2);
    w.hidden_ms = 0;
    assert!(phase_at(&w, 123_456_789).visible);
}

#[test]
fn snapshot_contains_layout_and_phase() {
    let json = default_board().expect("board").snapshot_json(1_000);
    let value: serde_json::Value = serde_json::from_str(&json).expect("json");
    assert_eq!(value["cols"], 12);
    assert_eq!(value["widgets"][0]["id"], "clock");
    assert_eq!(value["widgets"][0]["phase"]["visible"], true);
    assert!(value["widgets"][1]["placement"]["width"].is_number());
    assert_eq!(value["widgets"][1]["kind"], "system");
}
