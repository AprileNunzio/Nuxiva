use serde::Serialize;

use crate::widget::Widget;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Phase {
    pub visible: bool,
    pub remaining_ms: u64,
}

#[must_use]
pub fn phase_at(widget: &Widget, now_ms: u64) -> Phase {
    if widget.always_visible() {
        return Phase {
            visible: true,
            remaining_ms: u64::MAX,
        };
    }
    let cycle = widget.cycle_ms();
    let position = now_ms
        .saturating_add(widget.offset_ms)
        .checked_rem(cycle)
        .unwrap_or(0);
    if position < widget.visible_ms {
        Phase {
            visible: true,
            remaining_ms: widget.visible_ms.saturating_sub(position),
        }
    } else {
        Phase {
            visible: false,
            remaining_ms: cycle.saturating_sub(position),
        }
    }
}
