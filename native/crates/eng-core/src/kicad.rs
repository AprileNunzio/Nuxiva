use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::error::{EngError, EngResult};
use crate::input::{list, number, optional, text};

const MAX_PARTS: usize = 200;
const MAX_PADS: usize = 64;
const MAX_NETS: usize = 200;
const MAX_PINS: usize = 128;
const MAX_TRACKS: usize = 2_000;
const NAME_MAX: usize = 48;
const BOARD_MAX_MM: f64 = 500.0;
const COORD_MM: f64 = 1_000.0;
const MIN_DRILL_MM: f64 = 0.2;
const MIN_TRACK_MM: f64 = 0.1;
const LAYERS: &str = "(layers (0 \"F.Cu\" signal) (31 \"B.Cu\" signal) (32 \"B.Adhes\" user \"B.Adhesive\") (33 \"F.Adhes\" user \"F.Adhesive\") (34 \"B.Paste\" user) (35 \"F.Paste\" user) (36 \"B.SilkS\" user \"B.Silkscreen\") (37 \"F.SilkS\" user \"F.Silkscreen\") (38 \"B.Mask\" user) (39 \"F.Mask\" user) (40 \"Dwgs.User\" user \"User.Drawings\") (44 \"Edge.Cuts\" user) (46 \"B.CrtYd\" user \"B.Courtyard\") (47 \"F.CrtYd\" user \"F.Courtyard\") (48 \"B.Fab\" user) (49 \"F.Fab\" user))";

#[derive(Debug)]
pub struct Board {
    pub file: String,
    pub report: String,
}

fn safe(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= NAME_MAX
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
}

fn word<'a>(map: &'a Value, key: &'static str) -> EngResult<&'a str> {
    let value = text(map, key)?;
    if safe(value) {
        Ok(value)
    } else {
        Err(EngError::BadField(key))
    }
}

fn label(map: &Value, key: &'static str) -> EngResult<String> {
    match map.get(key).and_then(Value::as_str) {
        None => Ok(String::new()),
        Some(v)
            if v.len() <= NAME_MAX
                && v.chars()
                    .all(|c| c.is_ascii() && !c.is_control() && c != '"' && c != '\\') =>
        {
            Ok(v.to_owned())
        }
        Some(_) => Err(EngError::BadField(key)),
    }
}

fn pair(map: &Value, key: &'static str, range: (f64, f64)) -> EngResult<[f64; 2]> {
    let items = map
        .get(key)
        .and_then(Value::as_array)
        .filter(|a| a.len() == 2)
        .ok_or(EngError::BadField(key))?;
    let mut out = [0.0; 2];
    for (slot, item) in out.iter_mut().zip(items) {
        let value = item.as_f64().ok_or(EngError::BadField(key))?;
        if !value.is_finite() || value < range.0 || value > range.1 {
            return Err(EngError::BadField(key));
        }
        *slot = value;
    }
    Ok(out)
}

struct Pad {
    number: String,
    at: [f64; 2],
    size: [f64; 2],
    shape: &'static str,
    drill: Option<f64>,
}

fn pad(item: &Value) -> EngResult<Pad> {
    let shape = match item.get("shape").and_then(Value::as_str).unwrap_or("rect") {
        "rect" => "rect",
        "circle" => "circle",
        "oval" => "oval",
        _ => return Err(EngError::BadField("shape")),
    };
    let size = pair(item, "size", (0.1, 50.0))?;
    let drill = if item.get("drill").is_none_or(Value::is_null) {
        None
    } else {
        Some(number(item, "drill", (MIN_DRILL_MM, 20.0))?)
    };
    if drill.is_some_and(|d| d >= size[0].min(size[1])) {
        return Err(EngError::BadField("drill"));
    }
    Ok(Pad {
        number: word(item, "number")?.to_owned(),
        at: pair(item, "at", (-COORD_MM, COORD_MM))?,
        size,
        shape,
        drill,
    })
}

fn rotate(point: [f64; 2], degrees: f64) -> [f64; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        point[0] * cos + point[1] * sin,
        -point[0] * sin + point[1] * cos,
    ]
}

fn fmt(value: f64) -> String {
    let rounded = (value * 1_000_000.0).round() / 1_000_000.0;
    let mut text = format!("{rounded}");
    if text == "-0" {
        "0".clone_into(&mut text);
    }
    text
}

struct Part {
    reference: String,
    value: String,
    footprint: String,
    at: [f64; 2],
    rot: f64,
    pads: Vec<Pad>,
}

fn part(item: &Value) -> EngResult<Part> {
    let reference = word(item, "ref")?.to_owned();
    let footprint = match item.get("footprint") {
        None | Some(Value::Null) => format!("Nuxiva:{reference}"),
        Some(_) => format!("Nuxiva:{}", word(item, "footprint")?),
    };
    let pads = list(item, "pads", MAX_PADS)?
        .iter()
        .map(pad)
        .collect::<EngResult<Vec<_>>>()?;
    let mut seen = BTreeSet::new();
    if !pads.iter().all(|p| seen.insert(p.number.as_str())) {
        return Err(EngError::BadField("pads"));
    }
    if item
        .get("side")
        .and_then(Value::as_str)
        .is_some_and(|s| s != "top")
    {
        return Err(EngError::BadField("side"));
    }
    Ok(Part {
        reference,
        value: label(item, "value")?,
        footprint,
        at: pair(item, "at", (0.0, BOARD_MAX_MM))?,
        rot: optional(item, "rot", (-360.0, 360.0), 0.0)?,
        pads,
    })
}

fn pad_entry(out: &mut String, pad: &Pad, net: Option<(usize, &str)>) {
    let kind = if pad.drill.is_some() {
        "thru_hole"
    } else {
        "smd"
    };
    let layers = if pad.drill.is_some() {
        "\"*.Cu\" \"*.Mask\""
    } else {
        "\"F.Cu\" \"F.Paste\" \"F.Mask\""
    };
    let _ = write!(
        out,
        "    (pad \"{}\" {kind} {} (at {} {}) (size {} {})",
        pad.number,
        pad.shape,
        fmt(pad.at[0]),
        fmt(pad.at[1]),
        fmt(pad.size[0]),
        fmt(pad.size[1])
    );
    if let Some(drill) = pad.drill {
        let _ = write!(out, " (drill {})", fmt(drill));
    }
    let _ = write!(out, " (layers {layers})");
    if let Some((id, name)) = net {
        let _ = write!(out, " (net {id} \"{name}\")");
    }
    out.push_str(")\n");
}

type NetTable<'a> = (Vec<&'a str>, BTreeMap<String, usize>);

fn net_table<'a>(raw: &'a Value, parts: &[Part]) -> EngResult<NetTable<'a>> {
    let mut pin_net: BTreeMap<String, usize> = BTreeMap::new();
    let mut nets: Vec<&str> = Vec::new();
    if let Some(items) = raw.get("nets").and_then(Value::as_array) {
        if items.len() > MAX_NETS {
            return Err(EngError::BadField("nets"));
        }
        for item in items {
            let name = word(item, "name")?;
            if nets.contains(&name) {
                return Err(EngError::BadField("name"));
            }
            nets.push(name);
            let id = nets.len();
            for pin in list(item, "pins", MAX_PINS)? {
                let pin = pin.as_str().ok_or(EngError::BadField("pins"))?;
                let known = pin.split_once('.').is_some_and(|(r, n)| {
                    parts
                        .iter()
                        .any(|p| p.reference == r && p.pads.iter().any(|d| d.number == n))
                });
                if !known {
                    return Err(EngError::UnknownItem("pin"));
                }
                if pin_net.insert(pin.to_owned(), id).is_some() {
                    return Err(EngError::BadField("pins"));
                }
            }
        }
    }
    Ok((nets, pin_net))
}

fn outline(out: &mut String, width: f64, height: f64) {
    let corners = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
    for (start, end) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let _ = writeln!(
            out,
            "  (gr_line (start {} {}) (end {} {}) (stroke (width 0.1) (type default)) (layer \"Edge.Cuts\"))",
            fmt(start[0]),
            fmt(start[1]),
            fmt(end[0]),
            fmt(end[1])
        );
    }
}

fn footprint(
    out: &mut String,
    item: &Part,
    pin_net: &BTreeMap<String, usize>,
    nets: &[&str],
    size: (f64, f64),
) -> Vec<String> {
    let _ = writeln!(
        out,
        "  (footprint \"{}\" (layer \"F.Cu\") (at {} {} {})",
        item.footprint,
        fmt(item.at[0]),
        fmt(item.at[1]),
        fmt(item.rot)
    );
    let _ = writeln!(
        out,
        "    (fp_text reference \"{}\" (at 0 -2) (layer \"F.SilkS\") (effects (font (size 1 1) (thickness 0.15))))\n    (fp_text value \"{}\" (at 0 2) (layer \"F.Fab\") (effects (font (size 1 1) (thickness 0.15))))",
        item.reference, item.value
    );
    let mut outside = Vec::new();
    for pad in &item.pads {
        let key = format!("{}.{}", item.reference, pad.number);
        let net = pin_net
            .get(&key)
            .and_then(|id| nets.get(id.saturating_sub(1)).map(|n| (*id, *n)));
        pad_entry(out, pad, net);
        let offset = rotate(pad.at, item.rot);
        let (x, y) = (item.at[0] + offset[0], item.at[1] + offset[1]);
        if x < 0.0 || y < 0.0 || x > size.0 || y > size.1 {
            outside.push(key);
        }
    }
    out.push_str("  )\n");
    outside
}

pub fn build(input: &str) -> EngResult<Board> {
    if input.len() > crate::MAX_INPUT {
        return Err(EngError::TooLarge);
    }
    let raw: Value = serde_json::from_str(input).map_err(|_| EngError::BadJson)?;
    let title = label(&raw, "title")?;
    let spec = raw.get("board").ok_or(EngError::BadField("board"))?;
    let width = number(spec, "width_mm", (5.0, BOARD_MAX_MM))?;
    let height = number(spec, "height_mm", (5.0, BOARD_MAX_MM))?;
    let thickness = optional(spec, "thickness_mm", (0.4, 3.2), 1.6)?;
    let parts = list(&raw, "parts", MAX_PARTS)?
        .iter()
        .map(part)
        .collect::<EngResult<Vec<_>>>()?;
    let mut refs = BTreeSet::new();
    if !parts.iter().all(|p| refs.insert(p.reference.as_str())) {
        return Err(EngError::BadField("ref"));
    }
    let (nets, pin_net) = net_table(&raw, &parts)?;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "(kicad_pcb (version 20221018) (generator nuxiva)\n  (general (thickness {}))\n  (paper \"A4\")\n  {LAYERS}\n  (setup (pad_to_mask_clearance 0))",
        fmt(thickness)
    );
    out.push_str("  (net 0 \"\")\n");
    for (index, name) in nets.iter().enumerate() {
        let _ = writeln!(out, "  (net {} \"{name}\")", index.saturating_add(1));
    }
    let mut outside = Vec::new();
    for item in &parts {
        outside.extend(footprint(&mut out, item, &pin_net, &nets, (width, height)));
    }
    outline(&mut out, width, height);
    let tracks = tracks(&raw, &nets, width, height, &mut out)?;
    out.push_str(")\n");
    let report = json!({
        "title": title,
        "parts": parts.len(),
        "pads": parts.iter().map(|p| p.pads.len()).sum::<usize>(),
        "nets": nets.len(),
        "tracks": tracks,
        "board_mm": [width, height],
        "pads_outside_board": outside,
        "routed": tracks > 0,
        "notes": [
            "footprints are embedded with the given pads, not taken from a library",
            "run the design rule check before sending the board to a manufacturer",
            "pads without a net are left unconnected",
        ],
    });
    Ok(Board {
        file: out,
        report: serde_json::to_string(&report).map_err(|_| EngError::BadJson)?,
    })
}

fn tracks(
    raw: &Value,
    nets: &[&str],
    width: f64,
    height: f64,
    out: &mut String,
) -> EngResult<usize> {
    let Some(items) = raw.get("tracks").and_then(Value::as_array) else {
        return Ok(0);
    };
    if items.len() > MAX_TRACKS {
        return Err(EngError::BadField("tracks"));
    }
    for item in items {
        let name = word(item, "net")?;
        let id = nets
            .iter()
            .position(|n| *n == name)
            .ok_or(EngError::UnknownItem("net"))?
            .saturating_add(1);
        let layer = match item.get("layer").and_then(Value::as_str).unwrap_or("F.Cu") {
            "F.Cu" => "F.Cu",
            "B.Cu" => "B.Cu",
            _ => return Err(EngError::BadField("layer")),
        };
        let from = pair(item, "from", (0.0, BOARD_MAX_MM))?;
        let to = pair(item, "to", (0.0, BOARD_MAX_MM))?;
        if from[0].max(to[0]) > width || from[1].max(to[1]) > height {
            return Err(EngError::BadField("to"));
        }
        let size = optional(item, "width_mm", (MIN_TRACK_MM, 10.0), 0.25)?;
        let _ = writeln!(
            out,
            "  (segment (start {} {}) (end {} {}) (width {}) (layer \"{layer}\") (net {id}))",
            fmt(from[0]),
            fmt(from[1]),
            fmt(to[0]),
            fmt(to[1]),
            fmt(size)
        );
    }
    Ok(items.len())
}
