#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Sub,
    Main,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRequest {
    pub tiles: u32,
    pub fullscreen: bool,
    pub available_kbps: u64,
    pub main_kbps: u64,
    pub has_sub: bool,
}

#[must_use]
pub fn choose(req: &TileRequest) -> Quality {
    if !req.has_sub {
        return Quality::Main;
    }
    let share = req
        .available_kbps
        .checked_div(u64::from(req.tiles.max(1)))
        .unwrap_or(0);
    if req.fullscreen && share >= req.main_kbps {
        Quality::Main
    } else {
        Quality::Sub
    }
}
