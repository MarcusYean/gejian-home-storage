//! 防重叠几何：同一区域内的收纳格（以及房间内的区域轮廓）互不重叠，且不越出所属边界。
//! 绘制、拖动、缩放、异形、模板全部走这一套约束。
use crate::model::{R, Shape, Zone};

pub fn overlaps(a: R, b: R) -> bool {
    let e = 0.6;
    a.x < b.x + b.w - e && a.x + a.w > b.x + e && a.y < b.y + b.h - e && a.y + a.h > b.y + e
}

pub fn outline_box(s: &Shape) -> R {
    let b = s.bbox();
    R::new(b.x + 10.0, b.y + 10.0, b.w - 20.0, b.h - 20.0)
}

pub fn inside_box(r: R, b: R) -> bool {
    r.x >= b.x - 0.6 && r.y >= b.y - 0.6 && r.x + r.w <= b.x + b.w + 0.6 && r.y + r.h <= b.y + b.h + 0.6
}

pub fn clamp_rect(r: R, b: R) -> R {
    let w = r.w.min(b.w);
    let h = r.h.min(b.h);
    R::new(
        r.x.clamp(b.x, b.x + b.w - w),
        r.y.clamp(b.y, b.y + b.h - h),
        w,
        h,
    )
}

fn axis_values(len: f64, step: f64) -> Vec<f64> {
    if len <= 0.0 {
        return vec![0.0];
    }
    let mut v = Vec::new();
    let mut x = 0.0;
    while x < len {
        v.push(x);
        x += step;
    }
    if v.last().map(|l| (*l - len).abs() > 1e-9).unwrap_or(true) {
        v.push(len);
    }
    v
}

/// 在边界内寻找与期望位置最接近、且不与任何已有格子重叠的矩形；放不下时逐级缩小尺寸。
/// 返回 (矩形, 是否被缩小过)
pub fn free_rect(desired: R, obstacles: &[R], b: R, min_side: f64) -> Option<(R, bool)> {
    let min_w = min_side.min(b.w);
    let min_h = min_side.min(b.h);
    let mut w = desired.w.clamp(min_w, b.w);
    let mut h = desired.h.clamp(min_h, b.h);
    let mut sizes = vec![(w, h)];
    let mut guard = 0;
    while (w > min_w || h > min_h) && guard < 24 {
        w = (w - 40.0).max(min_w);
        h = (h - 40.0).max(min_h);
        guard += 1;
        if sizes.last().map(|s| s.0 == w && s.1 == h).unwrap_or(false) {
            break;
        }
        sizes.push((w, h));
    }
    for (i, (sw, sh)) in sizes.iter().enumerate() {
        let base = clamp_rect(R::new(desired.x, desired.y, *sw, *sh), b);
        let xs = axis_values(b.w - sw, 20.0);
        let ys = axis_values(b.h - sh, 20.0);
        let mut best: Option<R> = None;
        let mut bd = f64::INFINITY;
        for y in &ys {
            for x in &xs {
                let c = R::new(b.x + x, b.y + y, *sw, *sh);
                if obstacles.iter().any(|o| overlaps(c, *o)) {
                    continue;
                }
                let d = (c.x - base.x).abs() + (c.y - base.y).abs();
                if d < bd {
                    bd = d;
                    best = Some(c);
                }
            }
        }
        if let Some(r) = best {
            return Some((r, i > 0));
        }
    }
    None
}

/// 拖动时贴着相邻格子停下。返回 (x, y, 是否因无路可走而停在原处)
pub fn slide_move(cur: R, obstacles: &[R], nx: f64, ny: f64, b: R) -> (f64, f64, bool) {
    let mut x = nx.clamp(b.x, b.x + b.w - cur.w);
    let mut y = ny.clamp(b.y, b.y + b.h - cur.h);
    let mut target = R::new(x, y, cur.w, cur.h);
    if !obstacles.iter().any(|o| overlaps(target, *o)) {
        return (x, y, false);
    }
    let dx = x - cur.x;
    let dy = y - cur.y;
    let horizontal = dx.abs() >= dy.abs();
    for o in obstacles {
        if !overlaps(target, *o) {
            continue;
        }
        if horizontal {
            if dx > 0.0 {
                x = x.min(o.x - cur.w - 1.0);
            } else if dx < 0.0 {
                x = x.max(o.x + o.w + 1.0);
            }
        } else if dy > 0.0 {
            y = y.min(o.y - cur.h - 1.0);
        } else if dy < 0.0 {
            y = y.max(o.y + o.h + 1.0);
        }
        target = R::new(x, y, cur.w, cur.h);
    }
    x = x.clamp(b.x, b.x + b.w - cur.w);
    y = y.clamp(b.y, b.y + b.h - cur.h);
    let fin = R::new(x, y, cur.w, cur.h);
    if obstacles.iter().any(|o| overlaps(fin, *o)) {
        return (cur.x, cur.y, true);
    }
    (x, y, false)
}

/// 右下角手柄缩放：既不能越界，也不能压到邻居
pub fn resize_limit(cur: R, obstacles: &[R], w: f64, h: f64, b: R) -> (f64, f64) {
    let mut w = w.round().clamp(60.0, b.x + b.w - cur.x);
    let mut h = h.round().clamp(60.0, b.y + b.h - cur.y);
    for o in obstacles {
        let v_hit = cur.y < o.y + o.h - 1.0 && cur.y + h > o.y + 1.0;
        let h_hit = cur.x < o.x + o.w - 1.0 && cur.x + w > o.x + 1.0;
        if v_hit && o.x >= cur.x + cur.w - 1.0 {
            w = w.min(o.x - cur.x - 2.0);
        }
        if h_hit && o.y >= cur.y + cur.h - 1.0 {
            h = h.min(o.y - cur.y - 2.0);
        }
    }
    (60.0f64.max(w.round()), 60.0f64.max(h.round()))
}

/// 在已有格子上拖出新矩形时，若恰好只压到一个矩形格子，则可以把它沿新矩形边界切开
pub fn can_carve(rect: R, zones: &[Zone]) -> Option<usize> {
    let hits: Vec<usize> = zones
        .iter()
        .enumerate()
        .filter(|(_, z)| !z.shape.is_poly() && overlaps(rect, z.shape.bbox()))
        .map(|(i, _)| i)
        .collect();
    if hits.len() != 1 {
        return None;
    }
    let b = zones[hits[0]].shape.bbox();
    let r = R::new(
        rect.x.max(b.x),
        rect.y.max(b.y),
        (rect.x + rect.w).min(b.x + b.w) - rect.x.max(b.x),
        (rect.y + rect.h).min(b.y + b.h) - rect.y.max(b.y),
    );
    if r.w >= 40.0 && r.h >= 40.0 {
        Some(hits[0])
    } else {
        None
    }
}

/// 把原格子切成至多 4 块并放入新格；保留原 id 的那一块继续承载物品，因此天然零重叠。
pub fn carve_rect(rect: R, zones: &mut Vec<Zone>, fresh_id: String, fresh_name: String, new_ids: impl FnMut() -> String) -> bool {
    let idx = match can_carve(rect, zones) {
        Some(i) => i,
        None => return false,
    };
    let hit = zones.remove(idx);
    let b = hit.shape.bbox();
    let r = R::new(
        rect.x.max(b.x),
        rect.y.max(b.y),
        (rect.x + rect.w).min(b.x + b.w) - rect.x.max(b.x),
        (rect.y + rect.h).min(b.y + b.h) - rect.y.max(b.y),
    );
    let mut pieces: Vec<R> = Vec::new();
    if r.y - b.y > 24.0 {
        pieces.push(R::new(b.x, b.y, b.w, r.y - b.y));
    }
    if b.y + b.h - (r.y + r.h) > 24.0 {
        pieces.push(R::new(b.x, r.y + r.h, b.w, b.y + b.h - r.y - r.h));
    }
    if r.x - b.x > 24.0 {
        pieces.push(R::new(b.x, r.y, r.x - b.x, r.h));
    }
    if b.x + b.w - (r.x + r.w) > 24.0 {
        pieces.push(R::new(r.x + r.w, r.y, b.x + b.w - r.x - r.w, r.h));
    }
    let total = (b.w * b.h).max(1.0);
    let mut gen = new_ids;
    let mut kept: Vec<Zone> = pieces
        .into_iter()
        .enumerate()
        .map(|(i, p)| Zone {
            id: if i == 0 { hit.id.clone() } else { gen() },
            name: if i == 0 { hit.name.clone() } else { format!("{} · 分格 {}", hit.name, i + 1) },
            kind: hit.kind.clone(),
            cap: ((hit.cap as f64) * p.w * p.h / total).round().max(1.0) as u32,
            tags: hit.tags.clone(),
            note: if i == 0 { hit.note.clone() } else { String::new() },
            shape: Shape::rect(p.x, p.y, p.w, p.h),
        })
        .collect();
    let fresh = Zone {
        id: fresh_id,
        name: fresh_name,
        kind: "custom".into(),
        cap: ((hit.cap as f64) * r.w * r.h / total).round().max(1.0) as u32,
        tags: vec!["自定义".into()],
        note: String::new(),
        shape: Shape::rect(r.x, r.y, r.w, r.h),
    };
    zones.extend(kept);
    zones.push(fresh);
    true
}

/// 批量导入格子（模板）时逐个放入最近的空白位置
pub fn normalize_zones(zones: &mut [Zone], outline: &Shape) {
    let b = outline_box(outline);
    let mut placed: Vec<R> = Vec::new();
    for z in zones.iter_mut() {
        let r = z.shape.bbox();
        if z.shape.is_poly() {
            placed.push(r);
            continue;
        }
        if let Some((f, _)) = free_rect(r, &placed, b, 60.0) {
            z.shape = Shape::rect(f.x, f.y, f.w, f.h);
        }
        placed.push(z.shape.bbox());
    }
}
