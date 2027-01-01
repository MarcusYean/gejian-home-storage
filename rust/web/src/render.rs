//! 所有界面片段都由 Rust 生成 HTML / SVG 字符串，再一次性写入对应容器。
use crate::geom;
use crate::model::*;
use crate::state::{State, ViewMode, RATIO};
use std::fmt::Write as _;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 数字：最多保留 1 位小数
pub fn n(v: f64) -> String {
    let mut s = format!("{:.1}", v);
    if s.ends_with(".0") {
        s.truncate(s.len() - 2);
    }
    s
}

fn clip(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() > max {
        let k = max.saturating_sub(1).max(1);
        let mut out: String = chars[..k.min(chars.len())].iter().collect();
        out.push('…');
        out
    } else {
        s.to_string()
    }
}

pub struct Pal {
    pub canvas: &'static str,
    pub dot: &'static str,
    pub out_fill: &'static str,
    pub out_line: &'static str,
    pub zone: &'static str,
    pub zone_alt: &'static str,
    pub zone_line: &'static str,
    pub ink: &'static str,
    pub muted: &'static str,
    pub faint: &'static str,
    pub accent: &'static str,
    pub accent_ink: &'static str,
    pub accent_soft: &'static str,
    pub track: &'static str,
    pub placeholder: &'static str,
    pub warn: &'static str,
    pub warn_soft: &'static str,
}

pub fn pal(dark: bool) -> &'static Pal {
    if dark {
        &Pal {
            canvas: "#171c24", dot: "#2b3543", out_fill: "#1d242e", out_line: "#445263", zone: "#1f2630", zone_alt: "#232c38",
            zone_line: "#3d4959", ink: "#e9eef6", muted: "#a8b4c5", faint: "#8d9aad", accent: "#94a6d8", accent_ink: "#c3d0f2",
            accent_soft: "#28334c", track: "#2b3543", placeholder: "#445263", warn: "#e89084", warn_soft: "#3a2426",
        }
    } else {
        &Pal {
            canvas: "#f8fafc", dot: "#d7dfe9", out_fill: "#ffffff", out_line: "#b8c5d7", zone: "#ffffff", zone_alt: "#f2f5fa",
            zone_line: "#c9d3e2", ink: "#1c2431", muted: "#4f5c6e", faint: "#66738a", accent: "#5a6aa6", accent_ink: "#46568d",
            accent_soft: "#e9edf8", track: "#e6ebf3", placeholder: "#dbe3ee", warn: "#b4544a", warn_soft: "#fbedeb",
        }
    }
}

pub fn icon(name: &str, size: u32) -> String {
    let p = match name {
        "sun" => r#"<circle cx="10" cy="10" r="3.5"/><path d="M10 2v2M10 16v2M2 10h2M16 10h2M4.4 4.4l1.4 1.4M14.2 14.2l1.4 1.4M15.6 4.4l-1.4 1.4M5.8 14.2l-1.4 1.4"/>"#,
        "moon" => r#"<path d="M16.4 12.7A7 7 0 0 1 7.3 3.6a7 7 0 1 0 9.1 9.1Z"/>"#,
        "undo" => r#"<path d="M7.5 6 3.5 10l4 4"/><path d="M3.5 10h9a4 4 0 0 1 0 8h-2"/>"#,
        "redo" => r#"<path d="M12.5 6 16.5 10l-4 4"/><path d="M16.5 10h-9a4 4 0 0 0 0 8h2"/>"#,
        "grid" => r#"<rect x="3" y="3" width="14" height="14" rx="2"/><path d="M3 8.7h14M3 14h14M8.7 3v14"/>"#,
        "download" => r#"<path d="M10 3v9m0 0 3.4-3.4M10 12 6.6 8.6"/><path d="M3.5 14v3h13v-3"/>"#,
        "plus" => r#"<path d="M10 4v12M4 10h12"/>"#,
        "minus" => r#"<path d="M4 10h12"/>"#,
        "eye" => r#"<path d="M2.5 10s2.7-4.6 7.5-4.6 7.5 4.6 7.5 4.6-2.7 4.6-7.5 4.6-7.5-4.6-7.5-4.6Z"/><circle cx="10" cy="10" r="1.8"/>"#,
        "eyeOff" => r#"<path d="M4 4l12 12"/><path d="M7.6 6.1A8.7 8.7 0 0 1 10 5.4c4.8 0 7.5 4.6 7.5 4.6a13 13 0 0 1-2.3 2.7M5.5 7.3A13 13 0 0 0 2.5 10s2.7 4.6 7.5 4.6a8 8 0 0 0 2.6-.4"/>"#,
        "lock" => r#"<rect x="4.5" y="9" width="11" height="8" rx="2"/><path d="M7 9V6.6a3 3 0 0 1 6 0V9"/>"#,
        "unlock" => r#"<rect x="4.5" y="9" width="11" height="8" rx="2"/><path d="M7 9V6.6a3 3 0 0 1 5.8-1"/>"#,
        "cursor" => r#"<path d="M4.5 3.2 10.2 17l1.8-5 5-1.8L4.5 3.2Z"/>"#,
        "rect" => r#"<rect x="3" y="4.5" width="14" height="11" rx="2"/>"#,
        "poly" => r#"<path d="M4 6 10 3l6 3 1 8-6 3-7-3V6Z"/><circle cx="4" cy="6" r="1" fill="currentColor" stroke="none"/><circle cx="16" cy="6" r="1" fill="currentColor" stroke="none"/>"#,
        "hcut" => r#"<rect x="3" y="4.5" width="14" height="11" rx="2"/><path d="M3 10h14" stroke-dasharray="2.5 2"/>"#,
        "vcut" => r#"<rect x="3" y="4.5" width="14" height="11" rx="2"/><path d="M10 4.5v11" stroke-dasharray="2.5 2"/>"#,
        "line" => r#"<path d="M2.5 14c2.5-7 4.5 1.5 7-5s4.5 4.5 8-2.5"/>"#,
        "note" => r#"<path d="M4 3.5h12v9.5l-3.5 3.5H4v-13Z"/><path d="M12.5 16.5v-3.5H16"/>"#,
        "magnet" => r#"<path d="M5 4v6a5 5 0 0 0 10 0V4h-3v6a2 2 0 0 1-4 0V4H5Z"/><path d="M5 7h3M12 7h3"/>"#,
        "gridOn" => r#"<path d="M3 7.5h14M3 12.5h14M7.5 3v14M12.5 3v14"/>"#,
        "zoomIn" => r#"<circle cx="8.8" cy="8.8" r="5.5"/><path d="m13 13 4 4M8.8 6.4v4.8M6.4 8.8h4.8"/>"#,
        "zoomOut" => r#"<circle cx="8.8" cy="8.8" r="5.5"/><path d="m13 13 4 4M6.4 8.8h4.8"/>"#,
        "fit" => r#"<path d="M4 7.5V4h3.5M16 7.5V4h-3.5M4 12.5V16h3.5M16 12.5V16h-3.5"/>"#,
        "panel" => r#"<rect x="2.5" y="3.5" width="15" height="13" rx="2"/><path d="M12.5 3.5v13"/>"#,
        "x" => r#"<path d="M5 5l10 10M15 5 5 15"/>"#,
        "more" => r#"<circle cx="4.5" cy="10" r="1.2" fill="currentColor" stroke="none"/><circle cx="10" cy="10" r="1.2" fill="currentColor" stroke="none"/><circle cx="15.5" cy="10" r="1.2" fill="currentColor" stroke="none"/>"#,
        "hand" => r#"<path d="M6.8 11.5V5.6a1.3 1.3 0 0 1 2.6 0v4.7m0-.6V4.9a1.3 1.3 0 0 1 2.6 0v5.2m0-.6V6.2a1.3 1.3 0 0 1 2.6 0v5m0-2.1a1.3 1.3 0 0 1 2.6 0v3.6c0 3-2 5.1-4.9 5.1h-1.5c-1.8 0-2.8-.9-3.8-2.4l-2-3a1.3 1.3 0 0 1 2-1.6l1.8 2"/>"#,
        "box" => r#"<path d="M3 6.5 10 3l7 3.5v7L10 17l-7-3.5v-7Z"/><path d="M3 6.5 10 10l7-3.5M10 10v7"/>"#,
        "layers" => r#"<path d="M10 2.8 2.5 7 10 11.2 17.5 7 10 2.8Z"/><path d="M2.5 11 10 15.2 17.5 11M2.5 14.2 10 18.4l7.5-4.2"/>"#,
        "canvas" => r#"<rect x="2.5" y="3.5" width="15" height="13" rx="2"/><path d="M7 3.5v13M12 3.5v13M2.5 8.5h15M2.5 12.5h15"/>"#,
        "tag" => r#"<path d="M3 10 10 3h7v7l-7 7-7-7Z"/><circle cx="13.5" cy="6.5" r="1.1"/>"#,
        "edit" => r#"<path d="M13.3 3.7a1.6 1.6 0 0 1 2.3 2.3L6.4 15.2l-3 .7.7-3 9.2-9.2Z"/>"#,
        "trash" => r#"<path d="M4 6h12M8 6V4h4v2M6 6l1 11h6l1-11"/>"#,
        "arrow" => r#"<path d="M4 10h11m-4-4 4 4-4 4"/>"#,
        "check" => r#"<path d="M4 10.5 8 14l8-9"/>"#,
        "chev" => r#"<path d="m5.5 8 4.5 4 4.5-4"/>"#,
        "grip" => r#"<circle cx="7" cy="6" r=".9" fill="currentColor" stroke="none"/><circle cx="13" cy="6" r=".9" fill="currentColor" stroke="none"/><circle cx="7" cy="10" r=".9" fill="currentColor" stroke="none"/><circle cx="13" cy="10" r=".9" fill="currentColor" stroke="none"/><circle cx="7" cy="14" r=".9" fill="currentColor" stroke="none"/><circle cx="13" cy="14" r=".9" fill="currentColor" stroke="none"/>"#,
        "image" => r#"<rect x="2.5" y="4" width="15" height="12" rx="2"/><circle cx="7" cy="8" r="1.3"/><path d="m3.5 14 4.5-4 3 2.5 3-3 3 3"/>"#,
        "braces" => r#"<path d="M7 3.5c-2 0-2 2-2 3.2 0 1.5-1.5 2-2.5 2.3 1 .3 2.5 1 2.5 2.5 0 1.2 0 3.2 2 3.2M13 3.5c2 0 2 2 2 3.2 0 1.5 1.5 2 2.5 2.3-1 .3-2.5 1-2.5 2.5 0 1.2 0 3.2-2 3.2"/>"#,
        _ => "",
    };
    format!(r#"<svg width="{s}" height="{s}" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{p}</svg>"#, s = size, p = p)
}

fn txt(x: f64, y: f64, s: &str, size: f64, fill: &str, weight: u32, anchor: &str) -> String {
    format!(
        r#"<text x="{x}" y="{y}" font-size="{size}" fill="{fill}" font-weight="{w}" text-anchor="{a}" font-family="Inter,'PingFang SC','Microsoft YaHei',sans-serif" class="svg-text">{t}</text>"#,
        x = n(x), y = n(y), size = n(size), fill = fill, w = weight, a = anchor, t = esc(s)
    )
}

/// 形状的几何属性（不含标签名）
fn sa(sh: &Shape) -> String {
    match sh {
        Shape::Rect { x, y, w, h } => format!(r#"x="{}" y="{}" width="{}" height="{}""#, n(*x), n(*y), n(*w), n(*h)),
        Shape::Poly { pts } => {
            let p: Vec<String> = pts.iter().map(|q| format!("{},{}", n(q.0), n(q.1))).collect();
            format!(r#"points="{}""#, p.join(" "))
        }
    }
}

fn shape_el(sh: &Shape, attrs: &str) -> String {
    match sh {
        Shape::Rect { .. } => format!(r#"<rect {} {}/>"#, sa(sh), attrs),
        Shape::Poly { .. } => format!(r#"<polygon {} {}/>"#, sa(sh), attrs),
    }
}

pub fn photo_url(it: &Item) -> String {
    format!("/api/items/{}/photo?v={}", it.id, it.photo_v)
}

pub fn photo_thumb(it: &Item, size: u32) -> String {
    if it.photo {
        format!(r#"<img class="ph" style="width:{s}px;height:{s}px;border-radius:{r}px" src="{u}" alt="">"#, s = size, r = (size / 4).max(2), u = photo_url(it))
    } else {
        icon("box", ((size as f64) * 0.62) as u32)
    }
}

fn container(o: &Shape, c: &Pal, label: &str, dim: String) -> String {
    let b = o.bbox();
    format!(
        r#"{sh}{l}{d}"#,
        sh = shape_el(o, &format!(r#"fill="{}" stroke="{}" stroke-width="2" rx="16""#, c.out_fill, c.out_line)),
        l = txt(b.x + 2.0, b.y - 18.0, label, 12.5, c.faint, 500, "start"),
        d = txt(b.x + b.w, b.y + b.h + 26.0, &format!("约 {}", dim), 12.0, c.faint, 400, "end")
    )
}

fn dim_of(b: R) -> String {
    format!("{} m × {} m", n(b.w * 0.5 / 100.0), n(b.h * 0.5 / 100.0))
}

pub fn notes_svg(notes: &[Note], c: &Pal) -> String {
    let mut h = String::new();
    for nt in notes {
        let w = ((nt.text.chars().count() as f64) * 12.0 + 24.0).max(74.0);
        let _ = write!(
            h,
            r#"<g data-layer="notes"><circle cx="{x}" cy="{y}" r="4.5" fill="{a}"/><line x1="{x}" y1="{y1}" x2="{x}" y2="{y2}" stroke="{a}" stroke-width="1" opacity=".6"/><rect x="{rx}" y="{ry}" width="{w}" height="26" rx="7" fill="{s}"/>{t}</g>"#,
            x = n(nt.x), y = n(nt.y), y1 = n(nt.y + 5.0), y2 = n(nt.y + 15.0), rx = n(nt.x - 8.0), ry = n(nt.y + 15.0),
            w = n(w), a = c.accent, s = c.accent_soft, t = txt(nt.x + 2.0, nt.y + 33.0, &clip(&nt.text, 18), 12.0, c.accent_ink, 500, "start")
        );
    }
    h
}

/* ------------------------------------------------------------ 画布：房间概览 */
pub fn scene_room(s: &State) -> String {
    let c = pal(s.dark);
    let room = match s.room() {
        Some(r) => r,
        None => return String::new(),
    };
    let mut h = String::new();
    if s.layer("outline").visible {
        let b = room.outline.bbox();
        let _ = write!(h, r#"<g data-layer="outline">{}</g>"#, container(&room.outline, c, &format!("{} · 房间轮廓", room.name), dim_of(b)));
    }
    if s.layer("dividers").visible {
        for ln in &room.lines {
            let _ = write!(h, r#"<polyline points="{p}" fill="none" stroke="{a}" stroke-width="2.2" stroke-linecap="round" opacity=".62"/>"#, p = polyline(&ln.pts), a = c.accent);
        }
    }
    for (i, a) in room.areas.iter().enumerate() {
        let r = a.room_shape.bbox();
        let active = a.id == s.active_area;
        let stroke = if s.layer("dividers").visible { c.zone_line } else { "none" };
        let p = (r.w * 0.06).clamp(10.0, 17.0);
        let fill = if i % 2 == 0 { c.zone } else { c.zone_alt };
        let mut g = String::new();
        let _ = write!(
            g,
            r#"<g class="zone{sel}" data-area="{id}">{h}{sh}{name}"#,
            sel = if active { " selected" } else { "" },
            id = a.id,
            h = shape_el(&a.room_shape, &format!(r#"class="zone-halo" stroke="{}" stroke-width="11" opacity="0" rx="14""#, c.accent)),
            sh = shape_el(&a.room_shape, &format!(r#"class="zone-shape" fill="{}" stroke="{}" stroke-width="1.4" rx="10""#, fill, stroke)),
            name = txt(r.x + p, r.y + 28.0, &clip(&a.name, (((r.w - p * 2.0) / 15.0).floor() as usize).max(4)), 15.0, c.ink, 600, "start")
        );
        if r.h > 110.0 {
            let _ = write!(g, "{}", txt(r.x + p, r.y + 48.0, area_kind(&a.kind), 11.5, c.faint, 400, "start"));
        }
        if s.layer("items").visible {
            let used = s.area_item_count(&a.id) as f64;
            let cap: f64 = a.zones.iter().map(|z| z.cap as f64).sum();
            if r.h > 150.0 {
                let _ = write!(g, "{}{}", txt(r.x + p, r.y + r.h / 2.0 + 2.0, &format!("{} 个收纳格", a.zones.len()), 13.0, c.muted, 500, "start"), txt(r.x + p, r.y + r.h / 2.0 + 24.0, &format!("已放 {} / {} 件", used as usize, cap as usize), 12.0, c.faint, 400, "start"));
            }
            let bw = (r.w - p * 2.0).max(30.0);
            let _ = write!(g, r#"<rect x="{x}" y="{y}" width="{w}" height="5" rx="2.5" fill="{t}"/>"#, x = n(r.x + p), y = n(r.y + r.h - 20.0), w = n(bw), t = c.track);
            if cap > 0.0 {
                let _ = write!(g, r#"<rect x="{x}" y="{y}" width="{w}" height="5" rx="2.5" fill="{a}"/>"#, x = n(r.x + p), y = n(r.y + r.h - 20.0), w = n((bw * (used / cap).clamp(0.0, 1.0)).max(3.0)), a = c.accent);
            }
        }
        if r.w > 170.0 && r.h > 150.0 {
            let _ = write!(g, "{}", txt(r.x + r.w - p, r.y + 28.0, "进入切分 →", 11.5, c.accent_ink, 600, "end"));
        }
        let _ = write!(h, "{}</g>", g);
    }
    if s.layer("notes").visible {
        h.push_str(&notes_svg(&room.notes, c));
    }
    h
}

fn polyline(pts: &[Pt]) -> String {
    pts.iter().map(|q| format!("{},{}", n(q.0), n(q.1))).collect::<Vec<_>>().join(" ")
}

/* ------------------------------------------------------------ 画布：区域内部 */
pub fn scene_area(s: &State) -> String {
    let c = pal(s.dark);
    let a = match s.area() {
        Some(a) => a,
        None => return String::new(),
    };
    let mut h = String::new();
    if s.layer("outline").visible {
        let _ = write!(h, r#"<g data-layer="outline">{}</g>"#, container(&a.outline, c, &format!("{} · 区域轮廓", a.name), dim_of(a.outline.bbox())));
    }
    if s.layer("dividers").visible {
        for ln in &a.lines {
            let _ = write!(h, r#"<polyline points="{p}" fill="none" stroke="{a}" stroke-width="2.2" stroke-linecap="round" opacity=".62"/>"#, p = polyline(&ln.pts), a = c.accent);
        }
    }
    for (i, z) in a.zones.iter().enumerate() {
        let r = z.shape.bbox();
        let its = s.doc.items_in(&z.id);
        let count = its.len();
        let stroke = if s.layer("dividers").visible { c.zone_line } else { "none" };
        let p = if r.w < 170.0 { 12.0 } else { 17.0 };
        let compact = r.w < 170.0 || r.h < 105.0;
        let fill = if i % 2 == 0 { c.zone } else { c.zone_alt };
        let max_chars = (((r.w - p * 2.0 - if count > 0 { 48.0 } else { 0.0 }) / 15.0).floor() as usize).max(4);
        let mut g = format!(
            r#"<g class="zone{sel}" data-zone="{id}">{h}{sh}{name}"#,
            sel = if s.selected_zone.as_deref() == Some(z.id.as_str()) { " selected" } else { "" },
            id = z.id,
            h = shape_el(&z.shape, &format!(r#"class="zone-halo" stroke="{}" stroke-width="11" opacity="0" rx="14""#, c.accent)),
            sh = shape_el(&z.shape, &format!(r#"class="zone-shape" fill="{}" stroke="{}" stroke-width="1.4" rx="10""#, fill, stroke)),
            name = txt(r.x + p, r.y + 27.0, &clip(&z.name, max_chars), if compact { 13.5 } else { 15.0 }, c.ink, 600, "start")
        );
        if !compact {
            let _ = write!(g, "{}", txt(r.x + p, r.y + 47.0, cell_type(&z.kind), 11.5, c.faint, 400, "start"));
        }
        if s.layer("items").visible {
            if count > 0 && !compact {
                let rows = 3usize.min(count).max(0);
                let rows = (rows as f64).min(((r.h - 112.0) / 21.0).floor().max(0.0)) as usize;
                for k in 0..rows {
                    let it = its[k];
                    if it.photo {
                        let _ = write!(g, r#"<image href="{u}" x="{x}" y="{y}" width="15" height="15" preserveAspectRatio="xMidYMid slice" class="svg-text"/>"#, u = photo_url(it), x = n(r.x + p - 1.0), y = n(r.y + 62.0 + k as f64 * 21.0));
                    } else {
                        let _ = write!(g, r#"<circle cx="{x}" cy="{y}" r="2.6" fill="{a}" opacity=".65"/>"#, x = n(r.x + p + 3.0), y = n(r.y + 68.0 + k as f64 * 21.0), a = c.accent);
                    }
                    let _ = write!(g, "{}", txt(r.x + p + 19.0, r.y + 72.0 + k as f64 * 21.0, &clip(&it.name, (((r.w - p * 2.0 - 20.0) / 12.5).floor() as usize)), 12.5, c.muted, 400, "start"));
                }
                if count > rows {
                    let _ = write!(g, "{}", txt(r.x + p + 19.0, r.y + 72.0 + rows as f64 * 21.0, &format!("还有 {} 件…", count - rows), 11.5, c.faint, 400, "start"));
                }
            }
            if count > 0 && r.w >= 170.0 {
                let _ = write!(g, r#"<rect x="{x}" y="{y}" width="44" height="21" rx="10" fill="{f}"/>"#, x = n(r.x + r.w - p - 44.0), y = n(r.y + 13.0), f = c.accent_soft);
                let _ = write!(g, "{}", txt(r.x + r.w - p - 22.0, r.y + 28.0, &format!("{} 件", count), 11.5, c.accent_ink, 600, "middle"));
            }
            if count == 0 {
                let bw = (r.w - p * 2.0).min(132.0);
                let bh = 34.0;
                let by = r.y + r.h / 2.0 - bh / 2.0 + if compact { 10.0 } else { 6.0 };
                if r.h > 96.0 && r.w > 118.0 && !compact {
                    let _ = write!(g, r#"<rect x="{x}" y="{y}" width="{w}" height="34" rx="8" fill="none" stroke="{ph}" stroke-width="1.2" stroke-dasharray="4 4"/>"#, x = n(r.x + (r.w - bw) / 2.0), y = n(by), w = n(bw), ph = c.placeholder);
                    let _ = write!(g, "{}", txt(r.x + r.w / 2.0, by + 22.0, "拖入物品", 12.0, c.faint, 400, "middle"));
                } else if r.h > 70.0 {
                    let _ = write!(g, "{}", txt(r.x + r.w / 2.0, r.y + r.h / 2.0 + 4.0, "拖入物品", 12.0, c.faint, 400, "middle"));
                }
            }
            if r.h >= 118.0 {
                let ratio = if z.cap > 0 { (count as f64 / z.cap as f64).clamp(0.0, 1.0) } else { 0.0 };
                let bw = (r.w - p * 2.0).max(30.0);
                let _ = write!(g, "{}", txt(r.x + p, r.y + r.h - 30.0, &format!("容量 {} / {}", count, z.cap), 11.5, c.muted, 400, "start"));
                let _ = write!(g, r#"<rect x="{x}" y="{y}" width="{w}" height="5" rx="2.5" fill="{t}"/>"#, x = n(r.x + p), y = n(r.y + r.h - 18.0), w = n(bw), t = c.track);
                if ratio > 0.0 {
                    let _ = write!(g, r#"<rect x="{x}" y="{y}" width="{w}" height="5" rx="2.5" fill="{a}"/>"#, x = n(r.x + p), y = n(r.y + r.h - 18.0), w = n((bw * ratio).max(3.0)), a = c.accent);
                }
            }
        }
        if s.selected_zone.as_deref() == Some(z.id.as_str()) && !z.shape.is_poly() && !s.layer("dividers").locked {
            let dim = txt(r.x + r.w - p - 2.0, r.y + r.h - 27.0, &format!("{} × {} cm", n(r.w * 0.5), n(r.h * 0.5)), 11.0, c.accent_ink, 500, "end");
            let _ = write!(g, r#"<!--SEL-->{dim}<rect x="{x}" y="{y}" width="15" height="15" rx="4" fill="{a}" stroke="{o}" stroke-width="2" class="rh" data-handle="resize"/><!--/SEL-->"#, x = n(r.x + r.w - 17.0), y = n(r.y + r.h - 17.0), a = c.accent, o = c.out_fill);
        }
        let _ = write!(h, "{}</g>", g);
    }
    if s.layer("notes").visible {
        h.push_str(&notes_svg(&a.notes, c));
    }
    h
}

pub fn scene(s: &State) -> String {
    match s.view_mode {
        ViewMode::Room => scene_room(s),
        ViewMode::Area => scene_area(s),
    }
}

/// 去掉选中态的手柄与尺寸标签后的画布，用于导出
pub fn scene_for_export(s: &State) -> String {
    let mut out = scene(s);
    while let Some(a) = out.find("<!--SEL-->") {
        let end = out[a..].find("<!--/SEL-->").map(|k| a + k + "<!--/SEL-->".len()).unwrap_or(out.len());
        out.replace_range(a..end, "");
    }
    out
}

/* ------------------------------------------------------------ 工具栏 */
pub struct Tool {
    pub id: &'static str,
    pub label: &'static str,
    pub ico: &'static str,
    pub hint: &'static str,
    pub room_hint: &'static str,
    pub toggle: bool,
}

pub const TOOLS: &[Tool] = &[
    Tool { id: "select", label: "选择", ico: "cursor", hint: "点击收纳格选中，拖拽移动；空白处拖动平移画布", room_hint: "点击区域轮廓进入其内部，空白处拖动平移", toggle: false },
    Tool { id: "rect", label: "矩形", ico: "rect", hint: "在当前区域边界内拖出任意大小的收纳格；压到已有格子时会直接把它切开", room_hint: "在房间内拖出新的区域边界（第二级）", toggle: false },
    Tool { id: "poly", label: "异形绘制", ico: "poly", hint: "依次点击顶点，双击 / 回车 / 点「完成异形」闭合收纳格", room_hint: "逐点绘制异形区域轮廓，双击 / 回车闭合", toggle: false },
    Tool { id: "hcut", label: "横切", ico: "hcut", hint: "点击矩形收纳格，在点击高度一分为二", room_hint: "切分作用于第三级收纳格，请先进入区域", toggle: false },
    Tool { id: "vcut", label: "竖切", ico: "vcut", hint: "点击矩形收纳格，在点击位置一分为二", room_hint: "切分作用于第三级收纳格，请先进入区域", toggle: false },
    Tool { id: "line", label: "自由画线", ico: "line", hint: "按住拖动，在当前区域内绘制自由隔板线", room_hint: "按住拖动，在房间平面内绘制自由线", toggle: false },
    Tool { id: "note", label: "标注", ico: "note", hint: "点击当前区域任意位置添加文字标注", room_hint: "点击房间平面任意位置添加文字标注", toggle: false },
    Tool { id: "snap", label: "吸附", ico: "magnet", hint: "", room_hint: "", toggle: true },
    Tool { id: "grid", label: "网格", ico: "gridOn", hint: "", room_hint: "", toggle: true },
];

pub fn tool_of(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

pub fn toolbar(s: &State) -> String {
    let mut h = String::new();
    for (i, t) in TOOLS.iter().enumerate() {
        if i == 7 {
            h.push_str(r#"<div class="tool-sep"></div>"#);
        }
        let on = if t.toggle { (t.id == "snap" && s.snap) || (t.id == "grid" && s.grid) } else { s.tool == t.id };
        let cls = match (on, t.toggle) {
            (true, true) => "tool toggle-on",
            (true, false) => "tool active",
            _ => "tool",
        };
        let extra = if t.toggle { format!("<span style=\"font-size:10.5px;opacity:.7\">{}</span>", if on { "开" } else { "关" }) } else { String::new() };
        let _ = write!(h, r#"<button class="{cls}" data-tool="{id}" aria-pressed="{on}">{i}<span>{l}</span>{e}</button>"#, cls = cls, id = t.id, on = on, i = icon(t.ico, 17), l = t.label, e = extra);
    }
    h
}

/* ------------------------------------------------------------ 空间树与图层 */
/// 批量模式下行的前缀勾选框；普通模式下的「⋯」更多按钮
fn row_prefix(s: &State, kind: &str, id: &str) -> String {
    if s.batch {
        let on = s.batch_sel.iter().any(|(a, b)| a == kind && b == id);
        format!(
            r#"<span class="tree-check{on}" data-act="batch" data-kind="{k}" data-id="{id}" role="button" aria-label="选择">{c}</span>"#,
            on = if on { " on" } else { "" }, k = kind, id = id,
            c = if on { icon("check", 13) } else { String::new() }
        )
    } else {
        String::new()
    }
}
fn row_suffix(s: &State, kind: &str, id: &str) -> String {
    if s.batch {
        String::new()
    } else {
        format!(
            r#"<span class="tree-more" data-act="row-menu" data-kind="{k}" data-id="{id}" role="button" title="重命名 / 删除" aria-label="更多操作">{m}</span>"#,
            k = kind, id = id, m = icon("more", 15)
        )
    }
}
fn name_part(s: &State, kind: &str, id: &str, name: &str) -> String {
    if matches!(&s.rename, Some((a, b)) if a == kind && b == id) {
        format!(
            r#"<input class="tree-rename" data-rename="{k}:{id}" value="{v}" maxlength="20" aria-label="重命名">"#,
            k = kind, id = id, v = esc(name)
        )
    } else {
        format!(r#"<span class="tree-name">{}</span>"#, esc(name))
    }
}

pub fn tree(s: &State) -> String {
    if s.doc.rooms.is_empty() {
        return format!(
            r#"<div class="tree-empty"><div class="tree-empty-ico">{i}</div><div class="tree-empty-t">还没有房间</div><div class="tree-empty-s">点下方「新建房间」开始规划<br>或在上方用「批量管理」整理层级</div></div>"#,
            i = icon("layers", 26)
        );
    }
    let b = s.batch;
    let picked = |k: &str, id: &str| b && s.batch_sel.iter().any(|(a, c)| a == k && c == id);
    let mut h = String::new();
    for room in &s.doc.rooms {
        h.push_str(r#"<div class="tree-group">"#);
        let open = b || s.expanded_rooms.get(&room.id).copied().unwrap_or(false);
        let active = !b && room.id == s.active_space;
        let rid = room.id.as_str();
        let _ = write!(
            h,
            r#"<div class="tree-row{a}{p}" data-room="{rid}" role="button" tabindex="0">{ck}<span class="tree-ico">{i}</span>{nm}<span class="tree-badge num">{n} 区</span>{c}{m}</div>"#,
            a = if active { " active" } else { "" }, p = if picked("room", rid) { " picked" } else { "" }, rid = rid,
            ck = row_prefix(s, "room", rid), i = icon("layers", 16), nm = name_part(s, "room", rid, &room.name),
            n = room.areas.len(),
            c = if b { String::new() } else { format!(r#"<span class="tree-caret{cc}" data-caret="room:{rid}">{ch}</span>"#, cc = if open { "" } else { " closed" }, ch = icon("chev", 14), rid = rid) },
            m = row_suffix(s, "room", rid)
        );
        if open {
            for a in &room.areas {
                let a_open = b || s.expanded_areas.get(&a.id).copied().unwrap_or(false);
                let a_active = !b && active && a.id == s.active_area && s.view_mode == ViewMode::Area;
                let aid = a.id.as_str();
                let _ = write!(
                    h,
                    r#"<div class="tree-row lvl2{a}{p}" data-area="{aid}" data-room="{rid}" role="button" tabindex="0">{ck}<span class="tree-ico">{i}</span>{nm}<span class="tree-badge num">{n} 格</span>{c}{m}</div>"#,
                    a = if a_active { " active" } else { "" }, p = if picked("area", aid) { " picked" } else { "" }, aid = aid, rid = rid,
                    ck = row_prefix(s, "area", aid), i = icon("rect", 15), nm = name_part(s, "area", aid, &a.name),
                    n = a.zones.len(),
                    c = if b { String::new() } else { format!(r#"<span class="tree-caret{cc}" data-caret="area:{aid}">{ch}</span>"#, cc = if a_open { "" } else { " closed" }, ch = icon("chev", 14), aid = aid) },
                    m = row_suffix(s, "area", aid)
                );
                if a_open {
                    for z in &a.zones {
                        let z_active = !b && a_active && s.selected_zone.as_deref() == Some(z.id.as_str());
                        let zid = z.id.as_str();
                        let _ = write!(
                            h,
                            r#"<div class="tree-row lvl3{a}{p}" data-zone="{zid}" data-area="{aid}" data-room="{rid}" role="button" tabindex="0">{ck}<span class="tree-dot"></span>{nm}<span class="tree-badge num">{n} 件</span>{m}</div>"#,
                            a = if z_active { " active" } else { "" }, p = if picked("zone", zid) { " picked" } else { "" }, zid = zid, aid = aid, rid = rid,
                            ck = row_prefix(s, "zone", zid), nm = name_part(s, "zone", zid, &z.name),
                            n = s.doc.items_in(&z.id).len(),
                            m = row_suffix(s, "zone", zid)
                        );
                    }
                }
            }
        }
        h.push_str("</div>");
    }
    h
}

pub fn tree_count(s: &State) -> String {
    let total: usize = s.doc.rooms.iter().map(|r| r.areas.len()).sum();
    format!("{} 房间 · {} 区域", s.doc.rooms.len(), total)
}

pub fn layers(s: &State) -> String {
    let mut h = String::new();
    for l in &s.layers {
        let _ = write!(
            h,
            r#"<div class="layer-row{h}"><span class="layer-dot"></span><span class="layer-name">{n}</span><button class="layer-btn{off}" data-layer="{k}" data-act="visible" title="显示/隐藏" aria-label="显示或隐藏{n}">{eye}</button><button class="layer-btn{lk}" data-layer="{k}" data-act="lock" title="锁定/解锁" aria-label="锁定或解锁{n}">{lock}</button></div>"#,
            h = if l.visible { "" } else { " is-hidden" }, n = l.name, k = l.key,
            off = if l.visible { "" } else { " is-off" }, eye = icon(if l.visible { "eye" } else { "eyeOff" }, 16),
            lk = if l.locked { " is-locked" } else { "" }, lock = icon(if l.locked { "lock" } else { "unlock" }, 16)
        );
    }
    h
}

/* ------------------------------------------------------------ 属性面板 */
fn cap_bar(n: usize, cap: u32) -> String {
    format!(r#"<div class="cap-track"><div class="cap-fill" style="width:{p}%"></div></div>"#, p = pct_of(n, cap))
}

fn pct_of(n: usize, cap: u32) -> u32 {
    if cap == 0 { 0 } else { (((n as f64 / cap as f64) * 100.0).round() as u32).min(100) }
}

pub fn item_row(it: &Item, extra: &str) -> String {
    let lead = if it.photo { format!(r#"<img class="ph ph-24" src="{u}" alt="">"#, u = photo_url(it)) } else { r#"<span class="item-dot"></span>"#.to_string() };
    format!(
        r#"<div class="item-row">{lead}<button class="item-name item-open" data-item-open="{id}" title="查看物品 / 上传照片">{n}{ph}</button><span class="item-cat">{c}</span>{extra}</div>"#,
        lead = lead, id = it.id, n = esc(&it.name), ph = if it.photo { " · 有照片" } else { "" }, c = esc(&it.cat), extra = extra
    )
}

pub fn props_area(s: &State) -> Option<String> {
    let z = s.sel()?;
    let a = s.area()?;
    let room = s.room()?;
    let its = s.doc.items_in(&z.id);
    let r = z.shape.bbox();
    let tags = if z.tags.is_empty() { r#"<span style="font-size:12px;color:var(--faint)">暂无标签</span>"#.to_string() } else { z.tags.iter().map(|t| format!(r#"<span class="chip">{}</span>"#, esc(t))).collect() };
    let mut rows = String::new();
    for it in &its {
        rows.push_str(&item_row(it, &format!(r#"<button class="item-remove" data-remove="{}" title="移回待收纳托盘" aria-label="移回托盘">{}</button>"#, it.id, icon("arrow", 15))));
    }
    let list = if its.is_empty() { r#"<div style="font-size:12.5px;color:var(--faint);padding:10px 0">空格子 · 从下方托盘拖入物品</div>"#.to_string() } else { rows };
    Some(format!(
        r##"<div class="crumb" style="margin:0 16px 2px"><span>{room}</span><span>›</span><span class="cur">{area}</span><span>›</span><span>收纳格</span></div>
<div class="prop-hero"><div class="prop-hero-ico">{gi}</div><div style="flex:1"><div style="font-size:14px;font-weight:620">收纳格属性</div><div style="font-size:12px;color:var(--faint);margin-top:2px">{shape} · {w} × {hh} cm</div></div><span class="chip accent">{kind}</span></div>
<div class="prop">
  <div class="field"><div class="field-label"><span>名称</span><span>可直接编辑</span></div><input class="field-input" data-field="name" value="{name}" maxlength="20"></div>
  <div class="field"><div class="field-label"><span>容量</span><span class="num">{pct}%</span></div>{bar}
    <div class="cap-meta"><span class="num">已放 {cnt} 件 / 可放 {cap} 件</span><span class="stepper"><button data-act="cap-" aria-label="减少容量">{mi}</button><button data-act="cap+" aria-label="增加容量">{pl}</button></span></div></div>
  <div class="field"><div class="field-label"><span>标签</span><span>{tn} 个</span></div><div class="tag-row">{tags}</div>
    <div class="tag-add"><input data-field="tag" placeholder="输入后回车添加" maxlength="10"><button data-act="tag-add">添加</button></div></div>
  <div class="field"><div class="field-label"><span>备注</span><span>可直接编辑</span></div><textarea class="field-input" data-field="note" placeholder="记录用途、取用频次或注意事项…">{note}</textarea></div>
  <div class="field" style="margin-bottom:8px"><div class="field-label"><span>格内物品</span><span class="num">{cnt} 件</span></div>{list}</div>
  <button class="ghost-btn" data-act="clear-zone" style="color:var(--muted);margin-top:2px">{ar2}全部移回托盘</button>
  <button class="ghost-btn" data-act="delete-zone" style="color:var(--muted);margin-top:6px">{tr}删除该收纳格</button>
</div>"##,
        room = esc(&room.name), area = esc(&a.name), gi = icon("grid", 19),
        shape = if z.shape.is_poly() { "异形格" } else { "矩形格" }, w = n(r.w * 0.5), hh = n(r.h * 0.5), kind = cell_type(&z.kind),
        name = esc(&z.name), pct = pct_of(its.len(), z.cap), bar = cap_bar(its.len(), z.cap), cnt = its.len(), cap = z.cap,
        mi = icon("minus", 14), pl = icon("plus", 14), tn = z.tags.len(), tags = tags, note = esc(&z.note), list = list, tr = icon("trash", 15), ar2 = icon("arrow", 15)
    ))
}

pub fn props_room(s: &State) -> String {
    let room = match s.room() {
        Some(r) => r,
        None => return String::new(),
    };
    let cells: usize = room.areas.iter().map(|a| a.zones.len()).sum();
    let cap: u32 = room.areas.iter().map(|a| a.zones.iter().map(|z| z.cap).sum::<u32>()).sum();
    let used = s.doc.items.iter().filter(|i| i.space.as_deref() == Some(room.id.as_str())).count();
    let mut rows = String::new();
    for a in &room.areas {
        let _ = write!(
            rows,
            r#"<div class="item-row"><span class="item-dot"></span><span class="item-name">{n}</span><span class="item-cat">{c} 格</span><button class="item-remove" data-enter="{id}" title="进入该区域" aria-label="进入{n}">{ar}</button></div>"#,
            n = esc(&a.name), c = a.zones.len(), id = a.id, ar = icon("arrow", 15)
        );
    }
    let pct = pct_of(used, cap);
    format!(
        r##"<div class="crumb" style="margin:0 16px 2px"><span>房间</span><span>›</span><span class="cur">{rn}</span><span>›</span><span>区域</span></div>
<div class="prop-hero"><div class="prop-hero-ico">{li}</div><div style="flex:1"><div style="font-size:14px;font-weight:620">房间属性</div><div style="font-size:12px;color:var(--faint);margin-top:2px">第一级 · {ol}</div></div><span class="chip accent">{na} 个区域</span></div>
<div class="prop">
  <div class="field"><div class="field-label"><span>名称</span><span>可直接编辑</span></div><input class="field-input" data-field="room-name" value="{rn}" maxlength="20"></div>
  <div class="field"><div class="field-label"><span>收纳概览</span><span class="num">{pct}%</span></div><div class="cap-track"><div class="cap-fill" style="width:{pct}%"></div></div>
    <div class="cap-meta"><span class="num">{na} 区域 · {cells} 收纳格 · 已放 {used} / {cap} 件</span></div></div>
  <div class="field" style="margin-bottom:8px"><div class="field-label"><span>房间内区域</span><span>点击进入切分</span></div>{rows}</div>
  <div style="font-size:12.5px;color:var(--faint);line-height:1.7;padding:2px 0 8px">点击画布中的区域轮廓，或在此进入区域，即可在其边界内自由切分任意数量的收纳格。</div>
  <button class="ghost-btn" data-act="redraw-room" style="color:var(--muted)">{re}重绘房间轮廓（矩形 / 异形）</button>
</div>"##,
        rn = esc(&room.name), li = icon("layers", 19),
        ol = if room.outline.is_poly() { "异形房间轮廓" } else { "矩形房间轮廓" }, na = room.areas.len(), re = icon("rect", 15),
        pct = pct, cells = cells, used = used, cap = cap, rows = rows
    )
}

/* ------------------------------------------------------------ 托盘 */
pub fn tray(s: &State) -> String {
    let list = s.tray();
    if list.is_empty() {
        return r#"<div class="tray-empty">托盘暂无物品 · 点右上角「新建」添加，或从收纳格移回</div>"#.to_string();
    }
    let b = s.item_batch;
    let mut h = String::new();
    for it in list {
        if b {
            let on = s.item_sel.iter().any(|x| x == &it.id);
            let _ = write!(
                h,
                r#"<button class="tray-card{p}" data-item="{id}"><span class="tree-check{on}" data-tray-check="{id}" aria-label="选择">{c}</span><span class="tray-ico">{th}</span><span style="min-width:0;flex:1"><span class="tray-name" style="display:block">{n}</span><span class="tray-cat" style="display:block">{cat} · 待收纳</span></span></button>"#,
                p = if on { " picked" } else { "" }, id = it.id, on = if on { " on" } else { "" }, c = if on { icon("check", 13) } else { String::new() },
                th = photo_thumb(it, 26), n = esc(&it.name), cat = esc(&it.cat)
            );
        } else {
            let _ = write!(
                h,
                r#"<button class="tray-card{a}" data-item="{id}"><span class="tray-ico">{th}</span><span style="min-width:0;flex:1"><span class="tray-name" style="display:block">{n}</span><span class="tray-cat" style="display:block">{c} · 待收纳{ph}</span></span><span class="tray-info" data-item-info="{id}" title="查看物品 / 上传照片">{im}</span></button>"#,
                a = if s.armed.as_deref() == Some(it.id.as_str()) { " armed" } else { "" }, id = it.id, th = photo_thumb(it, 26), n = esc(&it.name), c = esc(&it.cat),
                ph = if it.photo { " · 有照片" } else { "" }, im = icon("image", 15)
            );
        }
    }
    h
}

/* ------------------------------------------------------------ 头部 */
pub fn crumb(s: &State) -> String {
    let room = match s.room() {
        Some(r) => r,
        None => return String::new(),
    };
    if s.view_mode == ViewMode::Room {
        format!(r#"<span>全部房间</span><span>›</span><span class="cur">{}</span><span>›</span><span>区域</span>"#, esc(&room.name))
    } else {
        format!(
            r#"<button data-crumb-room="{}">{}</button><span>›</span><button class="cur" data-crumb-area="{}">{} ▾</button><span>›</span><span>收纳格</span>"#,
            room.id, esc(&room.name), s.active_area, esc(&s.area().map(|a| a.name.as_str()).unwrap_or(""))
        )
    }
}

pub fn title(s: &State) -> String {
    if s.doc.rooms.is_empty() {
        return "尚无房间 · 从左侧新建".into();
    }
    let room = s.room().map(|r| r.name.clone()).unwrap_or_default();
    match s.view_mode {
        ViewMode::Room => format!("{} · 房间概览", room),
        ViewMode::Area => format!("{} · 收纳平面", s.area().map(|a| a.name.clone()).unwrap_or_default()),
    }
}

pub fn meta(s: &State, narrow: bool) -> String {
    let room = match s.room() {
        Some(r) => r,
        None => return String::new(),
    };
    let cells: usize = room.areas.iter().map(|a| a.zones.len()).sum();
    if s.view_mode == ViewMode::Room {
        let used = s.doc.items.iter().filter(|i| i.space.as_deref() == Some(room.id.as_str())).count();
        if narrow {
            format!("{} 个区域 · {} 个收纳格", room.areas.len(), cells)
        } else {
            format!("{} 个区域 · {} 个收纳格 · {} 件已收纳 · 点击区域进入切分", room.areas.len(), cells, used)
        }
    } else if let Some(a) = s.area() {
        let cap: u32 = a.zones.iter().map(|z| z.cap).sum();
        let used = s.area_item_count(&a.id);
        let empty = a.zones.iter().filter(|z| s.doc.items_in(&z.id).is_empty()).count();
        if narrow {
            format!("{} 个收纳格 · 已放 {} / {} 件 · {} 空格", a.zones.len(), used, cap, empty)
        } else {
            format!("{} 个区域 · {} 个收纳格 · 本区域已放 {} 件 / 总容量 {} 件 · {} 空格 · {}", room.areas.len(), a.zones.len(), used, cap, empty, if a.outline.is_poly() { "异形轮廓" } else { "矩形轮廓" })
        }
    } else {
        String::new()
    }
}

pub fn mobile_sel(s: &State) -> (String, String) {
    match s.sel() {
        None => ("未选择收纳格".into(), "点击画布中的格子查看".into()),
        Some(z) => {
            let cnt = s.doc.items_in(&z.id).len();
            let r = z.shape.bbox();
            (z.name.clone(), format!("{} 件 · 容量 {}/{} · {}×{} cm", cnt, cnt, z.cap, n(r.w * 0.5), n(r.h * 0.5)))
        }
    }
}

/// 画布左下角状态条：(数量, 工具名, 提示)
pub fn corner(s: &State) -> (String, String, String) {
    let count = match s.view_mode {
        ViewMode::Room => format!("{} 个区域", s.room().map(|r| r.areas.len()).unwrap_or(0)),
        ViewMode::Area => format!("{} 个收纳格", s.area().map(|a| a.zones.len()).unwrap_or(0)),
    };
    let tool = tool_of(&s.tool).map(|t| t.label).unwrap_or("选择");
    let mut hint = match s.view_mode {
        ViewMode::Room => "点击区域进入切分 · 拖动空白处平移".to_string(),
        ViewMode::Area => {
            if s.tool == "select" { "拖拽移动 / 右下角拖动缩放 · 方向键微调".to_string() } else { "滚轮缩放 · 可随时切回选择".to_string() }
        }
    };
    if let Some(z) = s.sel() {
        let r = z.shape.bbox();
        let _ = write!(hint, " · 选中 {}×{} cm", n(r.w * 0.5), n(r.h * 0.5));
    }
    (count, tool.to_string(), hint)
}

/* ------------------------------------------------------------ 模板库 */
pub struct Tpl {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
}

pub const TPL: &[Tpl] = &[
    Tpl { id: "tatami", name: "榻榻米房", desc: "大地台 + 周边开放格" },
    Tpl { id: "shelf", name: "置物架", desc: "五列等宽，可再横切层板" },
    Tpl { id: "rack", name: "货架", desc: "五层横向层板" },
    Tpl { id: "drawer", name: "抽屉柜", desc: "三列四行小抽屉阵列" },
    Tpl { id: "open", name: "开放格墙", desc: "四列三行通用格子" },
    Tpl { id: "entry", name: "玄关组合", desc: "挂衣 + 鞋柜 + 底部抽屉" },
];

fn tz(id: &str, name: &str, kind: &str, x: f64, y: f64, w: f64, h: f64, cap: u32) -> Zone {
    Zone { id: id.into(), name: name.into(), kind: kind.into(), cap, tags: vec![], note: String::new(), shape: Shape::rect(x, y, w, h) }
}

/// 模板格子（id 使用模板前缀，插入时只替换当前区域的全部格子，因此不会与现有 id 冲突）
pub fn tpl_zones(tpl: &str) -> Vec<Zone> {
    let mut v = Vec::new();
    let mut i = 0;
    let mut push = |v: &mut Vec<Zone>, name: String, kind: &str, x: f64, y: f64, w: f64, h: f64, cap: u32| {
        i += 1;
        v.push(tz(&format!("tpl_{}_{}", tpl, i), &name, kind, x, y, w, h, cap));
    };
    match tpl {
        "tatami" => {
            push(&mut v, "榻榻米地台".into(), "tatami", 80.0, 80.0, 520.0, 320.0, 18);
            push(&mut v, "置物格".into(), "shelf", 616.0, 80.0, 344.0, 150.0, 14);
            push(&mut v, "抽屉格".into(), "drawer", 616.0, 246.0, 344.0, 154.0, 10);
            push(&mut v, "开放格 1".into(), "open", 80.0, 416.0, 280.0, 184.0, 10);
            push(&mut v, "开放格 2".into(), "open", 376.0, 416.0, 280.0, 184.0, 10);
            push(&mut v, "开放格 3".into(), "open", 672.0, 416.0, 288.0, 184.0, 10);
        }
        "shelf" => {
            for k in 0..5 {
                push(&mut v, format!("置物格 {}", k + 1), "shelf", 80.0 + k as f64 * 178.0, 80.0, 166.0, 520.0, 16);
            }
        }
        "rack" => {
            for k in 0..5 {
                push(&mut v, format!("层板格 {}", k + 1), "rack", 80.0, 80.0 + k as f64 * 106.0, 880.0, 96.0, 12);
            }
        }
        "drawer" => {
            for r in 0..4 {
                for c in 0..3 {
                    push(&mut v, format!("抽屉格 {}", r * 3 + c + 1), "drawer", 80.0 + c as f64 * 297.0, 80.0 + r as f64 * 132.0, 285.0, 122.0, 6);
                }
            }
        }
        "open" => {
            for r in 0..3 {
                for c in 0..4 {
                    push(&mut v, format!("开放格 {}", r * 4 + c + 1), "open", 80.0 + c as f64 * 223.0, 80.0 + r as f64 * 177.0, 211.0, 165.0, 9);
                }
            }
        }
        "entry" => {
            push(&mut v, "挂衣格".into(), "closet", 80.0, 80.0, 300.0, 300.0, 10);
            push(&mut v, "鞋柜上层".into(), "rack", 396.0, 80.0, 272.0, 145.0, 8);
            push(&mut v, "鞋柜下层".into(), "rack", 396.0, 241.0, 272.0, 139.0, 8);
            push(&mut v, "换鞋凳格".into(), "box", 684.0, 80.0, 276.0, 300.0, 8);
            push(&mut v, "底部抽屉".into(), "drawer", 80.0, 396.0, 440.0, 204.0, 12);
            push(&mut v, "雨具格".into(), "open", 536.0, 396.0, 424.0, 204.0, 10);
        }
        _ => {}
    }
    v
}

pub fn thumb(zs: &[Zone], dark: bool) -> String {
    let c = pal(dark);
    let mut cells = String::new();
    for (i, z) in zs.iter().enumerate() {
        let r = z.shape.bbox();
        let _ = write!(
            cells,
            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="9" fill="{f}" stroke="{s}" stroke-width="3"/>"#,
            x = n(r.x), y = n(r.y), w = n(r.w), h = n(r.h), f = if i % 3 == 0 { c.accent_soft } else { c.zone_alt }, s = c.zone_line
        );
    }
    format!(
        r#"<svg viewBox="60 60 920 540" preserveAspectRatio="xMidYMid meet"><rect x="60" y="60" width="920" height="540" rx="16" fill="{o}" stroke="{l}" stroke-width="3"/>{cells}</svg>"#,
        o = c.out_fill, l = c.out_line, cells = cells
    )
}

pub fn templates(s: &State) -> String {
    let mut h = String::new();
    for t in TPL {
        let zs = tpl_zones(t.id);
        let _ = write!(
            h,
            r#"<button class="tpl-card" data-tpl="{id}"><div class="tpl-thumb">{th}</div><div class="tpl-name">{n}</div><div class="tpl-desc">{d} · {c} 个收纳格</div><div class="tpl-use">{i}插入到当前区域</div></button>"#,
            id = t.id, th = thumb(&zs, s.dark), n = t.name, d = t.desc, c = zs.len(), i = icon("plus", 14)
        );
    }
    h
}

/* ------------------------------------------------------------ 搜索 */
#[derive(Clone)]
pub struct Hit {
    pub kind: &'static str,
    pub label: String,
    pub sub: String,
    pub room: String,
    pub area: Option<String>,
    pub zone: Option<String>,
    pub item: Option<String>,
}

pub fn search(s: &State, q: &str) -> Vec<Hit> {
    let q = q.trim().to_lowercase();
    let mut out = Vec::new();
    if q.is_empty() {
        return out;
    }
    for room in &s.doc.rooms {
        if room.name.to_lowercase().contains(&q) {
            out.push(Hit { kind: "room", label: room.name.clone(), sub: format!("房间 · {} 个区域", room.areas.len()), room: room.id.clone(), area: None, zone: None, item: None });
        }
        for a in &room.areas {
            if a.name.to_lowercase().contains(&q) {
                out.push(Hit { kind: "area", label: a.name.clone(), sub: format!("{} · {} · {} 格", room.name, area_kind(&a.kind), a.zones.len()), room: room.id.clone(), area: Some(a.id.clone()), zone: None, item: None });
            }
            for z in &a.zones {
                if z.name.to_lowercase().contains(&q) {
                    out.push(Hit { kind: "zone", label: z.name.clone(), sub: format!("{} / {} · {} 件", room.name, a.name, s.doc.items_in(&z.id).len()), room: room.id.clone(), area: Some(a.id.clone()), zone: Some(z.id.clone()), item: None });
                }
            }
        }
    }
    for it in &s.doc.items {
        if it.name.to_lowercase().contains(&q) || it.cat.to_lowercase().contains(&q) {
            let sub = match it.zone.as_deref().and_then(|zid| s.doc.locate(zid)) {
                Some((r, a, z)) => format!("{} / {} / {}", r.name, a.name, z.name),
                None => "待收纳 · 底部托盘".to_string(),
            };
            out.push(Hit { kind: "item", label: it.name.clone(), sub, room: it.space.clone().unwrap_or_default(), area: it.area.clone(), zone: it.zone.clone(), item: Some(it.id.clone()) });
        }
    }
    out.truncate(10);
    out
}

pub fn search_html(s: &State, hits: &[Hit], q: &str) -> String {
    if hits.is_empty() {
        return format!(r#"<div class="sr-empty">没有找到「{}」相关的房间、区域、收纳格或物品</div>"#, esc(q));
    }
    let mut h = String::new();
    for (i, r) in hits.iter().enumerate() {
        let ico = match r.kind {
            "item" => match r.item.as_deref().and_then(|id| s.doc.item(id)) {
                Some(it) => photo_thumb(it, 24),
                None => icon("box", 16),
            },
            "room" => icon("layers", 16),
            "area" => icon("rect", 16),
            _ => icon("grid", 16),
        };
        let _ = write!(
            h,
            r#"<button class="sr-item" data-result="{i}">{ico}<span style="flex:1;min-width:0"><span style="display:block;font-size:13px">{l}</span><span style="display:block;font-size:12px;color:var(--faint)">{sub}</span></span>{ar}</button>"#,
            i = i, ico = ico, l = esc(&r.label), sub = esc(&r.sub), ar = icon("arrow", 14)
        );
    }
    h
}

pub fn item_location(s: &State, it: &Item) -> String {
    match it.zone.as_deref().and_then(|zid| s.doc.locate(zid)) {
        Some((r, a, z)) => format!("{} / {} / {}", r.name, a.name, z.name),
        None => "待收纳托盘 · 尚未放入收纳格".to_string(),
    }
}

/* ------------------------------------------------------------ 物品详情弹窗 */
pub fn item_modal(s: &State, id: &str) -> Option<(String, String, String)> {
    let it = s.doc.item(id)?;
    let loc = item_location(s, it);
    let mates: Vec<&Item> = match it.zone.as_deref() {
        Some(zid) => s.doc.items_in(zid),
        None => vec![],
    };
    let switcher = if mates.len() > 1 {
        let mut sw = String::new();
        for m in &mates {
            let _ = write!(sw, r#"<button class="ph-sw{a}" data-item-switch="{id}" title="{t}">{th}</button>"#, a = if m.id == it.id { " active" } else { "" }, id = m.id, t = esc(&m.name), th = photo_thumb(m, 34));
        }
        format!(r#"<div class="ph-switch">{}</div>"#, sw)
    } else {
        String::new()
    };
    let photo = if it.photo {
        format!(r#"<img src="{}" alt="{}">"#, photo_url(it), esc(&it.name))
    } else {
        format!(r#"<div class="ph-empty">{}<br>暂无照片<br>支持 JPG / PNG / HEIC<br>照片保存在 NAS 数据目录，所有设备可见</div>"#, icon("image", 26))
    };
    let remove = if it.photo { format!(r#"<button class="ph-btn" data-photo="remove">{}移除</button>"#, icon("trash", 15)) } else { String::new() };
    let body = format!(
        r##"<div><div class="item-photo">{photo}</div><div class="ph-actions"><button class="ph-btn primary" data-photo="upload">{ii}{up}</button>{rm}</div>{sw}</div>
<div><div class="item-loc">{li}<span>{loc}</span></div>
  <div class="field"><div class="field-label"><span>物品名称</span><span>可直接编辑</span></div><input class="field-input" data-item-field="name" value="{name}" maxlength="20"></div>
  <div class="field"><div class="field-label"><span>类别</span><span>可直接编辑</span></div><input class="field-input" data-item-field="cat" value="{cat}" maxlength="10"></div>
  <div class="field"><div class="field-label"><span>物品备注</span><span>可直接编辑</span></div><textarea class="field-input" data-item-field="note" placeholder="例如：保修卡、购买日期、取用频次…">{note}</textarea></div>
  <button class="ghost-btn" data-item-act="back">{ar}{back}</button>
  <button class="ghost-btn" data-item-act="delete" style="color:#b05747;margin-top:8px">{tr}删除该物品（不可撤销）</button>
  <div class="item-note">所有修改会自动保存到 NAS；同格物品可在左侧缩略图间切换。</div>
</div>"##,
        photo = photo, ii = icon("image", 15), up = if it.photo { "更换照片" } else { "上传照片" }, rm = remove, sw = switcher,
        li = icon("layers", 15), loc = esc(&loc), name = esc(&it.name), cat = esc(&it.cat), note = esc(&it.note), ar = icon("arrow", 15), tr = icon("trash", 15),
        back = if it.zone.is_some() { "移回待收纳托盘" } else { "放入收纳格（先选中物品）" }
    );
    Some((it.name.clone(), loc, body))
}

/* ------------------------------------------------------------ 区域快速切换菜单 */
pub fn area_menu(s: &State) -> String {
    let mut h = String::new();
    if let Some(room) = s.room() {
        for a in &room.areas {
            let _ = write!(
                h,
                r#"<button class="dd-item" data-goto-area="{}">{}<span>{}</span>{}</button>"#,
                a.id, icon("rect", 15), esc(&a.name),
                if a.id == s.active_area { format!(r#"<span class="dd-check">{}</span>"#, icon("check", 14)) } else { String::new() }
            );
        }
    }
    h
}

/// 导出的 SVG：补上背景与点阵，剔除选中态元素
pub fn export_svg(s: &State, scene_html: &str) -> String {
    let c = pal(s.dark);
    let name = match s.view_mode {
        ViewMode::Room => s.room().map(|r| r.name.clone()).unwrap_or_default(),
        ViewMode::Area => format!("{}-{}", s.room().map(|r| r.name.clone()).unwrap_or_default(), s.area().map(|a| a.name.clone()).unwrap_or_default()),
    };
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="2080" height="{h}" viewBox="0 0 1040 660">
<style>.zone-halo{{opacity:0}}.svg-text{{user-select:none}}</style>
<rect x="-4000" y="-4000" width="9000" height="9000" fill="{cv}"/>
<rect x="-4000" y="-4000" width="9000" height="9000" fill="url(#dots)"/>
<defs><pattern id="dots" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="2" cy="2" r="1.35" fill="{dot}"/></pattern></defs>
<g id="scene">{scene}</g>
<text x="16" y="28" font-size="14" fill="{ink}" font-family="Inter,'PingFang SC','Microsoft YaHei',sans-serif">{name}</text>
</svg>"##,
        h = (2080.0 * RATIO).round() as u32, cv = c.canvas, dot = c.dot, scene = scene_html, ink = c.ink, name = esc(&name)
    )
}

/* ==================================================================== v2 统一属性检查器 */
fn cm(v: f64) -> String {
    format!("{}", (v * 0.5).round() as i64)
}
fn dim_fields(prefix: &str, r: R) -> String {
    format!(
        r##"<div class="field"><div class="field-label"><span>尺寸与位置</span><span>cm · 输入即生效</span></div>
<div class="insp-dim">
  <label>宽 (cm)<input class="field-input" data-ifield="{p}-w" type="number" min="20" step="10" value="{w}"></label>
  <label>高 (cm)<input class="field-input" data-ifield="{p}-h" type="number" min="20" step="10" value="{h}"></label>
  <label>起点 X (cm)<input class="field-input" data-ifield="{p}-x" type="number" step="10" value="{x}"></label>
  <label>起点 Y (cm)<input class="field-input" data-ifield="{p}-y" type="number" step="10" value="{y}"></label>
</div></div>"##,
        p = prefix, w = cm(r.w), h = cm(r.h), x = cm(r.x), y = cm(r.y)
    )
}

pub fn tag_picker(selected: &[String], all: &[String], attr: &str) -> String {
    let mut set: std::collections::BTreeSet<String> = all.iter().cloned().collect();
    for t in selected {
        if !t.trim().is_empty() {
            set.insert(t.clone());
        }
    }
    let mut h = String::from(r#"<div class="chip-pick">"#);
    for t in set {
        let on = selected.contains(&t);
        let _ = write!(
            h,
            r#"<button type="button" {a}="{t}" class="{on}">{t}</button>"#,
            a = attr, t = esc(&t), on = if on { "on" } else { "" }
        );
    }
    h.push_str("</div>");
    h
}

/// 统一属性检查器：(面包屑/路径, 主体 HTML)
pub fn inspector(s: &State) -> (String, String) {
    let (kind, id) = match &s.insp {
        Some(v) => v.clone(),
        None => return (String::new(), String::new()),
    };
    match kind.as_str() {
        "room" => {
            let Some(room) = s.doc.room(&id) else { return (String::new(), String::new()) };
            let r = room.outline.bbox();
            let cells: usize = room.areas.iter().map(|a| a.zones.len()).sum();
            let used = s.doc.items.iter().filter(|i| i.space.as_deref() == Some(room.id.as_str())).count();
            let mut rows = String::new();
            for a in &room.areas {
                let _ = write!(rows, r#"<div class="item-row"><span class="item-dot"></span><span class="item-name">{n}</span><span class="item-cat">{c} 格</span><button class="item-remove" data-iact="enter-area" data-id="{id}" title="进入区域">{ar}</button></div>"#,
                    n = esc(&a.name), c = a.zones.len(), id = a.id, ar = icon("arrow", 15));
            }
            let body = format!(
                r##"<div class="insp-head"><div class="insp-ico">{i}</div><div><div class="insp-title">房间属性</div><div class="insp-sub">第一级 · {na} 个区域 · {cells} 格 · {used} 件</div></div></div>
<div class="prop">
  <div class="field"><div class="field-label"><span>名称</span><span>可直接编辑</span></div><input class="field-input" data-ifield="room-name" value="{name}" maxlength="20"></div>
  {dims}
  <div class="insp-tip">房间轮廓决定内部区域的可放置边界；尺寸按 1 cm = 2 画布单位换算。</div>
  <div class="field" style="margin-top:10px"><div class="field-label"><span>房间内区域</span><span>点击进入</span></div>{rows}</div>
  <div class="insp-actions">
    <button class="ghost-btn" data-iact="redraw-room">{re}重绘房间轮廓</button>
    <button class="ghost-btn" data-iact="delete-room" style="color:#b05747">{tr}删除该房间</button>
  </div>
</div>"##,
                i = icon("layers", 19), na = room.areas.len(), cells = cells, used = used,
                name = esc(&room.name), dims = dim_fields("room", r), rows = rows,
                re = icon("rect", 15), tr = icon("trash", 15)
            );
            (format!("房间 › {}", esc(&room.name)), body)
        }
        "area" => {
            let Some((room, area)) = s.doc.rooms.iter().find_map(|r| r.areas.iter().find(|a| a.id == id).map(|a| (r, a))) else {
                return (String::new(), String::new());
            };
            let r = area.room_shape.bbox();
            let items = s.doc.items.iter().filter(|it| it.area.as_deref() == Some(area.id.as_str())).count();
            let kinds = crate::model::AREA_KINDS.iter().map(|(k, n)| format!(r#"<option value="{k}"{sel}>{n}</option>"#, k = k, n = n, sel = if k == &area.kind { " selected" } else { "" })).collect::<String>();
            let body = format!(
                r##"<div class="insp-head"><div class="insp-ico">{i}</div><div><div class="insp-title">区域属性</div><div class="insp-sub">第二级 · {nz} 个收纳格 · {items} 件物品</div></div></div>
<div class="prop">
  <div class="field"><div class="field-label"><span>名称</span><span>可直接编辑</span></div><input class="field-input" data-ifield="area-name" value="{name}" maxlength="20"></div>
  <div class="field"><div class="field-label"><span>区域用途</span><span>仅作标记</span></div><select class="field-input" data-ifield="area-kind">{kinds}</select></div>
  {dims}
  <div class="insp-tip">区域边界位于房间内；进入区域后可自由切分第三级收纳格。</div>
  <div class="insp-actions">
    <button class="ghost-btn" data-iact="enter-area">{ar}进入区域切分</button>
    <button class="ghost-btn" data-iact="redraw-area">{re}重绘区域边界</button>
    <button class="ghost-btn" data-iact="delete-area" style="color:#b05747">{tr}删除该区域</button>
  </div>
</div>"##,
                i = icon("rect", 19), nz = area.zones.len(), items = items,
                name = esc(&area.name), kinds = kinds, dims = dim_fields("area", r),
                ar = icon("arrow", 15), re = icon("rect", 15), tr = icon("trash", 15)
            );
            (format!("{} › {}", esc(&room.name), esc(&area.name)), body)
        }
        "zone" => {
            let Some((room, area, z)) = s.doc.locate(&id) else { return (String::new(), String::new()) };
            let its = s.doc.items_in(&z.id);
            let r = z.shape.bbox();
            let pct = pct_of(its.len(), z.cap);
            let mut rows = String::new();
            for it in &its {
                let _ = write!(rows, r#"<div class="item-row"><span class="item-dot"></span><span class="item-name">{n}</span><span class="item-cat">{c}</span><button class="item-remove" data-iact="open-item" data-id="{id}" title="编辑物品">{ar}</button></div>"#,
                    n = esc(&it.name), c = esc(&it.cat), id = it.id, ar = icon("arrow", 15));
            }
            let list = if its.is_empty() { r#"<div style="font-size:12.5px;color:var(--faint);padding:8px 0">空格子 · 从托盘拖入或批量放入</div>"#.to_string() } else { rows };
            let body = format!(
                r##"<div class="insp-head"><div class="insp-ico">{i}</div><div><div class="insp-title">收纳格属性</div><div class="insp-sub">第三级 · {sz} · 已放 {cnt} / {cap} 件</div></div></div>
<div class="prop">
  <div class="field"><div class="field-label"><span>名称</span><span>可直接编辑</span></div><input class="field-input" data-ifield="name" value="{name}" maxlength="20"></div>
  {dims}
  <div class="field"><div class="field-label"><span>容量</span><span class="num">{pct}%</span></div>{bar}
    <div class="cap-meta"><span class="num">已放 {cnt} 件 / 可放 {cap} 件</span><span class="stepper"><button data-iact="cap-" aria-label="减少容量">{mi}</button><button data-iact="cap+" aria-label="增加容量">{pl}</button></span></div></div>
  <div class="field"><div class="field-label"><span>标签</span><button class="link-btn" data-iact="auto-tag-zone">自动识别</button></div>{tags}
    <div class="tag-add-row"><input data-iact="tag-add-zone" placeholder="新标签，回车添加" maxlength="10"><button data-iact="tag-add-zone-btn">添加</button></div></div>
  <div class="field"><div class="field-label"><span>备注</span><span>可直接编辑</span></div><textarea class="field-input" data-ifield="note" placeholder="记录用途、取用频次…">{note}</textarea></div>
  <div class="field" style="margin-bottom:8px"><div class="field-label"><span>格内物品</span><span class="num">{cnt} 件</span></div>{list}</div>
  <div class="insp-actions">
    <button class="ghost-btn" data-iact="redraw-zone">{re}重绘格子形状</button>
    <button class="ghost-btn" data-iact="clear-zone">{ar}全部移回托盘</button>
    <button class="ghost-btn" data-iact="delete-zone" style="color:#b05747">{tr}删除该收纳格</button>
  </div>
</div>"##,
                i = icon("grid", 19), sz = if z.shape.is_poly() { "异形格" } else { "矩形格" },
                cnt = its.len(), cap = z.cap, name = esc(&z.name), dims = dim_fields("zone", r),
                pct = pct, bar = cap_bar(its.len(), z.cap), mi = icon("minus", 14), pl = icon("plus", 14),
                tags = tag_picker(&z.tags, &s.doc.tags, "data-ztag"), note = esc(&z.note),
                list = list, re = icon("rect", 15), ar = icon("arrow", 15), tr = icon("trash", 15)
            );
            (format!("{} › {} › {}", esc(&room.name), esc(&area.name), esc(&z.name)), body)
        }
        "item" => {
            let Some(it) = s.doc.item(&id) else { return (String::new(), String::new()) };
            let loc = item_location(s, it);
            let photo = if it.photo {
                format!(r#"<div class="item-photo"><img src="{}" alt="{}"></div>"#, photo_url(it), esc(&it.name))
            } else {
                format!(r#"<div class="item-photo ph-empty">{i}<span>暂无照片</span></div>"#, i = icon("image", 24))
            };
            let body = format!(
                r##"<div class="insp-head"><div class="insp-ico">{i}</div><div><div class="insp-title">物品属性</div><div class="insp-sub">{loc}</div></div></div>
<div class="prop">
  {photo}
  <div class="ph-actions" style="margin:8px 0 12px">
    <button class="ph-btn primary" data-iact="photo-upload">{ii}上传照片</button>
    {rm}
  </div>
  <div class="field"><div class="field-label"><span>名称</span><span>可直接编辑</span></div><input class="field-input" data-ifield="item-name" value="{name}" maxlength="20"></div>
  <div class="field"><div class="field-label"><span>类别</span><span>可直接编辑</span></div><input class="field-input" data-ifield="item-cat" value="{cat}" maxlength="10"></div>
  <div class="field"><div class="field-label"><span>标签</span><button class="link-btn" data-iact="auto-tag-item">自动识别</button></div>{tags}
    <div class="tag-add-row"><input data-iact="tag-add-item" placeholder="新标签，回车添加" maxlength="10"><button data-iact="tag-add-item-btn">添加</button></div></div>
  <div class="field"><div class="field-label"><span>备注</span><span>可直接编辑</span></div><textarea class="field-input" data-ifield="item-note" placeholder="颜色、数量、注意事项…">{note}</textarea></div>
  <div class="insp-actions">
    <button class="ghost-btn" data-iact="item-back">{ar}{back}</button>
    <button class="ghost-btn" data-iact="item-delete" style="color:#b05747">{tr}删除该物品</button>
  </div>
</div>"##,
                i = icon("box", 19), loc = esc(&loc), photo = photo,
                ii = icon("image", 15), rm = if it.photo { format!(r#"<button class="ph-btn" data-iact="photo-remove">{t}移除</button>"#, t = icon("trash", 15)) } else { String::new() },
                name = esc(&it.name), cat = esc(&it.cat), tags = tag_picker(&it.tags, &s.doc.tags, "data-itag"),
                note = esc(&it.note), ar = icon("arrow", 15), tr = icon("trash", 15),
                back = if it.zone.is_some() { "移回待收纳托盘" } else { "放入收纳格（先点选物品）" }
            );
            (format!("物品 › {}", esc(&it.name)), body)
        }
        _ => (String::new(), String::new()),
    }
}

/* ==================================================================== v2 物品管理页 */
pub fn items_summary(s: &State) -> String {
    let placed = s.doc.items.iter().filter(|i| i.zone.is_some()).count();
    let total = s.doc.items.len();
    format!("共 {} 件 · 已收纳 {} 件 · 待收纳 {} 件 · {} 个标签", total, placed, total - placed, s.doc.tags.len())
}
pub fn items_cat_options(s: &State) -> String {
    let mut cats: std::collections::BTreeSet<&str> = s.doc.items.iter().map(|i| i.cat.as_str()).collect();
    cats.insert("");
    let mut h = String::from(r#"<option value="">全部类别</option>"#);
    for c in cats {
        if c.is_empty() { continue; }
        let _ = write!(h, r#"<option value="{c}"{sel}>{c}</option>"#, c = esc(c), sel = if s.items_cat == c { " selected" } else { "" });
    }
    h
}
pub fn items_tag_filter(s: &State) -> String {
    let mut h = String::new();
    for t in s.doc.all_tags() {
        let on = s.items_tag.as_deref() == Some(t.as_str());
        let _ = write!(h, r#"<button type="button" data-itag-filter="{t}" class="{on}">{t}</button>"#, t = esc(&t), on = if on { "on" } else { "" });
    }
    h
}
pub fn tag_manager_html(s: &State) -> String {
    let mut h = String::new();
    for t in s.doc.all_tags() {
        let _ = write!(h, r#"<span class="tag-chip-del">{t}<button type="button" data-itag-del="{t}" title="删除标签" aria-label="删除标签 {t}">×</button></span>"#, t = esc(&t));
    }
    h
}
pub fn items_zone_options(s: &State) -> String {
    let mut h = String::from(r#"<option value="">选择目标收纳格…</option>"#);
    for r in &s.doc.rooms {
        for a in &r.areas {
            for z in &a.zones {
                let _ = write!(h, r#"<option value="{zid}">{r} / {a} / {zn}</option>"#, zid = z.id, r = esc(&r.name), a = esc(&a.name), zn = esc(&z.name));
            }
        }
    }
    h
}
pub fn items_rows(s: &State) -> String {
    let q = s.items_q.trim().to_lowercase();
    let mut h = String::new();
    let mut count = 0;
    for it in &s.doc.items {
        if !q.is_empty() {
            let hay = format!("{} {} {}", it.name, it.cat, it.note).to_lowercase();
            let tags = it.tags.join(" ").to_lowercase();
            if !hay.contains(&q) && !tags.contains(&q) { continue; }
        }
        if !s.items_cat.is_empty() && it.cat != s.items_cat { continue; }
        if s.items_loc == "tray" && it.zone.is_some() { continue; }
        if s.items_loc == "placed" && it.zone.is_none() { continue; }
        if let Some(t) = &s.items_tag {
            if !it.tags.contains(t) { continue; }
        }
        count += 1;
        let loc = item_location(s, it);
        let tags = if it.tags.is_empty() { String::new() } else {
            it.tags.iter().map(|t| format!(r#"<span class="chip" style="margin-right:4px">{t}</span>"#, t = esc(t))).collect()
        };
        let thumb = if it.photo {
            format!(r#"<img src="{}" alt="">"#, photo_url(it))
        } else {
            format!(r#"<span class="ph-empty">{i}</span>"#, i = icon("box", 15))
        };
        let picked = s.items_sel.iter().any(|x| x == &it.id);
        let _ = write!(
            h,
            r#"<tr class="{p}" data-irow="{id}">
<td><input type="checkbox" data-icheck="{id}"{ck} aria-label="选择 {n}"></td>
<td>{thumb}</td>
<td><div class="it-name"><button data-iopen="{id}">{n}</button></div></td>
<td><span class="it-cat">{c}</span></td>
<td>{tags}</td>
<td class="it-loc" title="{loc}">{loc}</td>
<td class="it-note" title="{note}">{note}</td>
<td><div class="it-ops"><button data-iopen="{id}">详情</button><button class="danger" data-idel="{id}">删除</button></div></td>
</tr>"#,
            p = if picked { "sel" } else { "" }, id = it.id, ck = if picked { " checked" } else { "" },
            n = esc(&it.name), thumb = thumb, c = esc(&it.cat), tags = tags,
            loc = esc(&loc), note = esc(&it.note)
        );
    }
    if count == 0 {
        h.push_str(r#"<tr><td colspan="8" style="text-align:center;padding:36px;color:var(--faint)">没有符合条件的物品</td></tr>"#);
    }
    h
}
/// 手机端物品卡片：一屏可读多件，名称/位置/标签/操作一目了然
pub fn items_cards(s: &State) -> String {
    let q = s.items_q.trim().to_lowercase();
    let mut h = String::new();
    for it in &s.doc.items {
        if !q.is_empty() {
            let hay = format!("{} {} {}", it.name, it.cat, it.note).to_lowercase();
            let tags = it.tags.join(" ").to_lowercase();
            if !hay.contains(&q) && !tags.contains(&q) { continue; }
        }
        if !s.items_cat.is_empty() && it.cat != s.items_cat { continue; }
        if s.items_loc == "tray" && it.zone.is_some() { continue; }
        if s.items_loc == "placed" && it.zone.is_none() { continue; }
        if let Some(t) = &s.items_tag {
            if !it.tags.contains(t) { continue; }
        }
        let loc = item_location(s, it);
        let picked = s.items_sel.iter().any(|x| x == &it.id);
        let thumb = if it.photo {
            format!(r#"<img src="{}" alt="">"#, photo_url(it))
        } else {
            format!(r#"<span class="ph-empty">{i}</span>"#, i = icon("box", 15))
        };
        let mut chips = String::new();
        for (i, t) in it.tags.iter().enumerate() {
            if i >= 3 { break; }
            let _ = write!(chips, r#"<span class="chip">{t}</span>"#, t = esc(t));
        }
        if it.tags.len() > 3 {
            let _ = write!(chips, r#"<span class="chip more">+{}</span>"#, it.tags.len() - 3);
        }
        let note = if it.note.trim().is_empty() { String::new() } else {
            format!(r#"<div class="icard-note">{n}</div>"#, n = esc(&it.note))
        };
        let _ = write!(
            h,
            r#"<div class="icard{p}" data-irow="{id}">
  <div class="icard-top">
    <input type="checkbox" data-icheck="{id}"{ck} aria-label="选择 {n}">
    <span class="icard-thumb">{thumb}</span>
    <div class="icard-main">
      <button class="icard-name" data-iopen="{id}">{n}</button>
      <div class="icard-sub"><span class="it-cat">{c}</span><span class="icard-dot">·</span><span class="icard-loc">{loc}</span></div>
    </div>
    <div class="icard-ops"><button data-iopen="{id}">详情</button><button class="danger" data-idel="{id}">删除</button></div>
  </div>
  <div class="icard-tags">{chips}</div>{note}
</div>"#,
            p = if picked { " sel" } else { "" }, id = it.id, ck = if picked { " checked" } else { "" },
            n = esc(&it.name), thumb = thumb, c = esc(&it.cat), loc = esc(&loc), chips = chips, note = note
        );
    }
    h
}
pub fn user_menu(auth: Option<&(String, String, bool)>, panel: u8) -> String {
    let name = auth.map(|(_, n, _)| n.as_str()).unwrap_or("");
    match panel {
        1 => format!(
            r#"<div class="um-head">修改密码 · {n}</div>
<div style="padding:8px 10px;display:flex;flex-direction:column;gap:7px">
<input id="pwdOld" class="field-input" type="password" placeholder="原密码" maxlength="128">
<input id="pwdNew" class="field-input" type="password" placeholder="新密码（至少 6 位）" maxlength="128">
<button class="pill-btn primary" data-uact="pwd-save" style="justify-content:center;min-height:36px">保存密码</button>
<button class="dd-item" data-uact="password" style="justify-content:center;font-size:12px">返回</button>
</div>"#,
            n = esc(name)
        ),
        2 => {
            let mut rows = String::new();
            let is_admin = auth.map(|(_, _, a)| *a).unwrap_or(false);
            if is_admin {
                for (uid, uname, admin) in crate::v2::users_list() {
                    let _ = write!(rows, r#"<div style="display:flex;align-items:center;gap:6px;padding:5px 10px;font-size:12.5px"><span style="flex:1">{n}{tag}</span><button data-uact="u-del" data-uid="{id}" class="link-btn" style="color:#b05747">删除</button></div>"#,
                        n = esc(&uname), tag = if admin { " · 管理员" } else { "" }, id = uid);
                }
            }
            format!(
                r#"<div class="um-head" style="font-size:12px">用户管理（数据互相隔离）</div>
<div style="max-height:180px;overflow:auto">{rows}</div>
<div style="padding:8px 10px;display:flex;flex-direction:column;gap:6px">
<input id="uNewName" class="field-input" placeholder="新用户名" maxlength="32">
<input id="uNewPass" class="field-input" type="password" placeholder="密码（至少 6 位）" maxlength="128">
<button class="pill-btn primary" data-uact="u-add" style="justify-content:center;min-height:36px">添加用户</button>
<button class="dd-item" data-uact="users" style="justify-content:center;font-size:12px">返回</button>
</div>"#,
                rows = rows
            )
        }
        _ => format!(
            r#"<div class="um-head">当前账号：{n}</div>
<button class="dd-item" data-uact="settings">{i0}设置中心</button>
<button class="dd-item" data-uact="password">{i}修改密码</button>
<button class="dd-item" data-uact="users">{i2}用户管理</button>
<button class="dd-item danger" data-uact="logout">{i3}退出登录</button>"#,
            n = esc(name), i0 = icon("grid", 16), i = icon("edit", 16), i2 = icon("layers", 16), i3 = icon("arrow", 16)
        ),
    }
}

/* ==================================================================== 设置中心 */
pub fn settings_modal(s: &State) -> String {
    let (uid, name, is_admin) = s.auth.as_ref().cloned().unwrap_or_default();
    let mut tabs = String::new();
    for (i, label) in ["账号安全", "用户管理", "偏好与数据"].iter().enumerate() {
        if i == 1 && !is_admin { continue; }
        let _ = write!(tabs, r#"<button data-sact="tab" data-tab="{i}" class="{on}">{label}</button>"#,
            i = i, on = if s.settings_tab as usize == i { "on" } else { "" });
    }
    let body = match s.settings_tab {
        1 if is_admin => settings_users(s, &uid),
        2 => settings_prefs(s),
        _ => settings_account(&uid, &name, is_admin),
    };
    format!(
        r##"<div class="set-head"><div><h2 id="settingsTitle">设置中心</h2><p>账号安全、用户管理与应用偏好</p></div>
<button class="icon-btn" data-sact="close" aria-label="关闭">{x}</button></div>
<div class="set-tabs">{tabs}</div>
<div class="set-body">{body}</div>
<div class="set-foot"><span>格间 · 数据保存在 NAS 本地</span><button class="pill-btn" data-sact="logout">退出登录</button></div>"##,
        x = icon("x", 18), tabs = tabs, body = body
    )
}
fn settings_account(uid: &str, name: &str, is_admin: bool) -> String {
    format!(
        r##"<div class="set-card"><h3>当前账号</h3><p class="set-sub">所有空间、物品与照片均保存在此账号下，与其他用户完全隔离。</p>
<div class="set-grid">
  <div class="set-kv"><span>用户名</span><b>{name}</b></div>
  <div class="set-kv"><span>角色</span><b>{role}</b></div>
  <div class="set-kv"><span>账号 ID</span><b>{uid}</b></div>
  <div class="set-kv"><span>登录方式</span><b>NAS 本地会话</b></div>
</div></div>
<div class="set-card"><h3>修改密码</h3><p class="set-sub">修改后其他已登录设备需要重新登录。</p>
<div class="set-form">
  <input id="setPwdOld" class="field-input" type="password" placeholder="原密码" maxlength="128" autocomplete="current-password">
  <input id="setPwdNew" class="field-input" type="password" placeholder="新密码（至少 6 位）" maxlength="128" autocomplete="new-password">
  <input id="setPwdNew2" class="field-input" type="password" placeholder="确认新密码" maxlength="128" autocomplete="new-password">
  <div class="set-row"><button class="pill-btn primary" data-sact="pwd-save">保存新密码</button></div>
</div></div>"##,
        name = esc(name), role = if is_admin { "管理员" } else { "普通成员" }, uid = esc(uid)
    )
}
fn settings_users(s: &State, self_uid: &str) -> String {
    let users = crate::v2::users_list();
    let reset_html = if let Some(uid) = &s.settings_sub {
        let uname = users.iter().find(|(i, _, _)| i == uid).map(|(_, n, _)| n.clone()).unwrap_or_default();
        format!(r#"<div class="set-card"><h3>重置「{n}」的密码</h3><p class="set-sub">重置后该用户现有会话会立即失效。</p>
<div class="set-form"><input id="setResetPwd" class="field-input" type="password" placeholder="新密码（至少 6 位）" maxlength="128">
<div class="set-row"><button class="pill-btn primary" data-sact="u-pwd-save" data-uid="{id}">确认重置</button>
<button class="pill-btn" data-sact="u-pwd-cancel">取消</button></div></div></div>"#,
            n = esc(&uname), id = esc(uid))
    } else { String::new() };
    let mut rows = String::new();
    for (id, uname, admin) in &users {
        let _ = write!(rows,
            r#"<tr><td><b>{n}</b>{me}</td><td><span class="set-role {cls}">{role}</span></td><td>
<button class="link-btn" data-sact="u-role" data-uid="{id}" data-admin="{na}">{rt}</button>
<button class="link-btn" data-sact="u-pwd" data-uid="{id}">重置密码</button>
{del}</td></tr>"#,
            n = esc(uname), me = if id == self_uid { "（当前）" } else { "" },
            cls = if *admin { "" } else { "member" }, role = if *admin { "管理员" } else { "成员" },
            id = esc(id), na = if *admin { "false" } else { "true" }, rt = if *admin { "设为成员" } else { "设为管理员" },
            del = if id == self_uid { String::new() } else { format!(r#"<button class="link-btn" data-sact="u-del" data-uid="{id}" style="color:#b05747">删除</button>"#, id = esc(id)) });
    }
    format!(
        r##"{reset}
<div class="set-card"><h3>新增用户</h3><p class="set-sub">每个账号拥有独立的空间结构与物品照片；管理员可管理所有账号，但看不到其他人的数据内容。</p>
<div class="set-form">
  <div class="set-row">
    <input id="setNewUser" class="field-input" style="flex:1;min-width:150px" placeholder="用户名（2–32 位字母/数字/_.-）" maxlength="32">
    <input id="setNewPass" class="field-input" style="flex:1;min-width:150px" type="password" placeholder="初始密码（至少 6 位）" maxlength="128">
    <select id="setNewRole" class="field-input" style="flex:0 0 auto;min-width:110px"><option value="false">普通成员</option><option value="true">管理员</option></select>
  </div>
  <div class="set-row"><button class="pill-btn primary" data-sact="u-add">添加用户</button></div>
</div></div>
<div class="set-card"><h3>用户列表 · {cnt} 个账号</h3><p class="set-sub">删除用户会永久移除其空间、物品与照片；不能删除或修改当前登录账号。</p>
<table class="set-user-table"><thead><tr><th>用户名</th><th>角色</th><th>操作</th></tr></thead><tbody>{rows}</tbody></table></div>"##,
        reset = reset_html, cnt = users.len(), rows = rows
    )
}
fn settings_prefs(s: &State) -> String {
    let dark = s.dark;
    format!(
        r##"<div class="set-card"><h3>外观主题</h3><p class="set-sub">冷白与深色两套主题，切换立即生效并记住选择。</p>
<div class="set-row">
  <button class="pill-btn {l}" data-sact="theme" data-dark="false">浅色 · 冷白</button>
  <button class="pill-btn {d}" data-sact="theme" data-dark="true">深色 · 低饱和</button>
</div></div>
<div class="set-card"><h3>界面布局</h3><p class="set-sub">左右栏宽度和托盘高度可拖动分隔条调整，也可一键恢复默认。</p>
<div class="set-row"><button class="pill-btn" data-sact="reset-layout">恢复默认布局</button></div></div>
<div class="set-card"><h3>数据备份</h3><p class="set-sub">导出 JSON 包含房间、区域、收纳格、物品与标签；导入会覆盖当前账号的空间数据（照片按物品 ID 对应，需在同一 NAS 中使用）。</p>
<div class="set-row">
  <button class="pill-btn primary" data-sact="export-json">{ex}导出 JSON 备份</button>
  <button class="pill-btn" data-sact="import-json">{im}导入 JSON 备份</button>
</div>
<div class="set-grid" style="margin-top:12px">
  <div class="set-kv"><span>房间 / 区域 / 收纳格</span><b>{rc} / {ac} / {zc}</b></div>
  <div class="set-kv"><span>物品 / 标签</span><b>{ic} / {tc}</b></div>
</div></div>"##,
        l = if !dark { "primary" } else { "" }, d = if dark { "primary" } else { "" },
        ex = icon("download", 15), im = icon("fit", 15),
        rc = s.doc.rooms.len(),
        ac = s.doc.rooms.iter().map(|r| r.areas.len()).sum::<usize>(),
        zc = s.doc.rooms.iter().flat_map(|r| r.areas.iter()).map(|a| a.zones.len()).sum::<usize>(),
        ic = s.doc.items.len(), tc = s.doc.tags.len()
    )
}
