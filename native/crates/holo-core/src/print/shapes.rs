use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::earclip;
use super::mesh::{Mesh, V3, cross};

pub const SEG: usize = 48;

pub fn build(shape: &str, half: V3, tube: f64, profile: &[[f64; 2]]) -> Option<(Mesh, V3)> {
    let tube = tube.clamp(0.02, 0.9);
    let [hx, hy, hz] = half;
    Some(match shape {
        "box" => (cuboid(), half),
        "wedge" => (wedge(), half),
        "cylinder" => (lathe(&[[1.0, -1.0], [1.0, 1.0]], SEG), half),
        "cone" => (lathe(&[[1.0, -1.0], [0.0, 1.0]], SEG), half),
        "capsule" => (
            lathe(&capsule_profile(hx, hy), SEG),
            [1.0, 1.0, hz / hx.max(1e-4)],
        ),
        "torus" => (torus(1.0 - tube, tube), [hx, hy / tube, hz]),
        "lathe" if profile.len() >= 2 => (lathe(profile, SEG), half),
        "extrude" if profile.len() >= 3 => (extrude(profile)?, half),
        "helix" => (tube_along(&helix_path(), tube, 12), half),
        "spiral" => (
            tube_along(&spiral_path(), tube, 10),
            [hx, hy / tube.max(0.01), hz],
        ),
        "sphere" => (lathe(&sphere_profile(), SEG), half),
        _ => return None,
    })
}

fn cuboid() -> Mesh {
    let mut m = Mesh::default();
    let ids: Vec<u32> = (0..8)
        .map(|i| {
            m.vertex([
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            ])
        })
        .collect();
    for [a, b, c, d] in [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ] {
        m.quad(ids[a], ids[b], ids[c], ids[d]);
    }
    m
}

fn wedge() -> Mesh {
    let mut m = Mesh::default();
    let base = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0]];
    let lo: Vec<u32> = base.iter().map(|p| m.vertex([p[0], p[1], -1.0])).collect();
    let hi: Vec<u32> = base.iter().map(|p| m.vertex([p[0], p[1], 1.0])).collect();
    m.tri(lo[0], lo[1], lo[2]);
    m.tri(hi[0], hi[1], hi[2]);
    for k in 0..3 {
        let n = (k + 1) % 3;
        m.quad(lo[k], lo[n], hi[n], hi[k]);
    }
    m
}

fn lathe(profile: &[[f64; 2]], seg: usize) -> Mesh {
    let mut m = Mesh::default();
    let rows: Vec<Vec<u32>> = profile
        .iter()
        .map(|p| {
            (0..=seg)
                .map(|i| {
                    let a = TAU * i as f64 / seg as f64;
                    m.vertex([p[0].max(0.0) * a.cos(), p[1], p[0].max(0.0) * a.sin()])
                })
                .collect()
        })
        .collect();
    for pair in rows.windows(2) {
        for i in 0..seg {
            m.quad(pair[0][i], pair[0][i + 1], pair[1][i + 1], pair[1][i]);
        }
    }
    for (index, edge) in [
        (0usize, profile.first()),
        (rows.len().saturating_sub(1), profile.last()),
    ] {
        let Some(p) = edge else { continue };
        if p[0] > 1e-9 {
            let centre = m.vertex([0.0, p[1], 0.0]);
            for i in 0..seg {
                m.tri(centre, rows[index][i], rows[index][i + 1]);
            }
        }
    }
    m
}

fn capsule_profile(r: f64, half: f64) -> Vec<[f64; 2]> {
    let body = (half - r).max(0.0);
    let low = (0..=16).map(|i| {
        let a = -FRAC_PI_2 + (f64::from(i) / 16.0) * FRAC_PI_2;
        [a.cos() * r, a.sin() * r - body]
    });
    let high = (0..=16).map(|i| {
        let a = (f64::from(i) / 16.0) * FRAC_PI_2;
        [a.cos() * r, a.sin() * r + body]
    });
    let mut pts: Vec<[f64; 2]> = low.chain(high).collect();
    if let Some(first) = pts.first_mut() {
        first[0] = 0.0;
    }
    if let Some(last) = pts.last_mut() {
        last[0] = 0.0;
    }
    pts
}

fn sphere_profile() -> Vec<[f64; 2]> {
    let n = SEG / 2;
    (0..=n)
        .map(|i| {
            let a = -FRAC_PI_2 + PI * i as f64 / n as f64;
            [a.cos().max(0.0), a.sin()]
        })
        .collect()
}

fn torus(major: f64, minor: f64) -> Mesh {
    let (nu, nv) = (SEG * 2, 24usize);
    let mut m = Mesh::default();
    let rows: Vec<Vec<u32>> = (0..=nu)
        .map(|i| {
            let u = TAU * i as f64 / nu as f64;
            (0..=nv)
                .map(|j| {
                    let v = TAU * j as f64 / nv as f64;
                    let r = major + minor * v.cos();
                    m.vertex([r * u.cos(), minor * v.sin(), r * u.sin()])
                })
                .collect()
        })
        .collect();
    for i in 0..nu {
        for j in 0..nv {
            m.quad(
                rows[i][j],
                rows[i + 1][j],
                rows[i + 1][j + 1],
                rows[i][j + 1],
            );
        }
    }
    m
}

fn crosses(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn simple(profile: &[[f64; 2]]) -> bool {
    let n = profile.len();
    (0..n).all(|i| {
        (i + 2..n).all(|j| {
            (i == 0 && j == n - 1)
                || !crosses(
                    profile[i],
                    profile[(i + 1) % n],
                    profile[j],
                    profile[(j + 1) % n],
                )
        })
    })
}

fn extrude(profile: &[[f64; 2]]) -> Option<Mesh> {
    if !simple(profile) {
        return None;
    }
    let tris = earclip::triangulate(profile)?;
    let mut m = Mesh::default();
    let lo: Vec<u32> = profile
        .iter()
        .map(|p| m.vertex([p[0], -1.0, p[1]]))
        .collect();
    let hi: Vec<u32> = profile
        .iter()
        .map(|p| m.vertex([p[0], 1.0, p[1]]))
        .collect();
    for t in tris {
        m.tri(lo[t[0]], lo[t[1]], lo[t[2]]);
        m.tri(hi[t[0]], hi[t[1]], hi[t[2]]);
    }
    for k in 0..profile.len() {
        let n = (k + 1) % profile.len();
        m.quad(lo[k], lo[n], hi[n], hi[k]);
    }
    Some(m)
}

fn helix_path() -> Vec<V3> {
    (0..=360)
        .map(|i| {
            let t = f64::from(i) / 360.0;
            let a = t * TAU * 3.0;
            [a.cos(), t * 2.0 - 1.0, a.sin()]
        })
        .collect()
}

fn spiral_path() -> Vec<V3> {
    (0..=240)
        .map(|i| {
            let t = f64::from(i) / 240.0;
            let a = t * 5.2;
            [t * a.cos(), 0.0, t * a.sin()]
        })
        .collect()
}

fn normalize(v: V3) -> V3 {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-12 {
        [0.0, 0.0, 0.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

fn tube_along(path: &[V3], radius: f64, sides: usize) -> Mesh {
    let mut m = Mesh::default();
    let mut normal = [0.0, 0.0, 0.0];
    let mut rows: Vec<Vec<u32>> = Vec::new();
    for (i, p) in path.iter().enumerate() {
        let next = path.get(i + 1).copied().unwrap_or(*p);
        let prev = if i == 0 { *p } else { path[i - 1] };
        let tangent = normalize([next[0] - prev[0], next[1] - prev[1], next[2] - prev[2]]);
        if i == 0 || normal == [0.0, 0.0, 0.0] {
            let seed = if tangent[1].abs() < 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            normal = normalize(cross(tangent, seed));
        } else {
            let along = normal[0] * tangent[0] + normal[1] * tangent[1] + normal[2] * tangent[2];
            normal = normalize([
                normal[0] - tangent[0] * along,
                normal[1] - tangent[1] * along,
                normal[2] - tangent[2] * along,
            ]);
        }
        let binormal = normalize(cross(tangent, normal));
        rows.push(
            (0..=sides)
                .map(|k| {
                    let a = TAU * k as f64 / sides as f64;
                    let (s, c) = a.sin_cos();
                    m.vertex([
                        p[0] + radius * (c * normal[0] + s * binormal[0]),
                        p[1] + radius * (c * normal[1] + s * binormal[1]),
                        p[2] + radius * (c * normal[2] + s * binormal[2]),
                    ])
                })
                .collect(),
        );
    }
    for pair in rows.windows(2) {
        for k in 0..sides {
            m.quad(pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k]);
        }
    }
    for (index, p) in [
        (0usize, path.first()),
        (rows.len().saturating_sub(1), path.last()),
    ] {
        let Some(p) = p else { continue };
        let centre = m.vertex(*p);
        for k in 0..sides {
            m.tri(centre, rows[index][k], rows[index][k + 1]);
        }
    }
    m
}
