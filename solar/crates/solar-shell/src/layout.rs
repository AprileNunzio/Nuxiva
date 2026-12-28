pub const COMPACT_BELOW: u32 = 720;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Compact,
    Wide,
}

#[must_use]
pub const fn layout_for(width: u32) -> Layout {
    if width < COMPACT_BELOW {
        Layout::Compact
    } else {
        Layout::Wide
    }
}
