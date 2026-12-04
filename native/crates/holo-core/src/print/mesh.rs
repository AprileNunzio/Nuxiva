use std::collections::{HashMap, VecDeque};

pub type V3 = [f64; 3];

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub v: Vec<V3>,
    pub t: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NonManifold,
    Open,
    Empty,
}

impl Mesh {
    pub fn vertex(&mut self, p: V3) -> u32 {
        self.v.push(p);
        u32::try_from(self.v.len().saturating_sub(1)).unwrap_or(u32::MAX)
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.t.push([a, b, c]);
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    pub fn transform(&mut self, scale: V3, rot_deg: V3, zyx: bool, at: V3) {
        let (rx, ry, rz) = (
            rot_deg[0].to_radians(),
            rot_deg[1].to_radians(),
            rot_deg[2].to_radians(),
        );
        for p in &mut self.v {
            let mut q = [p[0] * scale[0], p[1] * scale[1], p[2] * scale[2]];
            let order: [usize; 3] = if zyx { [0, 1, 2] } else { [2, 1, 0] };
            for axis in order {
                q = rotate(q, axis, [rx, ry, rz][axis]);
            }
            *p = [q[0] + at[0], q[1] + at[1], q[2] + at[2]];
        }
    }

    pub fn weld(&mut self) {
        let mut seen: HashMap<[i64; 3], u32> = HashMap::new();
        let mut map = Vec::with_capacity(self.v.len());
        let mut kept: Vec<V3> = Vec::new();
        for p in &self.v {
            let key = [quant(p[0]), quant(p[1]), quant(p[2])];
            let id = *seen.entry(key).or_insert_with(|| {
                kept.push(*p);
                u32::try_from(kept.len().saturating_sub(1)).unwrap_or(u32::MAX)
            });
            map.push(id);
        }
        let remap = |i: u32| map.get(i as usize).copied().unwrap_or(0);
        self.t = self
            .t
            .iter()
            .map(|t| [remap(t[0]), remap(t[1]), remap(t[2])])
            .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            .collect();
        self.v = kept;
    }

    #[must_use]
    pub fn volume(&self) -> f64 {
        self.t
            .iter()
            .map(|t| {
                let (a, b, c) = (
                    self.v[t[0] as usize],
                    self.v[t[1] as usize],
                    self.v[t[2] as usize],
                );
                dot(a, cross(b, c)) / 6.0
            })
            .sum()
    }

    pub fn orient(&mut self) -> Result<(), Fault> {
        if self.t.is_empty() {
            return Err(Fault::Empty);
        }
        let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (i, t) in self.t.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edges.entry((a.min(b), a.max(b))).or_default().push(i);
            }
        }
        if edges.values().any(|users| users.len() > 2) {
            return Err(Fault::NonManifold);
        }
        if edges.values().any(|users| users.len() < 2) {
            return Err(Fault::Open);
        }
        let mut done = vec![false; self.t.len()];
        for start in 0..self.t.len() {
            if done[start] {
                continue;
            }
            done[start] = true;
            let mut queue = VecDeque::from([start]);
            while let Some(i) = queue.pop_front() {
                let t = self.t[i];
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let Some(users) = edges.get(&(a.min(b), a.max(b))) else {
                        continue;
                    };
                    for &j in users {
                        if j == i || done[j] {
                            continue;
                        }
                        if has_directed(&self.t[j], a, b) {
                            self.t[j].swap(0, 1);
                        }
                        done[j] = true;
                        queue.push_back(j);
                    }
                }
            }
        }
        if self.volume() < 0.0 {
            for t in &mut self.t {
                t.swap(0, 1);
            }
        }
        Ok(())
    }
}

fn has_directed(t: &[u32; 3], a: u32, b: u32) -> bool {
    (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b)
}

fn quant(value: f64) -> i64 {
    (value * 1e6).round() as i64
}

fn rotate(p: V3, axis: usize, angle: f64) -> V3 {
    let (s, c) = angle.sin_cos();
    match axis {
        0 => [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c],
        1 => [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c],
        _ => [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]],
    }
}

#[must_use]
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[must_use]
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
