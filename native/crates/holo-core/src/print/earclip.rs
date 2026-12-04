pub fn triangulate(points: &[[f64; 2]]) -> Option<Vec<[usize; 3]>> {
    let n = points.len();
    if n < 3 {
        return None;
    }
    let mut order: Vec<usize> = (0..n).collect();
    if area(points) < 0.0 {
        order.reverse();
    }
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = n.saturating_mul(n);
    while order.len() > 3 {
        if guard == 0 {
            return None;
        }
        guard -= 1;
        let m = order.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (order[(i + m - 1) % m], order[i], order[(i + 1) % m]);
            convex(points[a], points[b], points[c])
                && !order.iter().any(|&o| {
                    o != a && o != b && o != c && inside(points[o], points[a], points[b], points[c])
                })
        })?;
        let (a, b, c) = (order[(ear + m - 1) % m], order[ear], order[(ear + 1) % m]);
        out.push([a, b, c]);
        order.remove(ear);
    }
    out.push([order[0], order[1], order[2]]);
    Some(out)
}

fn area(p: &[[f64; 2]]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

fn side(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn convex(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    side(a, b, c) > 1e-12
}

fn inside(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    side(a, b, p) >= -1e-12 && side(b, c, p) >= -1e-12 && side(c, a, p) >= -1e-12
}
