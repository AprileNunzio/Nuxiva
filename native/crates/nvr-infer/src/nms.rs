use crate::detection::Detection;

fn area(d: &Detection) -> u64 {
    u64::from(d.w).saturating_mul(u64::from(d.h))
}

fn intersection(a: &Detection, b: &Detection) -> u64 {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = a.x.saturating_add(a.w).min(b.x.saturating_add(b.w));
    let bottom = a.y.saturating_add(a.h).min(b.y.saturating_add(b.h));
    u64::from(right.saturating_sub(left)).saturating_mul(u64::from(bottom.saturating_sub(top)))
}

fn iou_permille(a: &Detection, b: &Detection) -> u64 {
    let inter = intersection(a, b);
    let union = area(a).saturating_add(area(b)).saturating_sub(inter);
    inter.saturating_mul(1000).checked_div(union).unwrap_or(0)
}

#[must_use]
pub fn suppress(mut items: Vec<Detection>, iou_limit_permille: u64) -> Vec<Detection> {
    items.sort_by(|a, b| {
        b.score_permille
            .cmp(&a.score_permille)
            .then_with(|| a.class.cmp(&b.class))
    });
    let mut kept: Vec<Detection> = Vec::new();
    for item in items {
        let clash = kept
            .iter()
            .any(|k| k.class == item.class && iou_permille(k, &item) > iou_limit_permille);
        if !clash {
            kept.push(item);
        }
    }
    kept
}
