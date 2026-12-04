#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::many_single_char_names,
    clippy::needless_range_loop
)]

mod earclip;
pub mod mesh;
mod shapes;
mod step;
mod zip;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::error::{HoloError, HoloResult};
use mesh::{Mesh, V3};

const MAX_TRIANGLES: usize = 2_000_000;
const MAX_STEP_TRIANGLES: usize = 150_000;
const MAX_EXTENT_MM: f64 = 1_000.0;
const DEFAULT_COLOR: &str = "#808080";

#[derive(Debug)]
pub struct Export {
    pub bytes: Vec<u8>,
    pub report: String,
}

struct Piece {
    name: String,
    color: String,
    mesh: Mesh,
}

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

fn num(value: &Value) -> f64 {
    value.as_f64().filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn vec3(value: &Value, key: &str) -> V3 {
    let list = at(value, key);
    [0, 1, 2].map(|i| num(list.get(i).unwrap_or(&Value::Null)))
}

fn text(value: &Value, key: &str) -> String {
    at(value, key).as_str().unwrap_or_default().to_owned()
}

fn color(value: &Value) -> String {
    let raw = text(value, "color");
    let ok = raw.len() == 7
        && raw.starts_with('#')
        && raw.chars().skip(1).all(|c| c.is_ascii_hexdigit());
    if ok {
        raw.to_ascii_uppercase()
    } else {
        DEFAULT_COLOR.to_owned()
    }
}

fn profile(value: &Value) -> Vec<[f64; 2]> {
    at(value, "profile")
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| {
                    [
                        num(r.get(0).unwrap_or(&Value::Null)),
                        num(r.get(1).unwrap_or(&Value::Null)),
                    ]
                })
                .collect()
        })
        .unwrap_or_default()
}

fn piece(part: &Value, zyx: bool) -> Result<Piece, (String, &'static str)> {
    let name = {
        let label = text(part, "label");
        if label.is_empty() {
            text(part, "name")
        } else {
            label
        }
    };
    let fail = |why| (name.clone(), why);
    let (mut mesh, scale) = shapes::build(
        &text(part, "shape"),
        vec3(part, "half"),
        num(at(part, "tube")),
        &profile(part),
    )
    .ok_or_else(|| fail("shape"))?;
    mesh.transform(scale, vec3(part, "rot"), zyx, vec3(part, "at"));
    mesh.weld();
    mesh.orient().map_err(|f| {
        fail(match f {
            mesh::Fault::NonManifold => "non_manifold",
            mesh::Fault::Open => "open",
            mesh::Fault::Empty => "empty",
        })
    })?;
    Ok(Piece {
        name,
        color: color(part),
        mesh,
    })
}

fn escape(raw: &str) -> String {
    raw.chars().fold(String::new(), |mut out, c| {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
        out
    })
}

fn bed(pieces: &mut [Piece], mm: f64) -> Option<V3> {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for piece in pieces.iter_mut() {
        for p in &mut piece.mesh.v {
            *p = [p[0] * mm, -p[2] * mm, p[1] * mm];
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    for piece in pieces.iter_mut() {
        for p in &mut piece.mesh.v {
            *p = [p[0] - lo[0], p[1] - lo[1], p[2] - lo[2]];
        }
    }
    Some([hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]])
}

fn model(title: &str, pieces: &[Piece]) -> String {
    let mut palette: BTreeMap<&str, usize> = BTreeMap::new();
    for piece in pieces {
        let next = palette.len();
        palette.entry(piece.color.as_str()).or_insert(next);
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n",
    );
    let _ = writeln!(
        xml,
        " <metadata name=\"Title\">{}</metadata>\n <resources>\n  <basematerials id=\"1\">",
        escape(title)
    );
    let mut ordered: Vec<(&&str, &usize)> = palette.iter().collect();
    ordered.sort_by_key(|(_, i)| **i);
    for (hex, _) in &ordered {
        let _ = writeln!(xml, "   <base name=\"{hex}\" displaycolor=\"{hex}FF\"/>");
    }
    xml.push_str("  </basematerials>\n");
    for (index, piece) in pieces.iter().enumerate() {
        let id = index + 2;
        let pindex = palette.get(piece.color.as_str()).copied().unwrap_or(0);
        let _ = writeln!(
            xml,
            "  <object id=\"{id}\" type=\"model\" name=\"{}\" pid=\"1\" pindex=\"{pindex}\">\n   <mesh>\n    <vertices>",
            escape(&piece.name)
        );
        for p in &piece.mesh.v {
            let _ = writeln!(
                xml,
                "     <vertex x=\"{:.4}\" y=\"{:.4}\" z=\"{:.4}\"/>",
                p[0], p[1], p[2]
            );
        }
        xml.push_str("    </vertices>\n    <triangles>\n");
        for t in &piece.mesh.t {
            let _ = writeln!(
                xml,
                "     <triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
                t[0], t[1], t[2]
            );
        }
        xml.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    xml.push_str(" </resources>\n <build>\n");
    for index in 0..pieces.len() {
        let _ = writeln!(xml, "  <item objectid=\"{}\"/>", index + 2);
    }
    xml.push_str(" </build>\n</model>\n");
    xml
}

const TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>";
const RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>";

struct Prepared {
    pieces: Vec<Piece>,
    size: V3,
    title: String,
    parts_total: usize,
    skipped: usize,
    failed: Vec<Value>,
    triangles: usize,
}

fn prepare_pieces(
    scene_json: &str,
    extent_mm: f64,
    include_hypothesis: bool,
) -> HoloResult<Prepared> {
    if scene_json.len() > crate::MAX_INPUT {
        return Err(HoloError::TooLarge);
    }
    if !extent_mm.is_finite() || extent_mm <= 0.0 || extent_mm > MAX_EXTENT_MM {
        return Err(HoloError::BadModel);
    }
    let scene: Value = serde_json::from_str(scene_json).map_err(|_| HoloError::BadJson)?;
    let parts = at(&scene, "parts")
        .as_array()
        .filter(|p| !p.is_empty())
        .ok_or(HoloError::NoParts)?;
    let zyx = text(&scene, "euler") == "ZYX";
    let radius = num(at(&scene, "radius")).max(f64::EPSILON);
    let (mut pieces, mut failed, mut skipped) = (Vec::new(), Vec::new(), 0usize);
    for part in parts {
        if !include_hypothesis && at(part, "hypothesis").as_bool().unwrap_or(false) {
            skipped += 1;
            continue;
        }
        match piece(part, zyx) {
            Ok(p) => pieces.push(p),
            Err((name, why)) => failed.push(json!({"name": name, "why": why})),
        }
    }
    if pieces.is_empty() {
        return Err(HoloError::NoParts);
    }
    let triangles: usize = pieces.iter().map(|p| p.mesh.t.len()).sum();
    if triangles > MAX_TRIANGLES {
        return Err(HoloError::TooLarge);
    }
    let size = bed(&mut pieces, extent_mm / (2.0 * radius)).ok_or(HoloError::NoParts)?;
    Ok(Prepared {
        pieces,
        size,
        title: text(&scene, "title"),
        parts_total: parts.len(),
        skipped,
        failed,
        triangles,
    })
}

fn report_of(prep: &Prepared, bytes: usize, notes: &[&str]) -> HoloResult<String> {
    let volume_cm3: f64 = prep.pieces.iter().map(|p| p.mesh.volume()).sum::<f64>() / 1000.0;
    let report = json!({
        "title": prep.title,
        "parts_total": prep.parts_total,
        "parts_exported": prep.pieces.len(),
        "skipped_hypothesis": prep.skipped,
        "failed": prep.failed,
        "triangles": prep.triangles,
        "size_mm": prep.size.map(|v| (v * 10.0).round() / 10.0),
        "volume_cm3_upper_bound": (volume_cm3 * 10.0).round() / 10.0,
        "colors": prep.pieces.iter().map(|p| p.color.as_str()).collect::<std::collections::BTreeSet<_>>().len(),
        "printable": prep.failed.is_empty(),
        "bytes": bytes,
        "notes": notes,
    });
    serde_json::to_string(&report).map_err(|_| HoloError::BadJson)
}

pub fn export(scene_json: &str, extent_mm: f64, include_hypothesis: bool) -> HoloResult<Export> {
    let prep = prepare_pieces(scene_json, extent_mm, include_hypothesis)?;
    let xml = model(&prep.title, &prep.pieces);
    let bytes = zip::store(&[
        ("[Content_Types].xml", TYPES.as_bytes()),
        ("_rels/.rels", RELS.as_bytes()),
        ("3D/3dmodel.model", xml.as_bytes()),
    ]);
    let report = report_of(
        &prep,
        bytes.len(),
        &[
            "overlapping parts are merged by the slicer",
            "volume counts overlaps twice",
            "shape is a visual model, not an engineering design",
        ],
    )?;
    Ok(Export { bytes, report })
}

pub fn export_step(
    scene_json: &str,
    extent_mm: f64,
    include_hypothesis: bool,
) -> HoloResult<Export> {
    let prep = prepare_pieces(scene_json, extent_mm, include_hypothesis)?;
    if prep.triangles > MAX_STEP_TRIANGLES {
        return Err(HoloError::TooLarge);
    }
    let bytes = step::write(&prep.title, &prep.pieces_view()).into_bytes();
    let report = report_of(
        &prep,
        bytes.len(),
        &[
            "solids are exact planar-face shells made from the triangulated shape, not parametric geometry",
            "shape is a visual model, not an engineering design",
        ],
    )?;
    Ok(Export { bytes, report })
}

impl Prepared {
    fn pieces_view(&self) -> Vec<step::Solid<'_>> {
        self.pieces
            .iter()
            .map(|p| step::Solid {
                name: &p.name,
                color: &p.color,
                mesh: &p.mesh,
            })
            .collect()
    }
}

#[cfg(test)]
#[must_use]
pub fn crc32_for_tests(data: &[u8]) -> u32 {
    zip::crc32(data)
}
