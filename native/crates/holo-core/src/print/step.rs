#![allow(
    clippy::cast_precision_loss,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing
)]

use std::collections::HashMap;
use std::fmt::Write as _;

use super::mesh::Mesh;

pub struct Solid<'a> {
    pub name: &'a str,
    pub color: &'a str,
    pub mesh: &'a Mesh,
}

struct Writer {
    body: String,
    next: usize,
}

impl Writer {
    fn add(&mut self, entity: &str) -> usize {
        let id = self.next;
        self.next += 1;
        let _ = writeln!(self.body, "#{id}={entity};");
        id
    }
}

fn quote(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            c if c.is_control() => {}
            _ => out.push('_'),
        }
    }
    out
}

fn real(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let mut text = format!("{v:.6}");
    if !text.contains('.') {
        text.push('.');
    }
    text
}

fn channel(hex: &str, at: usize) -> f64 {
    hex.get(at..at + 2)
        .and_then(|h| u8::from_str_radix(h, 16).ok())
        .map_or(0.5, |v| f64::from(v) / 255.0)
}

fn identifier(raw: &str) -> String {
    let kept: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(40)
        .collect();
    if kept.is_empty() {
        "model".to_owned()
    } else {
        kept
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = length(a);
    if n < 1e-12 {
        [0.0, 0.0, 1.0]
    } else {
        [a[0] / n, a[1] / n, a[2] / n]
    }
}

fn point(w: &mut Writer, p: [f64; 3]) -> usize {
    w.add(&format!(
        "CARTESIAN_POINT('',({},{},{}))",
        real(p[0]),
        real(p[1]),
        real(p[2])
    ))
}

fn direction(w: &mut Writer, d: [f64; 3]) -> usize {
    w.add(&format!(
        "DIRECTION('',({},{},{}))",
        real(d[0]),
        real(d[1]),
        real(d[2])
    ))
}

fn solid_brep(w: &mut Writer, solid: &Solid<'_>) -> usize {
    let mesh = solid.mesh;
    let vertices: Vec<usize> = mesh
        .v
        .iter()
        .map(|p| {
            let at = point(w, *p);
            w.add(&format!("VERTEX_POINT('',#{at})"))
        })
        .collect();
    let mut edges: HashMap<(u32, u32), usize> = HashMap::new();
    let mut faces = Vec::with_capacity(mesh.t.len());
    for t in &mesh.t {
        let mut oriented = Vec::with_capacity(3);
        for k in 0..3 {
            let (from, to) = (t[k], t[(k + 1) % 3]);
            let key = (from.min(to), from.max(to));
            let edge = if let Some(id) = edges.get(&key) {
                *id
            } else {
                let (lo, hi) = (mesh.v[key.0 as usize], mesh.v[key.1 as usize]);
                let span = sub(hi, lo);
                let origin = point(w, lo);
                let dir = direction(w, unit(span));
                let vector = w.add(&format!("VECTOR('',#{dir},{})", real(length(span))));
                let line = w.add(&format!("LINE('',#{origin},#{vector})"));
                let id = w.add(&format!(
                    "EDGE_CURVE('',#{},#{},#{line},.T.)",
                    vertices[key.0 as usize], vertices[key.1 as usize]
                ));
                edges.insert(key, id);
                id
            };
            let sense = if from < to { ".T." } else { ".F." };
            oriented.push(w.add(&format!("ORIENTED_EDGE('',*,*,#{edge},{sense})")));
        }
        let list = oriented
            .iter()
            .map(|i| format!("#{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let ring = w.add(&format!("EDGE_LOOP('',({list}))"));
        let bound = w.add(&format!("FACE_OUTER_BOUND('',#{ring},.T.)"));
        let (a, b, c) = (
            mesh.v[t[0] as usize],
            mesh.v[t[1] as usize],
            mesh.v[t[2] as usize],
        );
        let normal = unit(cross(sub(b, a), sub(c, a)));
        let origin = point(w, a);
        let axis_dir = direction(w, normal);
        let ref_dir = direction(w, unit(sub(b, a)));
        let frame = w.add(&format!(
            "AXIS2_PLACEMENT_3D('',#{origin},#{axis_dir},#{ref_dir})"
        ));
        let plane = w.add(&format!("PLANE('',#{frame})"));
        faces.push(w.add(&format!("ADVANCED_FACE('',(#{bound}),#{plane},.T.)")));
    }
    let list = faces
        .iter()
        .map(|f| format!("#{f}"))
        .collect::<Vec<_>>()
        .join(",");
    let shell = w.add(&format!("CLOSED_SHELL('',({list}))"));
    w.add(&format!(
        "MANIFOLD_SOLID_BREP('{}',#{shell})",
        quote(solid.name)
    ))
}

pub fn write(title: &str, solids: &[Solid<'_>]) -> String {
    let mut w = Writer {
        body: String::new(),
        next: 1,
    };
    let app = w.add("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
    w.add(&format!(
        "APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"
    ));
    let pdc = w.add(&format!(
        "PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"
    ));
    let pc = w.add(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let name = quote(title);
    let product = w.add(&format!(
        "PRODUCT('{}','{name}','',(#{pc}))",
        identifier(title)
    ));
    let pdf = w.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let pd = w.add(&format!("PRODUCT_DEFINITION('design','',#{pdf},#{pdc})"));
    let pds = w.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
    let origin = w.add("CARTESIAN_POINT('',(0.,0.,0.))");
    let z = w.add("DIRECTION('',(0.,0.,1.))");
    let x = w.add("DIRECTION('',(1.,0.,0.))");
    let axis = w.add(&format!("AXIS2_PLACEMENT_3D('',#{origin},#{z},#{x})"));
    let length = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
    let angle = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
    let solid_angle = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
    let uncertainty = w.add(&format!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-05),#{length},'distance_accuracy_value','')"
    ));
    let context = w.add(&format!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{uncertainty}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid_angle}))REPRESENTATION_CONTEXT('context','3D'))"
    ));
    let mut breps = Vec::new();
    let mut styled = Vec::new();
    for solid in solids {
        let brep = solid_brep(&mut w, solid);
        let rgb = w.add(&format!(
            "COLOUR_RGB('',{},{},{})",
            real(channel(solid.color, 1)),
            real(channel(solid.color, 3)),
            real(channel(solid.color, 5))
        ));
        let fill = w.add(&format!("FILL_AREA_STYLE_COLOUR('',#{rgb})"));
        let fas = w.add(&format!("FILL_AREA_STYLE('',(#{fill}))"));
        let sfa = w.add(&format!("SURFACE_STYLE_FILL_AREA(#{fas})"));
        let ssside = w.add(&format!("SURFACE_SIDE_STYLE('',(#{sfa}))"));
        let ssu = w.add(&format!("SURFACE_STYLE_USAGE(.BOTH.,#{ssside})"));
        let psa = w.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{ssu}))"));
        styled.push(w.add(&format!("STYLED_ITEM('',(#{psa}),#{brep})")));
        breps.push(brep);
    }
    let items = std::iter::once(axis)
        .chain(breps.iter().copied())
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let shape = w.add(&format!(
        "ADVANCED_BREP_SHAPE_REPRESENTATION('',({items}),#{context})"
    ));
    w.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{shape})"));
    let style_list = styled
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    w.add(&format!(
        "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({style_list}),#{context})"
    ));
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('{name}'),'2;1');\nFILE_NAME('{name}.step','1970-01-01T00:00:00',(''),(''),'nuxiva','nuxiva','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        w.body
    )
}
