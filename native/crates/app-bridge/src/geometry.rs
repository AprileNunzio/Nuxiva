use blender_bridge::Vec3;

pub type V3 = [f64; 3];
pub type M3 = [[f64; 3]; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Godot,
    Unity,
    Unreal,
}

const IDENTITY: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[must_use]
pub fn widen(v: Vec3) -> V3 {
    [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
}

#[must_use]
pub fn mul(a: &M3, b: &M3) -> M3 {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| at(a, i, k) * at(b, k, j)).sum();
        }
    }
    out
}

fn at(m: &M3, i: usize, j: usize) -> f64 {
    m.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.0)
}

#[must_use]
pub fn apply(m: &M3, v: V3) -> V3 {
    let mut out = [0.0; 3];
    for (i, cell) in out.iter_mut().enumerate() {
        *cell = (0..3)
            .map(|k| at(m, i, k) * v.get(k).copied().unwrap_or(0.0))
            .sum();
    }
    out
}

#[must_use]
pub fn transpose(m: &M3) -> M3 {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = at(m, j, i);
        }
    }
    out
}

#[must_use]
pub fn euler_xyz(deg: V3) -> M3 {
    let [x, y, z] = deg.map(f64::to_radians);
    let rx = [
        [1.0, 0.0, 0.0],
        [0.0, x.cos(), -x.sin()],
        [0.0, x.sin(), x.cos()],
    ];
    let ry = [
        [y.cos(), 0.0, y.sin()],
        [0.0, 1.0, 0.0],
        [-y.sin(), 0.0, y.cos()],
    ];
    let rz = [
        [z.cos(), -z.sin(), 0.0],
        [z.sin(), z.cos(), 0.0],
        [0.0, 0.0, 1.0],
    ];
    mul(&rz, &mul(&ry, &rx))
}

#[must_use]
pub fn scaled(m: &M3, s: V3) -> M3 {
    mul(m, &[[s[0], 0.0, 0.0], [0.0, s[1], 0.0], [0.0, 0.0, s[2]]])
}

#[must_use]
pub fn column(m: &M3, j: usize) -> V3 {
    [at(m, 0, j), at(m, 1, j), at(m, 2, j)]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: V3) -> V3 {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-9 {
        [0.0, 0.0, 1.0]
    } else {
        v.map(|c| c / len)
    }
}

#[must_use]
pub fn look_at(eye: V3, target: V3) -> M3 {
    let z = normalize(sub(eye, target));
    let up = if z[2].abs() > 0.999 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let x = normalize(cross(up, z));
    let y = cross(z, x);
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

const fn basis(frame: Frame) -> M3 {
    match frame {
        Frame::Godot => [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
        Frame::Unity => [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
        Frame::Unreal => [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
    }
}

const fn unit(frame: Frame) -> f64 {
    match frame {
        Frame::Unreal => 100.0,
        Frame::Godot | Frame::Unity => 1.0,
    }
}

#[must_use]
pub fn point(frame: Frame, v: V3) -> V3 {
    apply(&basis(frame), v).map(|c| c * unit(frame))
}

#[must_use]
pub fn direction(frame: Frame, v: V3) -> V3 {
    normalize(apply(&basis(frame), v))
}

#[must_use]
pub fn rotation(frame: Frame, m: &M3) -> M3 {
    let c = basis(frame);
    mul(&c, &mul(m, &transpose(&c)))
}

#[must_use]
pub fn oriented(frame: Frame, m: &M3) -> M3 {
    mul(&basis(frame), m)
}

#[must_use]
pub fn axes(frame: Frame, s: V3) -> V3 {
    let c = basis(frame);
    let mut out = [0.0; 3];
    for (i, cell) in out.iter_mut().enumerate() {
        *cell = (0..3)
            .map(|k| at(&c, i, k).abs() * s.get(k).copied().unwrap_or(0.0))
            .sum();
    }
    out
}

#[must_use]
pub fn light_direction(rotation_deg: V3) -> V3 {
    apply(&euler_xyz(rotation_deg), [0.0, 0.0, -1.0])
}

#[must_use]
pub fn round(v: f64) -> f64 {
    let r = (v * 1e5).round() / 1e5;
    if r == 0.0 { 0.0 } else { r }
}

#[must_use]
pub const fn identity() -> M3 {
    IDENTITY
}

#[must_use]
pub fn quaternion(m: &M3) -> [f64; 4] {
    let trace = at(m, 0, 0) + at(m, 1, 1) + at(m, 2, 2);
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [
            (at(m, 2, 1) - at(m, 1, 2)) / s,
            (at(m, 0, 2) - at(m, 2, 0)) / s,
            (at(m, 1, 0) - at(m, 0, 1)) / s,
            0.25 * s,
        ]
    } else if at(m, 0, 0) > at(m, 1, 1) && at(m, 0, 0) > at(m, 2, 2) {
        let s = (1.0 + at(m, 0, 0) - at(m, 1, 1) - at(m, 2, 2)).sqrt() * 2.0;
        [
            0.25 * s,
            (at(m, 0, 1) + at(m, 1, 0)) / s,
            (at(m, 0, 2) + at(m, 2, 0)) / s,
            (at(m, 2, 1) - at(m, 1, 2)) / s,
        ]
    } else if at(m, 1, 1) > at(m, 2, 2) {
        let s = (1.0 + at(m, 1, 1) - at(m, 0, 0) - at(m, 2, 2)).sqrt() * 2.0;
        [
            (at(m, 0, 1) + at(m, 1, 0)) / s,
            0.25 * s,
            (at(m, 1, 2) + at(m, 2, 1)) / s,
            (at(m, 0, 2) - at(m, 2, 0)) / s,
        ]
    } else {
        let s = (1.0 + at(m, 2, 2) - at(m, 0, 0) - at(m, 1, 1)).sqrt() * 2.0;
        [
            (at(m, 0, 2) + at(m, 2, 0)) / s,
            (at(m, 1, 2) + at(m, 2, 1)) / s,
            0.25 * s,
            (at(m, 1, 0) - at(m, 0, 1)) / s,
        ]
    };
    if q[3] < 0.0 { q.map(|c| -c) } else { q }
}
