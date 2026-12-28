use nuxiva_nvr_infer::Detection;

use crate::classes::map_coco;

pub const STRIDES: [usize; 3] = [8, 16, 32];
pub const COCO_CLASSES: usize = 80;
pub const FIELDS: usize = 5 + COCO_CLASSES;

#[must_use]
pub fn expected_rows(side: usize) -> usize {
    STRIDES
        .iter()
        .map(|s| {
            let n = side.checked_div(*s).unwrap_or(0);
            n.saturating_mul(n)
        })
        .fold(0usize, usize::saturating_add)
}

fn permille(value: f32, side: f32) -> u16 {
    let v = (value / side * 1000.0).clamp(0.0, 1000.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        v as u16
    }
}

#[must_use]
pub fn decode(raw: &[f32], side: usize, min_score: f32) -> Vec<Detection> {
    let mut out = Vec::new();
    if raw.len() != expected_rows(side).saturating_mul(FIELDS) {
        return out;
    }
    let mut rows = raw.chunks_exact(FIELDS);
    let side_f = f32::from(u16::try_from(side).unwrap_or(u16::MAX));
    for stride in STRIDES {
        let cells = side.checked_div(stride).unwrap_or(0);
        let stride_f = f32::from(u16::try_from(stride).unwrap_or(1));
        for gy in 0..cells {
            for gx in 0..cells {
                let Some(row) = rows.next() else {
                    return out;
                };
                let (Some(cx), Some(cy), Some(w), Some(h), Some(obj)) =
                    (row.first(), row.get(1), row.get(2), row.get(3), row.get(4))
                else {
                    continue;
                };
                let best = row
                    .get(5..)
                    .unwrap_or(&[])
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1));
                let Some((class_index, class_score)) = best else {
                    continue;
                };
                let score = obj * class_score;
                let Some(label) = map_coco(class_index) else {
                    continue;
                };
                if score < min_score {
                    continue;
                }
                let gxf = f32::from(u16::try_from(gx).unwrap_or(0));
                let gyf = f32::from(u16::try_from(gy).unwrap_or(0));
                let center_x = (cx + gxf) * stride_f;
                let center_y = (cy + gyf) * stride_f;
                let width = w.exp() * stride_f;
                let height = h.exp() * stride_f;
                let left = (center_x - width / 2.0).max(0.0);
                let top = (center_y - height / 2.0).max(0.0);
                let right = (center_x + width / 2.0).min(side_f);
                let bottom = (center_y + height / 2.0).min(side_f);
                let (x, y) = (permille(left, side_f), permille(top, side_f));
                let rw = permille(right, side_f).saturating_sub(x);
                let rh = permille(bottom, side_f).saturating_sub(y);
                if rw == 0 || rh == 0 {
                    continue;
                }
                out.push(Detection {
                    class: label.to_owned(),
                    score_permille: permille(score, 1.0),
                    x,
                    y,
                    w: rw,
                    h: rh,
                });
            }
        }
    }
    out
}
