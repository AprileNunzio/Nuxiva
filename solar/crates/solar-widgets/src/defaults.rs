use solar_domain::SolarResult;

use crate::board::Board;
use crate::widget::{Kind, Placement, Widget};

const fn place(col: u8, row: u8, width: u8, height: u8) -> Placement {
    Placement {
        col,
        row,
        width,
        height,
    }
}

fn widget(
    id: &str,
    kind: Kind,
    placement: Placement,
    visible_s: u64,
    hidden_s: u64,
    offset_s: u64,
) -> Widget {
    Widget {
        id: id.to_owned(),
        title_key: format!("widgets.{id}.title"),
        kind,
        placement,
        visible_ms: visible_s.saturating_mul(1000),
        hidden_ms: hidden_s.saturating_mul(1000),
        offset_ms: offset_s.saturating_mul(1000),
    }
}

pub fn default_board() -> SolarResult<Board> {
    let widgets = vec![
        widget("clock", Kind::Clock, place(0, 0, 4, 2), 3600, 0, 0),
        widget("system", Kind::System, place(4, 0, 4, 2), 40, 10, 0),
        widget("nodes", Kind::Nodes, place(8, 0, 4, 3), 30, 15, 5),
        widget("events", Kind::Events, place(0, 2, 8, 4), 45, 15, 0),
        widget("memory", Kind::Memory, place(8, 3, 4, 3), 20, 10, 7),
    ];
    Board::new(widgets)
}
