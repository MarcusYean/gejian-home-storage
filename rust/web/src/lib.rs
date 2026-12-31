//! 格间 GEJIAN · 前端交互（Rust → WebAssembly）。
//! 页面骨架与样式沿用 static/index.html，全部业务逻辑、渲染与手势都在这里实现。
mod geom;
mod model;
mod render;
mod seed;
mod state;
mod v2;

use crate::model::*;
use crate::render::{esc, n, pal};
use crate::state::{AppView, State, ViewMode, BASE_W, RATIO};
use js_sys::{Array, Date, Uint8Array};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::*;

/* ------------------------------------------------------------------ 可变状态 */
#[derive(Clone)]
enum Gesture {
    Move { id: String, start: Pt, orig: (f64, f64), moved: bool, blocked: bool },
    Resize { id: String, start: Pt, orig: (f64, f64), moved: bool },
    Pan { cx: f64, cy: f64, vx: f64, vy: f64 },
    Rect,
    Line { pts: Vec<Pt> },
    DragItem { id: String, x: f64, y: f64, moved: bool, ghost: Option<Element>, hover: Option<Element> },
}

#[derive(Clone)]
enum Draft {
    Rect { r: R, invalid: bool, origin: Pt },
    Poly { pts: Vec<Pt>, cursor: Option<Pt> },
    Line { pts: Vec<Pt> },
    Guide { r: R, dir: char, at: f64 },
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State::new());
    static UID: RefCell<u64> = const { RefCell::new(0) };
    static G: RefCell<Option<Gesture>> = const { RefCell::new(None) };
    static POLY: RefCell<Vec<Pt>> = const { RefCell::new(Vec::new()) };
    static DRAFT: RefCell<Option<Draft>> = const { RefCell::new(None) };
    static PHOTO_TARGET: RefCell<Option<String>> = const { RefCell::new(None) };
    static SAVE_TIMER: RefCell<Option<i32>> = const { RefCell::new(None) };
    static TOAST_TIMER: RefCell<Option<i32>> = const { RefCell::new(None) };
    static ANIM: RefCell<u32> = const { RefCell::new(0) };
    static SEARCH: RefCell<Vec<render::Hit>> = const { RefCell::new(Vec::new()) };
    static INLINE: RefCell<Option<Pt>> = const { RefCell::new(None) };
    static DRAG_LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&State) -> R) -> R {
    S.with(|s| f(&s.borrow()))
}
fn with_m<R>(f: impl FnOnce(&mut State) -> R) -> R {
    S.with(|s| f(&mut s.borrow_mut()))
}
/// 把一次改动记入撤销栈并清空重做栈（在真正修改之前调用）
fn push_history() {
    let snap = with(|s| s.snapshot());
    with_m(|s| {
        s.undo.push(snap);
        if s.undo.len() > 60 {
            s.undo.remove(0);
        }
        s.redo.clear();
    });
}

fn uid(p: &str) -> String {
    let v = UID.with(|u| {
        let mut b = u.borrow_mut();
        *b += 1;
        *b
    });
    format!("{}_{}_{}", p, v, (Date::now() as u64) % 1_000_000)
}

/* ------------------------------------------------------------------ DOM 小工具 */
fn win() -> Window {
    web_sys::window().expect("window")
}
fn doc() -> Document {
    win().document().expect("document")
}
fn q(sel: &str) -> Option<Element> {
    doc().query_selector(sel).ok().flatten()
}
fn el(id: &str) -> Element {
    doc().get_element_by_id(id).unwrap_or_else(|| panic!("#{id}"))
}
fn set_html(id: &str, html: &str) {
    el(id).set_inner_html(html);
}
fn set_text(id: &str, t: &str) {
    el(id).set_text_content(Some(t));
}
fn attr(e: &Element, name: &str) -> Option<String> {
    e.get_attribute(name)
}
fn target(e: &Event) -> Option<Element> {
    e.target().and_then(|t| t.dyn_into::<Element>().ok())
}
fn closest(t: &Option<Element>, sel: &str) -> Option<Element> {
    t.as_ref().and_then(|e| e.closest(sel).ok().flatten())
}
fn estyle(e: &Element) -> web_sys::CssStyleDeclaration {
    if let Some(h) = e.dyn_ref::<HtmlElement>() {
        return h.style();
    }
    e.unchecked_ref::<web_sys::SvgElement>().style()
}
fn value_of(e: &Element) -> String {
    if let Some(i) = e.dyn_ref::<HtmlInputElement>() {
        i.value()
    } else if let Some(t) = e.dyn_ref::<HtmlTextAreaElement>() {
        t.value()
    } else if let Some(sel) = e.dyn_ref::<HtmlSelectElement>() {
        sel.value()
    } else {
        String::new()
    }
}
fn set_value(id: &str, v: &str) {
    let e = el(id);
    if let Some(i) = e.dyn_ref::<HtmlInputElement>() {
        i.set_value(v);
    } else if let Some(t) = e.dyn_ref::<HtmlTextAreaElement>() {
        t.set_value(v);
    } else if let Some(sel) = e.dyn_ref::<HtmlSelectElement>() {
        sel.set_value(v);
    }
}
fn focus_id(id: &str) {
    if let Some(h) = el(id).dyn_ref::<HtmlElement>() {
        h.focus().ok();
    }
}
pub(crate) fn set_photo_target(id: Option<String>) {
    PHOTO_TARGET.with(|p| *p.borrow_mut() = id);
}
fn cls_contains(id: &str, c: &str) -> bool {
    el(id).class_list().contains(c)
}
fn cls_add(id: &str, c: &str) {
    el(id).class_list().add_1(c).ok();
}
fn cls_remove(id: &str, c: &str) {
    el(id).class_list().remove_1(c).ok();
}
fn is_hidden(id: &str) -> bool {
    el(id).dyn_ref::<HtmlElement>().map(|h| h.hidden()).unwrap_or(false)
}
fn set_hidden(id: &str, v: bool) {
    if let Some(h) = el(id).dyn_ref::<HtmlElement>() {
        h.set_hidden(v);
    }
}
fn set_disabled(id: &str, v: bool) {
    if let Some(b) = el(id).dyn_ref::<HtmlButtonElement>() {
        b.set_disabled(v);
    }
}
fn inner_w() -> f64 {
    win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1440.0)
}
fn narrow() -> bool {
    inner_w() < 1200.0
}
fn typing_now() -> bool {
    doc().active_element().and_then(|a| a.dyn_ref::<HtmlElement>().map(|h| h.tag_name())).map(|t| t == "INPUT" || t == "TEXTAREA").unwrap_or(false)
}
fn same_el(a: &Element, b: &Element) -> bool {
    a == b
}

fn on_ev(t: &EventTarget, name: &str, f: impl FnMut(Event) + 'static) {
    let c = Closure::<dyn FnMut(Event)>::new(f);
    t.add_event_listener_with_callback(name, c.as_ref().unchecked_ref()).expect("listener");
    c.forget();
}
fn on_id(id: &str, name: &str, f: impl FnMut() + 'static) {
    let mut f = f;
    on_ev(&el(id), name, move |_| f());
}
fn later(ms: i32, f: impl FnOnce() + 'static) {
    let g = Closure::once(f);
    win().set_timeout_with_callback_and_timeout_and_arguments_0(g.as_ref().unchecked_ref(), ms).ok();
    g.forget();
}

fn toast(msg: &str) {
    set_text("toastText", msg);
    cls_add("toast", "show");
    let old = TOAST_TIMER.with(|t| t.borrow_mut().take());
    if let Some(h) = old {
        win().clear_timeout_with_handle(h);
    }
    let g = Closure::once(|| cls_remove("toast", "show"));
    let h = win().set_timeout_with_callback_and_timeout_and_arguments_0(g.as_ref().unchecked_ref(), 2400).ok();
    TOAST_TIMER.with(|t| *t.borrow_mut() = h);
    g.forget();
}

/* ------------------------------------------------------------------ 视图 */
fn apply_view() {
    let v = with(|s| s.view);
    el("plan").set_attribute("viewBox", &format!("{:.2} {:.2} {:.2} {:.2}", v.x, v.y, v.w, v.h)).ok();
    let z = format!("{}%", (BASE_W / v.w * 100.0).round() as u32);
    set_text("zoomLabel", &z);
    set_text("mZoomLabel", &z);
}

/// 画布的屏幕变换矩阵 (a,b,c,d,e,f)，对应 getScreenCTM()
fn screen_ctm() -> Option<(f64, f64, f64, f64, f64, f64)> {
    let g = el("plan").dyn_ref::<SvgGraphicsElement>()?.get_screen_ctm()?;
    Some((g.a() as f64, g.b() as f64, g.c() as f64, g.d() as f64, g.e() as f64, g.f() as f64))
}

/// 屏幕坐标 → 画布世界坐标
fn to_world(cx: f64, cy: f64) -> Pt {
    match screen_ctm() {
        Some((a, b, c, d, e, f)) => {
            let det = a * d - b * c;
            if det.abs() < 1e-12 {
                return (0.0, 0.0);
            }
            let (x, y) = (cx - e, cy - f);
            ((d * x - c * y) / det, (a * y - b * x) / det)
        }
        None => (0.0, 0.0),
    }
}

fn cancel_anim() {
    ANIM.with(|a| *a.borrow_mut() += 1);
}

fn zoom_at(f: f64, cx: f64, cy: f64) {
    cancel_anim();
    let before = to_world(cx, cy);
    with_m(|s| {
        s.view.w = (s.view.w / f).clamp(300.0, 2600.0);
        s.view.h = s.view.w * RATIO;
    });
    apply_view();
    // 让鼠标下的世界点保持在原处
    let after = to_world(cx, cy);
    with_m(|s| {
        s.view.x += before.0 - after.0;
        s.view.y += before.1 - after.1;
    });
    apply_view();
}

fn zoom_center(f: f64) {
    let r = el("plan").get_bounding_client_rect();
    zoom_at(f, r.left() + r.width() / 2.0, r.top() + r.height() / 2.0);
}

fn fit_view() {
    if with(|s| s.app_view == AppView::Items) {
        return;
    }
    cancel_anim();
    with_m(|s| {
        let b = s.outline().bbox();
        let pad = 52.0;
        s.view.w = (b.w + pad * 2.0).max((b.h + pad * 2.0) / RATIO);
        s.view.h = s.view.w * RATIO;
        s.view.x = b.x + b.w / 2.0 - s.view.w / 2.0;
        s.view.y = b.y + b.h / 2.0 - s.view.h / 2.0;
    });
    apply_view();
}

fn animate_to(cx: f64, cy: f64) {
    let token = ANIM.with(|a| {
        let mut b = a.borrow_mut();
        *b += 1;
        *b
    });
    let (tx, ty, sx, sy) = with(|s| (cx - s.view.w / 2.0, cy - s.view.h / 2.0, s.view.x, s.view.y));
    let t0 = Date::now();
    let cb: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let cb2 = cb.clone();
    *cb.borrow_mut() = Some(Closure::new(move |t: f64| {
        if token != ANIM.with(|a| *a.borrow()) {
            return;
        }
        let k = ((t - t0) / 430.0).min(1.0);
        let e = 1.0 - (1.0 - k).powi(3);
        with_m(|s| {
            s.view.x = sx + (tx - sx) * e;
            s.view.y = sy + (ty - sy) * e;
        });
        apply_view();
        if k < 1.0 {
            let f = cb2.borrow();
            win().request_animation_frame(f.as_ref().unwrap().as_ref().unchecked_ref()).ok();
        }
    }));
    let f = cb.borrow();
    win().request_animation_frame(f.as_ref().unwrap().as_ref().unchecked_ref()).ok();
}

fn flash_zone(id: &str) {
    let sel = format!("#scene [data-zone=\"{}\"]", id);
    if let Some(g) = q(&sel) {
        let _ = g.get_bounding_client_rect();
        g.class_list().add_1("flash").ok();
        later(3100, move || {
            if let Some(g) = q(&sel) {
                g.class_list().remove_1("flash").ok();
            }
        });
    }
}

fn focus_zone(id: &str) {
    let found = with(|s| s.doc.locate(id).map(|(r, a, z)| (r.id.clone(), a.id.clone(), z.shape.bbox())));
    let (rid, aid, b) = match found {
        Some(v) => v,
        None => return,
    };
    with_m(|s| {
        s.active_space = rid;
        s.active_area = aid;
        s.view_mode = ViewMode::Area;
        s.selected_zone = Some(id.to_string());
        s.ensure_expanded();
    });
    render_all();
    animate_to(b.x + b.w / 2.0, b.y + b.h / 2.0);
    flash_zone(id);
}

/// 找到某个区域所在的房间及其第一个收纳格
fn locate_area(id: &str) -> Option<(String, Option<String>)> {
    with(|s| {
        for r in &s.doc.rooms {
            if let Some(a) = r.areas.iter().find(|a| a.id == id) {
                return Some((r.id.clone(), a.zones.first().map(|z| z.id.clone())));
            }
        }
        None
    })
}

fn switch_room(id: &str, mode: ViewMode) {
    let first = with(|s| s.doc.room(id).and_then(|r| r.areas.first()).map(|a| a.id.clone()));
    with_m(|s| {
        s.active_space = id.to_string();
        s.active_area = first.unwrap_or_default();
        s.selected_zone = None;
        s.view_mode = mode;
        s.armed = None;
        s.ensure_expanded();
    });
    render_all();
    fit_view();
}

fn enter_area(id: &str) {
    let (rid, _) = match locate_area(id) {
        Some(v) => v,
        None => return,
    };
    with_m(|s| {
        s.active_space = rid;
        s.active_area = id.to_string();
        s.view_mode = ViewMode::Area;
        s.selected_zone = None;
        s.ensure_expanded();
    });
    render_all();
    fit_view();
}

fn go_room() {
    with_m(|s| {
        s.view_mode = ViewMode::Room;
        s.selected_zone = None;
    });
    render_all();
    fit_view();
}

/* ------------------------------------------------------------------ 渲染 */
fn render_all() {
    v2::render_all();
}
fn render_base() {
    render_head();
    render_tree();
    set_html("layerList", &with(|s| render::layers(s)));
    render_props();
    render_tray();
    render_scene();
    set_html("toolbar", &with(|s| render::toolbar(s)));
    let (c, t, h) = with(|s| render::corner(s));
    set_text("cornerCount", &c);
    set_text("cornerTool", &t);
    set_text("cornerHint", &h);
}

fn render_head() {
    let is_room = with(|s| s.view_mode == ViewMode::Room);
    let (u, r) = with(|s| (s.undo.len(), s.redo.len()));
    set_html("crumb", &with(|s| render::crumb(s)));
    set_text("spaceTitle", &with(|s| render::title(s)));
    set_text("spaceMeta", &with(|s| render::meta(s, narrow())));
    set_hidden("backRoomBtn", is_room);
    set_disabled("undoBtn", u == 0);
    set_disabled("redoBtn", r == 0);
    let (name, sub) = with(|s| render::mobile_sel(s));
    set_text("msName", &name);
    set_text("msSub", &sub);
}

fn render_tree() {
    set_text("spaceCount", &with(|s| render::tree_count(s)));
    set_html("spaceTree", &with(|s| render::tree(s)));
    update_batch_bar();
}

fn render_props() {
    if with(|s| s.view_mode == ViewMode::Room) {
        set_hidden("propEmpty", true);
        set_hidden("propBody", false);
        set_html("propBody", &with(|s| render::props_room(s)));
        return;
    }
    match with(|s| render::props_area(s)) {
        Some(h) => {
            set_hidden("propEmpty", true);
            set_hidden("propBody", false);
            set_html("propBody", &h);
        }
        None => {
            set_hidden("propEmpty", false);
            set_hidden("propBody", true);
            set_html("propBody", "");
        }
    }
}

fn render_tray() {
    let (count, armed, text, html) = with(|s| {
        (
            s.tray().len(),
            s.armed.is_some(),
            s.armed.as_deref().and_then(|id| s.doc.item(id)).map(|i| format!("已选中「{}」· 进入区域后点击目标收纳格完成放置", i.name)).unwrap_or_default(),
            render::tray(s),
        )
    });
    set_text("trayCount", &if count > 0 { format!("{} 件", count) } else { String::new() });
    el("armedBar").class_list().toggle_with_force("show", armed).ok();
    set_text("armedText", &text);
    set_html("trayList", &html);
    update_tray_batch_bar();
}

fn render_scene() {
    let (dot, bg, grid, html) = with(|s| {
        let c = pal(s.dark);
        (c.dot, c.canvas, s.grid, render::scene(s))
    });
    el("dotCircle").set_attribute("fill", dot).ok();
    el("bgRect").set_attribute("fill", bg).ok();
    estyle(&el("gridRect")).set_property("display", if grid { "" } else { "none" }).ok();
    set_html("scene", &html);
    render_draft();
}

fn poly_str(pts: &[Pt]) -> String {
    pts.iter().map(|p| format!("{},{}", n(p.0), n(p.1))).collect::<Vec<_>>().join(" ")
}

fn render_draft() {
    let c = with(|s| pal(s.dark));
    let html = DRAFT.with(|d| match d.borrow().as_ref() {
        None => String::new(),
        Some(Draft::Rect { r, invalid, .. }) => {
            let col = if *invalid { c.warn } else { c.accent };
            let mut h = format!(
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="8" fill="{}" fill-opacity="{}" stroke="{}" stroke-width="{}" stroke-dasharray="6 4"/>"#,
                n(r.x), n(r.y), n(r.w.max(0.0)), n(r.h.max(0.0)), col, if *invalid { ".14" } else { ".1" }, col, if *invalid { "2.4" } else { "2" }
            );
            if *invalid && r.w > 110.0 && r.h > 48.0 {
                let bw = (r.w - 12.0).min(180.0);
                h.push_str(&format!(r#"<rect x="{}" y="{}" width="{}" height="26" rx="7" fill="{}" stroke="{}" stroke-width="1"/>"#, n(r.x + (r.w - bw) / 2.0), n(r.y + r.h / 2.0 - 13.0), n(bw), c.warn_soft, col));
                h.push_str(&format!(
                    r#"<text x="{}" y="{}" font-size="11.5" fill="{}" font-weight="600" text-anchor="middle" class="svg-text">重叠 · 将自动避让</text>"#,
                    n(r.x + r.w / 2.0), n(r.y + r.h / 2.0 + 5.0), col
                ));
            }
            h
        }
        Some(Draft::Poly { pts, cursor }) => {
            let mut all = pts.clone();
            if let Some(cu) = cursor {
                all.push(*cu);
            }
            let mut h = String::new();
            if all.len() > 1 {
                h.push_str(&format!(r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="2" stroke-dasharray="6 4" stroke-linecap="round"/>"#, poly_str(&all), c.accent));
            }
            for p in &all {
                h.push_str(&format!(r#"<circle cx="{}" cy="{}" r="4" fill="{}"/>"#, n(p.0), n(p.1), c.accent));
            }
            h
        }
        Some(Draft::Line { pts }) => {
            if pts.len() > 1 { format!(r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round"/>"#, poly_str(pts), c.accent) } else { String::new() }
        }
        Some(Draft::Guide { r, dir, at }) => {
            if *dir == 'h' {
                format!(r#"<line x1="{}" x2="{}" y1="{}" y2="{}" stroke="{}" stroke-width="2" stroke-dasharray="7 5"/>"#, n(r.x), n(r.x + r.w), n(*at), n(*at), c.accent)
            } else {
                format!(r#"<line y1="{}" y2="{}" x1="{}" x2="{}" stroke="{}" stroke-width="2" stroke-dasharray="7 5"/>"#, n(r.y), n(r.y + r.h), n(*at), n(*at), c.accent)
            }
        }
    });
    set_html("draft", &html);
}

fn poly_done_btn() -> Element {
    if let Some(b) = q("#polyDone") {
        return b;
    }
    let b = doc().create_element("button").expect("button");
    b.set_id("polyDone");
    b.set_class_name("pill-btn");
    b.set_attribute("style", "position:absolute;right:12px;bottom:12px;z-index:20;background:var(--accent);color:#fff;border-color:var(--accent);box-shadow:var(--shadow-sm)").ok();
    b.set_inner_html(&format!("{}完成异形", render::icon("check", 15)));
    let _ = el("canvasWrap").append_child(&b);
    on_ev(&b, "click", |e| {
        e.stop_propagation();
        finish_poly();
    });
    b
}

fn sync_poly_btn() {
    let cnt = POLY.with(|p| p.borrow().len());
    if let Some(h) = poly_done_btn().dyn_ref::<HtmlElement>() {
        h.set_hidden(cnt < 3);
    }
}

/* ------------------------------------------------------------------ 提交 / 撤销 */
fn commit(f: impl FnOnce(&mut State)) {
    push_history();
    with_m(f);
    render_all();
    schedule_save();
}

fn undo() {
    if let Some(p) = with_m(|s| s.undo.pop()) {
        let cur = with(|s| s.snapshot());
        with_m(|s| {
            s.redo.push(cur);
            s.restore(&p);
        });
        render_all();
        schedule_save();
        toast("已撤销上一步");
    }
}

fn redo() {
    if let Some(p) = with_m(|s| s.redo.pop()) {
        let cur = with(|s| s.snapshot());
        with_m(|s| {
            s.undo.push(cur);
            s.restore(&p);
        });
        render_all();
        schedule_save();
        toast("已重做");
    }
}

/* ------------------------------------------------------------------ 持久化 */
pub fn cancel_save() {
    let old = SAVE_TIMER.with(|t| t.borrow_mut().take());
    if let Some(h) = old {
        win().clear_timeout_with_handle(h);
    }
}
fn schedule_save() {
    let old = SAVE_TIMER.with(|t| t.borrow_mut().take());
    if let Some(h) = old {
        win().clear_timeout_with_handle(h);
    }
    let g = Closure::once(save_now);
    let h = win().set_timeout_with_callback_and_timeout_and_arguments_0(g.as_ref().unchecked_ref(), 700).ok();
    SAVE_TIMER.with(|t| *t.borrow_mut() = h);
    g.forget();
}

fn save_now() {
    let json = with(|s| s.doc_json());
    spawn_local(async move {
        let init = RequestInit::new();
        init.set_method("PUT");
        init.set_body(&JsValue::from_str(&json));
        let req = match Request::new_with_str_and_init("/api/state", &init) {
            Ok(r) => r,
            Err(_) => return,
        };
        req.headers().set("content-type", "application/json").ok();
        let ok = match JsFuture::from(win().fetch_with_request(&req)).await {
            Ok(v) => v.unchecked_into::<Response>().ok(),
            Err(_) => false,
        };
        if !ok {
            toast("保存失败：请通过 NAS 上的服务地址访问，而不是直接打开网页文件");
        }
    });
}

async fn fetch_text(url: &str) -> Option<String> {
    let resp = JsFuture::from(win().fetch_with_str(url)).await.ok()?.dyn_into::<Response>().ok()?;
    let text = JsFuture::from(resp.text().ok()?).await.ok()?;
    text.as_string()
}

/// 启动时读取服务端已保存的数据；读不到（例如直接以 file:// 打开）则继续使用内置示例
fn load_remote() {
    spawn_local(async move {
        let remote = fetch_text("/api/state").await.and_then(|t| serde_json::from_str::<Doc>(&t).ok());
        let empty = match &remote {
            Some(d) if !d.rooms.is_empty() => {
                with_m(|s| s.doc = d.clone());
                false
            }
            _ => true,
        };
        if empty {
            with_m(|s| s.doc = seed::seed());
        }
        render_all();
        fit_view();
        if empty {
            save_now();
        }
    });
}

/* ------------------------------------------------------------------ 文件 / 照片 */
fn bag(mime: &str) -> web_sys::BlobPropertyBag {
    let b = web_sys::BlobPropertyBag::new();
    b.set_type(mime);
    b
}

fn bytes_to_blob(bytes: &[u8], mime: &str) -> Option<web_sys::Blob> {
    let arr = Array::of1(&Uint8Array::from(bytes).into());
    web_sys::Blob::new_with_u8_array_sequence_and_options(&arr, &bag(mime)).ok()
}

async fn blob_to_bytes(blob: web_sys::Blob) -> Option<Vec<u8>> {
    let ab = JsFuture::from(blob.array_buffer()).await.ok()?.dyn_into::<js_sys::ArrayBuffer>().ok()?;
    Some(Uint8Array::new(&ab).to_vec())
}

fn read_file(file: web_sys::File, done: Rc<dyn Fn(Vec<u8>, String)>) {
    let mime = file.type_();
    let reader = web_sys::FileReader::new().expect("FileReader");
    let r2 = reader.clone();
    let fl: js_sys::Function = Closure::once_into_js(move || {
        let bytes = r2.result().ok().and_then(|v| v.dyn_into::<js_sys::ArrayBuffer>().ok()).map(|ab| Uint8Array::new(&ab).to_vec()).unwrap_or_default();
        done(bytes, mime);
    }).unchecked_into();
    reader.set_onloadend(Some(&fl));
    reader.read_as_array_buffer(&file).ok();
}

/// 用 canvas 把图片压到最长边 520px 的 JPEG；解码失败时退回原文件
fn compress(bytes: Vec<u8>, mime: String, done: Rc<dyn Fn(Vec<u8>, String)>) {
    let blob = match bytes_to_blob(&bytes, &mime) {
        Some(b) => b,
        None => return done(bytes, mime),
    };
    let url = web_sys::Url::create_object_url_with_blob(&blob).unwrap_or_default();
    let img = HtmlImageElement::new().expect("Image");
    let img2 = img.clone();
    let (raw_ok, raw_err) = ((bytes.clone(), mime.clone()), (bytes, mime));
    let (url_ok, url_err, url_src) = (url.clone(), url.clone(), url);
    let done_load = done.clone();
    let f: js_sys::Function = Closure::once_into_js(move || {
        web_sys::Url::revoke_object_url(&url_ok).ok();
        let ctx = doc().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()).and_then(|c| c.get_context("2d").ok().flatten().and_then(|o| o.dyn_into::<CanvasRenderingContext2d>().ok().map(|x| (c, x))));
        let (canvas, ctx) = match ctx {
            Some(v) => v,
            None => return done_load(raw_ok.0, raw_ok.1),
        };
        let (iw, ih) = (img2.natural_width() as f64, img2.natural_height() as f64);
        if iw <= 0.0 || ih <= 0.0 {
            return done_load(raw_ok.0, raw_ok.1);
        }
        let scale = 1.0f64.min(520.0 / iw.max(ih));
        canvas.set_width((iw * scale).max(1.0) as u32);
        canvas.set_height((ih * scale).max(1.0) as u32);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill_rect(0.0, 0.0, canvas.width() as f64, canvas.height() as f64);
        if ctx.draw_image_with_html_image_element_and_dw_and_dh(&img2, 0.0, 0.0, canvas.width() as f64, canvas.height() as f64).is_err() {
            return done_load(raw_ok.0, raw_ok.1);
        }
        let done_cf = done_load.clone();
        let cf: js_sys::Function = Closure::once_into_js(move |b: Option<web_sys::Blob>| {
            spawn_local(async move {
                let out = match b {
                    Some(b) => match blob_to_bytes(b).await {
                        Some(v) => (v, "image/jpeg".to_string()),
                        None => raw_ok,
                    },
                    None => raw_ok,
                };
                done_cf(out.0, out.1);
            });
        }).unchecked_into();
        canvas.to_blob_with_type_and_encoder_options(&cf, "image/jpeg", &JsValue::from_f64(0.78)).ok();
    }).unchecked_into();
    let _ = img.add_event_listener_with_callback("load", &f);
    let fe: js_sys::Function = Closure::once_into_js(move || {
        web_sys::Url::revoke_object_url(&url_err).ok();
        done(raw_err.0, raw_err.1);
    }).unchecked_into();
    let _ = img.add_event_listener_with_callback("error", &fe);
    img.set_src(&url_src);
}

fn upload_photo(id: String, bytes: Vec<u8>, mime: String) {
    let blob = match bytes_to_blob(&bytes, &mime) {
        Some(b) => b,
        None => {
            toast("照片处理失败");
            return;
        }
    };
    toast("正在上传照片…");
    spawn_local(async move {
        let init = RequestInit::new();
        init.set_method("POST");
        init.set_body(&blob);
        let resp = match Request::new_with_str_and_init(&format!("/api/items/{}/photo", id), &init) {
            Ok(r) => JsFuture::from(win().fetch_with_request(&r)).await.ok().and_then(|v| v.dyn_into::<Response>().ok()),
            Err(_) => None,
        };
        let ok = match resp {
            Some(r) if r.ok() => true,
            Some(r) => {
                let detail = JsFuture::from(r.text().unwrap_or_else(|_| js_sys::Promise::resolve(&JsValue::from_str("")))).await
                    .ok().and_then(|v| v.as_string()).unwrap_or_default();
                let status = r.status();
                toast(&format!("照片上传失败（HTTP {status}）{}", if detail.is_empty() { String::new() } else { format!("：{detail}") }));
                return;
            }
            None => {
                toast("照片上传失败：请通过 NAS 服务地址访问本页面后重试");
                return;
            }
        };
        if ok {
            let v = Date::now() as u64;
            commit(|s| {
                if let Some(it) = s.doc.item_mut(&id) {
                    it.photo = true;
                    it.photo_v = v;
                }
            });
            render_all();
            toast("照片已保存，所有设备可见");
        }
    });
}

fn delete_photo(id: String) {
    spawn_local(async move {
        let init = RequestInit::new();
        init.set_method("DELETE");
        if let Ok(r) = Request::new_with_str_and_init(&format!("/api/items/{}/photo", id), &init) {
            let _ = JsFuture::from(win().fetch_with_request(&r)).await;
        }
        let v = Date::now() as u64;
        commit(|s| {
            if let Some(it) = s.doc.item_mut(&id) {
                it.photo = false;
                it.photo_v = v;
            }
        });
        render_all();
        toast("照片已移除");
    });
}

/* ------------------------------------------------------------------ 导出 */
fn download_blob(blob: &web_sys::Blob, name: &str) -> Option<()> {
    let url = web_sys::Url::create_object_url_with_blob(blob).unwrap_or_default();
    let a: HtmlAnchorElement = doc().create_element("a").ok()?.dyn_into().ok()?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    later(1500, move || {
        web_sys::Url::revoke_object_url(&url).ok();
    });
    Some(())
}

fn text_blob(text: &str, mime: &str) -> Option<web_sys::Blob> {
    web_sys::Blob::new_with_str_sequence_and_options(&Array::of1(&JsValue::from_str(text)), &bag(mime)).ok()
}

async fn fetch_data_url(url: String) -> Option<String> {
    let resp = JsFuture::from(win().fetch_with_str(&url)).await.ok()?.dyn_into::<Response>().ok()?;
    let blob = JsFuture::from(resp.blob().ok()?).await.ok()?.dyn_into::<web_sys::Blob>().ok()?;
    let r = web_sys::FileReader::new().ok()?;
    let r2 = r.clone();
    let promise = js_sys::Promise::new(&mut move |resolve: js_sys::Function, _reject: js_sys::Function| {
        let resolve2 = resolve.clone();
        let fr = r2.clone();
        let c = Closure::once(move || {
            let v = fr.result().unwrap_or(JsValue::UNDEFINED);
            let _ = resolve2.call1(&JsValue::NULL, &v);
        });
        let _ = r2.set_onloadend(Some(c.as_ref().unchecked_ref()));
        c.forget();
    });
    let _ = r.read_as_data_url(&blob);
    JsFuture::from(promise).await.ok()?;
    r.result().ok()?.as_string()
}

/// 导出前把照片链接换成内嵌的 data URL，使导出的 SVG / PNG 不依赖服务
fn embed_photos(svg: String, done: Box<dyn FnOnce(String)>) {
    let next = svg.find("\"/api/items/").map(|i| {
        let j = svg[i + 1..].find('"').map(|k| i + 1 + k).unwrap_or(svg.len());
        (i + 1, j)
    });
    match next {
        None => done(svg),
        Some((a, b)) => {
            let url = svg[a..b].to_string();
            let (head, tail) = (svg[..a].to_string(), svg[b..].to_string());
            spawn_local(async move {
                let mid = fetch_data_url(url).await.unwrap_or_default();
                embed_photos(format!("{}{}{}", head, mid, tail), done);
            });
        }
    }
}

fn export_name() -> String {
    let (room, area, is_room) = with(|s| (s.room().map(|r| r.name.clone()).unwrap_or_default(), s.area().map(|a| a.name.clone()).unwrap_or_default(), s.view_mode == ViewMode::Room));
    let d = Date::new_0();
    let stamp = format!("{}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date());
    if is_room {
        format!("格间-{}-房间概览-{}", room, stamp)
    } else {
        format!("格间-{}-{}-{}", room, area, stamp)
    }
}

fn do_export(kind: &str) {
    close_menus();
    let name = export_name();
    let (svg, json) = with(|s| (render::export_svg(s, &render::scene_for_export(s)), s.doc_json()));
    match kind {
        "json" => {
            if let Some(b) = text_blob(&json, "application/json;charset=utf-8") {
                let _ = download_blob(&b, &format!("{}.json", name));
            }
            toast("三级空间数据已导出为 JSON");
        }
        "svg" => {
            embed_photos(svg, Box::new(move |svg| {
                if let Some(b) = text_blob(&svg, "image/svg+xml;charset=utf-8") {
                    let _ = download_blob(&b, &format!("{}.svg", name));
                }
                toast("平面图已导出为 SVG（照片已内嵌）");
            }));
        }
        _ => {
            embed_photos(svg, Box::new(move |svg| {
                let blob = match text_blob(&svg, "image/svg+xml;charset=utf-8") {
                    Some(b) => b,
                    None => return,
                };
                let url = web_sys::Url::create_object_url_with_blob(&blob).unwrap_or_default();
                let url_src = url.clone();
                let img = HtmlImageElement::new().expect("Image");
                let img2 = img.clone();
                let f: js_sys::Function = Closure::once_into_js(move || {
                    web_sys::Url::revoke_object_url(&url).ok();
                    let ctx = doc().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()).and_then(|c| c.get_context("2d").ok().flatten().and_then(|o| o.dyn_into::<CanvasRenderingContext2d>().ok().map(|x| (c, x))));
                    let (canvas, ctx) = match ctx {
                        Some(v) => v,
                        None => return toast("PNG 生成失败，请改用 SVG 导出"),
                    };
                    canvas.set_width(2080);
                    canvas.set_height((2080.0 * RATIO).round() as u32);
                    ctx.set_fill_style_str("#ffffff");
                    ctx.fill_rect(0.0, 0.0, canvas.width() as f64, canvas.height() as f64);
                    if ctx.draw_image_with_html_image_element_and_dw_and_dh(&img2, 0.0, 0.0, canvas.width() as f64, canvas.height() as f64).is_err() {
                        return toast("PNG 生成失败，请改用 SVG 导出");
                    }
                    let cf: js_sys::Function = Closure::once_into_js(move |b: Option<web_sys::Blob>| match b {
                        Some(b) => {
                            let _ = download_blob(&b, &format!("{}.png", name));
                            toast("平面图已导出为 PNG");
                        }
                        None => toast("PNG 生成失败，请改用 SVG 导出"),
                    }).unchecked_into();
                    canvas.to_blob_with_type_and_encoder_options(&cf, "image/png", &JsValue::from_f64(0.92)).ok();
                }).unchecked_into();
                let _ = img.add_event_listener_with_callback("load", &f);
                img.set_src(&url_src);
            }));
        }
    }
}

/* ------------------------------------------------------------------ 弹层开关 */
fn close_menus() {
    for id in ["exportMenu", "mobileMoreMenu", "searchResults", "areaMenu", "rowMenu"] {
        set_hidden(id, true);
    }
}
fn close_tpl() {
    cls_remove("tplModal", "show");
    cls_remove("tplScrim", "show");
}
fn open_tpl() {
    close_item();
    set_html("tplGrid", &with(|s| render::templates(s)));
    cls_add("tplModal", "show");
    cls_add("tplScrim", "show");
    close_menus();
}
fn close_item() {
    cls_remove("itemModal", "show");
    cls_remove("itemScrim", "show");
}
fn open_item(id: &str) {
    if with(|s| s.doc.item(id).is_none()) {
        return;
    }
    PHOTO_TARGET.with(|p| *p.borrow_mut() = Some(id.to_string()));
    close_menus();
    cls_remove("toast", "show");
    render_item_modal();
    cls_add("itemModal", "show");
    cls_add("itemScrim", "show");
}
fn render_item_modal() {
    let data = PHOTO_TARGET.with(|p| p.borrow().clone()).and_then(|id| with(|s| render::item_modal(s, &id)));
    if let Some((title, path, body)) = data {
        set_text("itemTitle", &title);
        set_text("itemPath", &path);
        set_html("itemBody", &body);
    }
}
fn set_nav(which: &str) {
    if let Ok(list) = doc().query_selector_all(".mobile-nav button") {
        for i in 0..list.length() {
            if let Some(b) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let on = attr(&b, "data-drawer").as_deref() == Some(which);
                b.class_list().toggle_with_force("active", on).ok();
            }
        }
    }
}
fn close_drawers() {
    cls_remove("leftPanel", "open");
    cls_remove("rightPanel", "open");
    cls_remove("drawerScrim", "show");
    set_nav("canvas");
}
fn open_drawer(which: &str) {
    close_menus();
    close_tpl();
    close_item();
    if which == "canvas" {
        close_drawers();
        return;
    }
    el("leftPanel").class_list().toggle_with_force("open", which == "left").ok();
    el("rightPanel").class_list().toggle_with_force("open", which == "right").ok();
    cls_add("drawerScrim", "show");
    set_nav(which);
}

/* ------------------------------------------------------------------ 业务动作 */
fn layer_blocked(key: &str) -> bool {
    let (name, visible, locked) = with(|s| (s.layer(key).name, s.layer(key).visible, s.layer(key).locked));
    if !visible {
        toast(&format!("{}图层已隐藏，请先显示", name));
        return true;
    }
    if locked {
        toast(&format!("{}图层已锁定，请先解锁", name));
        return true;
    }
    false
}

fn snapv(v: f64) -> f64 {
    if with(|s| s.snap) {
        (v / 20.0).round() * 20.0
    } else {
        v.round()
    }
}

/// 当前区域内除 `skip` 之外的格子矩形
fn zone_obstacles(skip: Option<&str>) -> Option<(Vec<R>, R)> {
    with(|s| {
        let a = s.area()?;
        let obs = a.zones.iter().filter(|z| Some(z.id.as_str()) != skip).map(|z| z.shape.bbox()).collect();
        Some((obs, geom::outline_box(&a.outline)))
    })
}

fn place_item(item_id: &str, zone_id: &str) {
    let check = with(|s| {
        let z = s.zone(zone_id).ok_or("收纳格不存在")?;
        if s.view_mode != ViewMode::Area {
            return Err("请先进入一个区域，再放入收纳格");
        }
        if s.layer("items").locked {
            return Err("物品图层已锁定，请先解锁");
        }
        if s.doc.items_in(&z.id).len() >= z.cap as usize {
            return Err("容量已满，请先提高容量");
        }
        Ok((s.doc.item(item_id).ok_or("物品不存在")?.name.clone(), z.name.clone()))
    });
    let (name, zname) = match check {
        Ok(v) => v,
        Err(m) => {
            toast(m);
            return;
        }
    };
    let (iid, zid) = (item_id.to_string(), zone_id.to_string());
    commit(move |s| {
        let (area, space) = (s.active_area.clone(), s.active_space.clone());
        if let Some(it) = s.doc.item_mut(&iid) {
            it.zone = Some(zid.clone());
            it.area = Some(area);
            it.space = Some(space);
        }
        s.armed = None;
        s.selected_zone = Some(zid);
    });
    flash_zone(zone_id);
    toast(&format!("「{}」已放入「{}」", name, zname));
}

fn set_armed(id: &str) {
    if with(|s| s.layer("items").locked) {
        toast("物品图层已锁定，请先解锁");
        return;
    }
    with_m(|s| s.armed = if s.armed.as_deref() == Some(id) { None } else { Some(id.to_string()) });
    render_tray();
    if with(|s| s.armed.is_some()) {
        toast("已选中物品 · 进入区域后点击目标收纳格放置");
    }
}

fn remove_item(id: &str) {
    let id = id.to_string();
    commit(move |s| {
        if let Some(it) = s.doc.item_mut(&id) {
            it.zone = None;
            it.area = None;
            it.space = None;
        }
    });
    toast("已移回待收纳托盘");
}

/* ================= 三级节点增删改 / 批量 / 重绘 / 布局 ================= */
thread_local! {
    static CONFIRM_CB: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static ROW_MENU_CTX: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    static SPLIT: RefCell<Option<(&'static str, f64, f64)>> = const { RefCell::new(None) };
}

fn inner_h() -> f64 {
    win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(900.0)
}
fn cls_force(id: &str, cls: &str, on: bool) {
    let _ = el(id).class_list().toggle_with_force(cls, on);
}

/* ---------- 确认弹窗 ---------- */
fn ask_confirm(text: String, f: impl FnOnce() + 'static) {
    set_text("confirmText", &text);
    CONFIRM_CB.with(|c| *c.borrow_mut() = Some(Box::new(f)));
    close_menus();
    cls_add("confirmModal", "show");
    cls_add("confirmScrim", "show");
}
fn close_confirm() {
    cls_remove("confirmModal", "show");
    cls_remove("confirmScrim", "show");
    CONFIRM_CB.with(|c| *c.borrow_mut() = None);
}

/* ---------- 删除（物品退回托盘） ---------- */
fn delete_room_in(s: &mut State, id: &str) {
    for it in s.doc.items.iter_mut() {
        if it.space.as_deref() == Some(id) {
            it.space = None;
            it.area = None;
            it.zone = None;
        }
    }
    s.doc.rooms.retain(|r| r.id != id);
}
fn delete_area_any(s: &mut State, id: &str) {
    for it in s.doc.items.iter_mut() {
        if it.area.as_deref() == Some(id) {
            it.space = None;
            it.area = None;
            it.zone = None;
        }
    }
    for r in s.doc.rooms.iter_mut() {
        r.areas.retain(|a| a.id != id);
    }
}
fn delete_zone_any(s: &mut State, id: &str) {
    for it in s.doc.items.iter_mut() {
        if it.zone.as_deref() == Some(id) {
            it.space = None;
            it.area = None;
            it.zone = None;
        }
    }
    for r in s.doc.rooms.iter_mut() {
        for a in r.areas.iter_mut() {
            a.zones.retain(|z| z.id != id);
        }
    }
}
/// 删除后修正当前视图引用，避免指向已删除节点
fn fix_after_deletes(s: &mut State) {
    s.redraw = None;
    s.rename = None;
    if s.doc.rooms.iter().all(|r| r.id != s.active_space) || s.doc.rooms.is_empty() {
        s.active_space = s.doc.rooms.first().map(|r| r.id.clone()).unwrap_or_default();
        s.active_area = String::new();
        s.selected_zone = None;
        s.view_mode = ViewMode::Room;
        return;
    }
    let area_ok = s.room().map(|r| r.areas.iter().any(|a| a.id == s.active_area)).unwrap_or(false);
    if !area_ok {
        s.active_area = s.room().and_then(|r| r.areas.first()).map(|a| a.id.clone()).unwrap_or_default();
        s.selected_zone = None;
        s.view_mode = ViewMode::Room;
    } else if let Some(zid) = s.selected_zone.clone() {
        let z_ok = s.room().map(|r| r.areas.iter().any(|a| a.zones.iter().any(|z| z.id == zid))).unwrap_or(false);
        if !z_ok {
            s.selected_zone = None;
        }
    }
}

/* ---------- 节点元信息 ---------- */
fn node_label(kind: &str) -> &'static str {
    match kind {
        "room" => "房间",
        "area" => "区域",
        _ => "收纳格",
    }
}
fn node_name(s: &State, kind: &str, id: &str) -> Option<String> {
    match kind {
        "room" => s.doc.room(id).map(|r| r.name.clone()),
        "area" => s.doc.rooms.iter().flat_map(|r| r.areas.iter()).find(|a| a.id == id).map(|a| a.name.clone()),
        _ => s.doc.rooms.iter().flat_map(|r| r.areas.iter()).flat_map(|a| a.zones.iter()).find(|z| z.id == id).map(|z| z.name.clone()),
    }
}
fn children_summary(s: &State, kind: &str, id: &str) -> String {
    match kind {
        "room" => {
            let r = s.doc.room(id);
            format!("含 {} 个区域、{} 个收纳格", r.map(|r| r.areas.len()).unwrap_or(0), r.map(|r| r.areas.iter().map(|a| a.zones.len()).sum::<usize>()).unwrap_or(0))
        }
        "area" => {
            let a = s.doc.rooms.iter().flat_map(|r| r.areas.iter()).find(|a| a.id == id);
            format!("含 {} 个收纳格、{} 件物品", a.map(|a| a.zones.len()).unwrap_or(0), a.map(|a| s.doc.items.iter().filter(|i| i.area.as_deref() == Some(a.id.as_str())).count()).unwrap_or(0))
        }
        _ => {
            let n = s.doc.rooms.iter().flat_map(|r| r.areas.iter()).flat_map(|a| a.zones.iter()).find(|z| z.id == id).map(|z| s.doc.items_in(&z.id).len()).unwrap_or(0);
            format!("格内现有 {} 件物品", n)
        }
    }
}
fn zone_parents(s: &State, zid: &str) -> Option<(String, String)> {
    for r in &s.doc.rooms {
        for a in &r.areas {
            if a.zones.iter().any(|z| z.id == zid) {
                return Some((r.id.clone(), a.id.clone()));
            }
        }
    }
    None
}

/* ---------- 树行菜单 / 重命名 ---------- */
fn open_row_menu(kind: &str, id: &str, x: f64, y: f64) {
    let name = with(|s| node_name(s, kind, id)).unwrap_or_default();
    ROW_MENU_CTX.with(|c| *c.borrow_mut() = Some((kind.to_string(), id.to_string())));
    close_menus();
    set_html(
        "rowMenu",
        &format!(
            r#"<div class="rm-title">{n}</div><button data-rm="rename">{ri}重命名</button><button data-rm="redraw">{ri}重绘轮廓 / 形状</button><button data-rm="delete" class="danger">{di}删除该{k}</button>"#,
            n = esc(&name), ri = render::icon("edit", 15), di = render::icon("trash", 15), k = node_label(kind)
        ),
    );
    let m = el("rowMenu");
    let left = x.clamp(8.0, (inner_w() - 190.0).max(8.0));
    let top = (y + 6.0).min((inner_h() - 200.0).max(8.0));
    estyle(&m).set_property("left", &format!("{}px", left)).ok();
    estyle(&m).set_property("top", &format!("{}px", top)).ok();
    set_hidden("rowMenu", false);
}
fn focus_rename() {
    if let Some(i) = doc().query_selector("input[data-rename]").ok().flatten().and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        i.focus().ok();
        i.select();
    }
}
fn commit_rename(v: String) {
    let ctx = with_m(|s| s.rename.take());
    if let Some((k, id)) = ctx {
        let v = v.trim().to_string();
        if v.is_empty() {
            render_tree();
            toast("名称不能为空，已取消重命名");
            return;
        }
        commit(move |s| {
            match k.as_str() {
                "room" => {
                    if let Some(r) = s.doc.room_mut(&id) {
                        r.name = v.clone();
                    }
                }
                "area" => {
                    for r in s.doc.rooms.iter_mut() {
                        for a in r.areas.iter_mut() {
                            if a.id == id {
                                a.name = v.clone();
                            }
                        }
                    }
                }
                _ => {
                    for r in s.doc.rooms.iter_mut() {
                        for a in r.areas.iter_mut() {
                            for z in a.zones.iter_mut() {
                                if z.id == id {
                                    z.name = v.clone();
                                }
                            }
                        }
                    }
                }
            }
        });
        toast("名称已更新");
    }
}

/* ---------- 批量管理（树） ---------- */
fn toggle_batch_sel(kind: &str, id: &str) {
    with_m(|s| {
        if let Some(p) = s.batch_sel.iter().position(|(a, b)| a == kind && b == id) {
            s.batch_sel.remove(p);
        } else {
            s.batch_sel.push((kind.to_string(), id.to_string()));
        }
    });
    render_tree();
}
fn update_batch_bar() {
    let (on, sel) = with(|s| (s.batch, s.batch_sel.clone()));
    set_hidden("batchBar", !on);
    cls_force("batchBtn", "is-on", on);
    set_text("batchCount", &sel.len().to_string());
    let parts: Vec<String> = [("room", "房间"), ("area", "区域"), ("zone", "格子")]
        .iter()
        .filter(|(k, _)| sel.iter().any(|(a, _)| a == k))
        .map(|(k, n)| format!("{} {}", n, sel.iter().filter(|(a, _)| a == k).count()))
        .collect();
    set_text("batchDetail", &if parts.is_empty() { "点击树上任意节点勾选".into() } else { parts.join(" · ") });
}
fn exit_batch() {
    with_m(|s| {
        s.batch = false;
        s.batch_sel.clear();
        s.rename = None;
    });
    render_tree();
}
fn batch_delete_clicked() {
    let sel = with(|s| s.batch_sel.clone());
    if sel.is_empty() {
        toast("先勾选要删除的房间 / 区域 / 收纳格");
        return;
    }
    let parts: Vec<String> = [("room", "房间"), ("area", "区域"), ("zone", "收纳格")]
        .iter()
        .filter(|(k, _)| sel.iter().any(|(a, _)| a == k))
        .map(|(k, n)| format!("{} {}", n, sel.iter().filter(|(a, _)| a == k).count()))
        .collect();
    ask_confirm(format!("将删除 {} 个节点（{}）。其中的物品不会丢失，会退回待收纳托盘。", sel.len(), parts.join("、")), move || {
        let rooms: Vec<String> = sel.iter().filter(|(k, _)| k == "room").map(|(_, i)| i.clone()).collect();
        let areas: Vec<String> = sel.iter().filter(|(k, _)| k == "area").map(|(_, i)| i.clone()).collect();
        let zones: Vec<String> = sel.iter().filter(|(k, _)| k == "zone").map(|(_, i)| i.clone()).collect();
        commit(move |s| {
            for id in &rooms {
                delete_room_in(s, id);
            }
            for id in &areas {
                delete_area_any(s, id);
            }
            for id in &zones {
                delete_zone_any(s, id);
            }
            fix_after_deletes(s);
            s.batch_sel.clear();
            s.batch = false;
        });
        render_all();
        fit_view();
        toast("已删除所选节点 · 物品已退回托盘，可撤销");
    });
}
fn delete_node_confirmed(kind: &str, id: &str) {
    let (name, summary) = with(|s| (node_name(s, kind, id).unwrap_or_default(), children_summary(s, kind, id)));
    let (k, i) = (kind.to_string(), id.to_string());
    ask_confirm(format!("删除「{}」？{}。其中的物品会退回待收纳托盘。", name, summary), move || {
        commit(move |s| {
            match k.as_str() {
                "room" => delete_room_in(s, &i),
                "area" => delete_area_any(s, &i),
                _ => delete_zone_any(s, &i),
            }
            fix_after_deletes(s);
        });
        render_all();
        fit_view();
        toast("已删除 · 可撤销");
    });
}

/* ---------- 轮廓重绘 ---------- */
fn start_redraw(kind: &str, id: &str) {
    match kind {
        "room" => switch_room(id, ViewMode::Room),
        "area" => {
            let rid = with(|s| s.doc.rooms.iter().find(|r| r.areas.iter().any(|a| a.id == id)).map(|r| r.id.clone()));
            if let Some(rid) = rid {
                switch_room(&rid, ViewMode::Room);
            }
        }
        _ => {
            let found = with(|s| zone_parents(s, id).map(|(rid, aid)| (rid, aid)));
            if let Some((rid, aid)) = found {
                with_m(|s| {
                    s.active_space = rid;
                    s.active_area = aid;
                    s.view_mode = ViewMode::Area;
                    s.selected_zone = Some(id.to_string());
                    s.ensure_expanded();
                });
                render_all();
            }
        }
    }
    with_m(|s| {
        s.redraw = Some((kind.to_string(), id.to_string()));
        s.tool = "rect".into();
    });
    render_all();
    toast("拖出新轮廓，或切到「异形」逐点绘制 · Esc 取消");
}
fn end_redraw(_msg: &str) {
    with_m(|s| {
        s.redraw = None;
        s.tool = "select".into();
    });
    render_all();
    fit_view();
}
fn apply_redraw_shape(kind: &str, id: &str, shape: Shape) -> bool {
    let sh = shape.clone();
    let (k, i) = (kind.to_string(), id.to_string());
    commit(move |s| {
        match k.as_str() {
            "room" => {
                if let Some(r) = s.doc.room_mut(&i) {
                    r.outline = sh.clone();
                }
            }
            "area" => {
                for r in s.doc.rooms.iter_mut() {
                    for a in r.areas.iter_mut() {
                        if a.id == i {
                            a.room_shape = sh.clone();
                        }
                    }
                }
            }
            _ => {
                for r in s.doc.rooms.iter_mut() {
                    for a in r.areas.iter_mut() {
                        for z in a.zones.iter_mut() {
                            if z.id == i {
                                z.shape = sh.clone();
                            }
                        }
                    }
                }
            }
        }
    });
    toast(&format!("{}轮廓已更新", node_label(kind)));
    true
}

/* ---------- 物品：新建 / 永久删除 / 托盘批量 ---------- */
fn open_item_new() {
    for id in ["newItemName", "newItemCat", "newItemNote"] {
        if let Some(i) = el(id).dyn_ref::<HtmlInputElement>() {
            i.set_value("");
        }
        if let Some(t) = el(id).dyn_ref::<HtmlTextAreaElement>() {
            t.set_value("");
        }
    }
    close_menus();
    cls_add("itemNewModal", "show");
    cls_add("itemNewScrim", "show");
    if let Some(i) = el("newItemName").dyn_ref::<HtmlInputElement>() {
        i.focus().ok();
    }
}
fn close_item_new() {
    cls_remove("itemNewModal", "show");
    cls_remove("itemNewScrim", "show");
}
fn create_item() {
    let name = value_of(&el("newItemName")).trim().to_string();
    if name.is_empty() {
        toast("请填写物品名称");
        return;
    }
    let cat = value_of(&el("newItemCat")).trim().to_string();
    let cat = if cat.is_empty() { seed::guess_cat(&name).to_string() } else { cat };
    let note = value_of(&el("newItemNote"));
    let id = uid("it");
    let idc = id.clone();
    commit(move |s| {
        s.doc.items.push(Item { id: idc, name: name.clone(), cat: cat.clone(), space: None, area: None, zone: None, photo: false, photo_v: 0, tags: seed::guess_tags(&name, &cat), note: note.clone() });
    });
    close_item_new();
    toast("物品已创建 · 可拖入任意收纳格");
}
fn delete_item_permanent(id: &str) {
    delete_photo(id.to_string());
    let id = id.to_string();
    commit(move |s| {
        s.doc.items.retain(|i| i.id != id);
    });
    close_item();
    toast("物品已删除");
}
fn update_tray_batch_bar() {
    let (on, n) = with(|s| (s.item_batch, s.item_sel.len()));
    set_hidden("trayBatchBar", !on);
    cls_force("trayBatchBtn", "is-on", on);
    set_text("trayBatchCount", &n.to_string());
}
fn tray_toggle(id: &str) {
    with_m(|s| {
        if let Some(p) = s.item_sel.iter().position(|x| x == id) {
            s.item_sel.remove(p);
        } else {
            s.item_sel.push(id.to_string());
        }
    });
    render_tray();
}
fn tray_batch_place() {
    let (sel, zid) = with(|s| (s.item_sel.clone(), s.selected_zone.clone()));
    if sel.is_empty() {
        toast("先在托盘勾选物品");
        return;
    }
    let zid = match zid {
        Some(z) if with(|s| s.view_mode == ViewMode::Area && s.zone(&z).is_some()) => z,
        _ => {
            toast("请先在画布中选中一个收纳格，再批量放入");
            return;
        }
    };
    let mut placed = 0;
    let mut full = 0;
    push_history();
    with_m(|s| {
        for id in &sel {
            let (zcap, used, parents) = match s.zone(&zid) {
                Some(z) => (z.cap as usize, s.doc.items_in(&z.id).len(), zone_parents(s, &zid)),
                None => continue,
            };
            let Some((rid, aid)) = parents else { continue };
            if used >= zcap {
                full += 1;
                continue;
            }
            if let Some(it) = s.doc.item_mut(id) {
                it.space = Some(rid);
                it.area = Some(aid);
                it.zone = Some(zid.clone());
                placed += 1;
            }
        }
        s.item_sel.clear();
        s.item_batch = false;
    });
    render_all();
    schedule_save();
    let extra = if full > 0 { format!("（{} 件因容量已满跳过）", full) } else { String::new() };
    toast(&format!("已放入 {} 件物品{}", placed, extra));
}
fn tray_batch_delete() {
    let sel = with(|s| s.item_sel.clone());
    if sel.is_empty() {
        toast("先在托盘勾选物品");
        return;
    }
    let ids = sel.clone();
    ask_confirm(format!("永久删除 {} 件物品？物品记录可用撤销找回，但照片文件会从 NAS 删除。", sel.len()), move || {
        for id in &ids {
            delete_photo(id.clone());
        }
        let ids2 = ids.clone();
        commit(move |s| {
            s.doc.items.retain(|i| !ids2.contains(&i.id));
            s.item_sel.clear();
            s.item_batch = false;
        });
        toast("物品已删除");
    });
}

/* ---------- 布局：分栏拖拽 / 托盘停靠与折叠（localStorage 记忆） ---------- */
fn ls_get(k: &str) -> Option<String> {
    win().local_storage().ok().flatten().and_then(|s| s.get_item(k).ok().flatten())
}
fn ls_set(k: &str, v: &str) {
    if let Ok(Some(s)) = win().local_storage() {
        let _ = s.set_item(k, v);
    }
}
fn apply_layout() {
    let wide = inner_w() >= 1200.0;
    let want_right = ls_get("gejian.trayDock").as_deref() == Some("right") && wide;
    let body = match doc().body() {
        Some(b) => b,
        None => return,
    };
    let cls = body.class_list();
    let tray = doc().query_selector(".tray").ok().flatten();
    if want_right {
        let _ = cls.add_1("tray-right");
        let _ = cls.remove_1("tray-collapsed");
        if let Some(scroll) = doc().query_selector("#rightPanel .side-scroll").ok().flatten() {
            if let Some(t) = &tray {
                if t.parent_element().map(|p| p != scroll).unwrap_or(true) {
                    let _ = scroll.append_child(t);
                }
            }
        }
        set_text("trayDockBtn", "底部");
        set_text("trayFoldBtn", "收起");
    } else {
        let _ = cls.remove_1("tray-right");
        if let Some(main) = doc().query_selector("main.center-col").ok().flatten() {
            if let Some(t) = &tray {
                if t.parent_element().map(|p| p != main).unwrap_or(true) {
                    let _ = main.append_child(t);
                }
            }
        }
        set_text("trayDockBtn", "右侧");
        let folded = ls_get("gejian.trayFold").as_deref() == Some("1");
        if folded {
            let _ = cls.add_1("tray-collapsed");
        } else {
            let _ = cls.remove_1("tray-collapsed");
        }
        set_text("trayFoldBtn", if folded { "展开" } else { "收起" });
    }
    if let Some(root) = doc().document_element() {
        for (k, var) in [("gejian.leftW", "--left-w"), ("gejian.rightW", "--right-w"), ("gejian.trayH", "--tray-h")] {
            if let Some(v) = ls_get(k) {
                let _ = estyle(&root).set_property(var, &v);
            }
        }
    }
}
fn bind_splits() {
    for (id, which) in [("vSplitL", "left"), ("vSplitR", "right"), ("hSplit", "tray")] {
        let handle = el(id);
        let h2 = handle.clone();
        on_ev(&handle, "pointerdown", move |e| {
            let pe = e.unchecked_ref::<PointerEvent>();
            let docked = doc().body().map(|b| b.class_list().contains("tray-right")).unwrap_or(false);
            if which == "tray" && docked {
                return;
            }
            e.prevent_default();
            let _ = h2.set_pointer_capture(pe.pointer_id());
            cls_add(id, "drag");
            let base = match which {
                "left" => doc().query_selector("#leftPanel").ok().flatten().map(|p| p.get_bounding_client_rect().width()).unwrap_or(238.0),
                "right" => doc().query_selector("#rightPanel").ok().flatten().map(|p| p.get_bounding_client_rect().width()).unwrap_or(296.0),
                _ => doc().query_selector(".tray").ok().flatten().map(|t| t.get_bounding_client_rect().height()).unwrap_or(132.0),
            };
            SPLIT.with(|s| *s.borrow_mut() = Some((which, pe.client_x() as f64, base)));
        });
    }
    on_ev(doc().as_ref(), "pointermove", |e| {
        let cur = SPLIT.with(|s| *s.borrow());
        if let Some((which, x0, base)) = cur {
            let pe = e.unchecked_ref::<PointerEvent>();
            let root = match doc().document_element() {
                Some(r) => r,
                None => return,
            };
            match which {
                "left" => {
                    let w = (base + pe.client_x() as f64 - x0).clamp(248.0, 460.0);
                    let _ = estyle(&root).set_property("--left-w", &format!("{:.0}px", w));
                }
                "right" => {
                    let w = (base - (pe.client_x() as f64 - x0)).clamp(272.0, 460.0);
                    let _ = estyle(&root).set_property("--right-w", &format!("{:.0}px", w));
                }
                _ => {
                    let h = (base - (pe.client_y() as f64 - x0)).clamp(52.0, 380.0);
                    let _ = estyle(&root).set_property("--tray-h", &format!("{:.0}px", h));
                }
            }
        }
    });
    on_ev(doc().as_ref(), "pointerup", |_| {
        let cur = SPLIT.with(|s| s.borrow_mut().take());
        if let Some((which, _, _)) = cur {
            for id in ["vSplitL", "vSplitR", "hSplit"] {
                cls_remove(id, "drag");
            }
            let cs = doc().document_element().and_then(|r| win().get_computed_style(&r).ok()).flatten();
            let v = |var: &str| cs.as_ref().and_then(|c| c.get_property_value(var).ok()).unwrap_or_default();
            match which {
                "left" => ls_set("gejian.leftW", &v("--left-w")),
                "right" => ls_set("gejian.rightW", &v("--right-w")),
                _ => ls_set("gejian.trayH", &v("--tray-h")),
            }
        }
    });
}

fn next_room_shape(count: usize) -> Shape {
    let (gap, x0, y0, tw, th) = (16.0, 80.0, 80.0, 880.0, 520.0);
    let cw = (tw - gap * 2.0) / 3.0;
    let rh = (th - gap) / 2.0;
    let i = count % 6;
    Shape::rect(x0 + (i % 3) as f64 * (cw + gap), y0 + (i / 3) as f64 * (rh + gap), cw, rh)
}

fn shift_shape(shape: &Shape, dx: f64, dy: f64) -> Shape {
    match shape {
        Shape::Rect { x, y, w, h } => Shape::rect(x + dx, y + dy, *w, *h),
        Shape::Poly { pts } => Shape::poly(pts.iter().map(|p| (p.0 + dx, p.1 + dy)).collect()),
    }
}

/// 新建第二级区域：先找不重叠的位置；房间已排满时自动把房间轮廓向下扩展
fn add_area_from_shape(shape: Shape) {
    // 轮廓重绘：直接替换房间轮廓或区域边界
    let rd = with(|s| s.redraw.clone());
    if let Some((kind, id)) = rd {
        let r = shape.bbox();
        if r.w < 120.0 || r.h < 100.0 {
            toast("轮廓太小，请拖大一些（Esc 取消）");
            return;
        }
        let ok = if kind == "room" {
            true
        } else {
            with(|s| {
                let room = s.doc.rooms.iter().find(|rr| rr.areas.iter().any(|a| a.id == id))?;
                let obs: Vec<R> = room.areas.iter().filter(|a| a.id != id).map(|a| a.room_shape.bbox()).collect();
                Some(geom::inside_box(r, geom::outline_box(&room.outline)) && !obs.iter().any(|o| geom::overlaps(r, *o)))
            })
            .unwrap_or(false)
        };
        if !ok {
            toast("新边界与其它区域重叠或越界，请重画（Esc 取消）");
            return;
        }
        apply_redraw_shape(&kind, &id, shape);
        end_redraw("");
        return;
    }
    let src = shape.bbox();
    if src.w < 40.0 || src.h < 40.0 {
        toast("区域边界太小，请拖出更大的范围");
        return;
    }
    let plan = with(|s| {
        let room = s.room()?;
        let obs: Vec<R> = room.areas.iter().map(|a| a.room_shape.bbox()).collect();
        let mut f = geom::free_rect(src, &obs, geom::outline_box(&room.outline), 90.0);
        let mut grown: Option<Shape> = None;
        if f.is_none() {
            let base = room.outline.bbox();
            let g = Shape::rect(base.x, base.y, base.w, base.h + 280.0);
            let b2 = geom::outline_box(&g);
            f = geom::free_rect(R::new(b2.x + 20.0, base.y + base.h + 20.0, src.w.min(b2.w - 40.0), src.h.min(240.0)), &obs, geom::outline_box(&g), 90.0);
            if f.is_some() {
                grown = Some(g);
            }
        }
        Some((f?, grown, room.areas.len()))
    });
    let ((r, shrunk), grown, count) = match plan {
        Some(v) => v,
        None => {
            toast("房间内已无可用空间，请先调整已有区域");
            return;
        }
    };
    let final_shape = shift_shape(&shape, r.x - src.x, r.y - src.y);
    let moved = shrunk || (r.x - src.x).abs() > 1.0 || (r.y - src.y).abs() > 1.0;
    let (aid, zid) = (uid("a"), uid("z"));
    let grew = grown.is_some();
    commit(move |s| {
        let rid = s.active_space.clone();
        if let (Some(g), Some(rm)) = (grown, s.doc.room_mut(&rid)) {
            rm.outline = g;
        }
        if let Some(rm) = s.doc.room_mut(&rid) {
            rm.areas.push(Area {
                id: aid.clone(),
                name: format!("新区域 {}", count + 1),
                kind: "custom".into(),
                outline: Shape::rect(60.0, 60.0, 920.0, 540.0),
                room_shape: final_shape,
                zones: vec![Zone { id: zid.clone(), name: "整块区域".into(), kind: "custom".into(), cap: 20, tags: vec!["未切分".into()], note: String::new(), shape: Shape::rect(80.0, 80.0, 880.0, 520.0) }],
                notes: vec![],
                lines: vec![],
            });
        }
        s.active_area = aid;
        s.view_mode = ViewMode::Area;
        s.selected_zone = Some(zid);
        s.ensure_expanded();
    });
    fit_view();
    if grew {
        toast("房间轮廓已自动向下扩展 · 新区域可继续切分");
    } else if moved {
        toast("已自动避开相邻区域 · 用横切 / 竖切划分收纳格");
    } else {
        toast("新区域已创建 · 用横切 / 竖切划分第三级收纳格");
    }
}

fn add_rect_zone(x: f64, y: f64, w: f64, h: f64) {
    if w < 30.0 || h < 30.0 {
        toast("收纳格太小，请拖出更大的区域");
        return;
    }
    let desired = R::new(x, y, w, h);
    // 形状重绘：替换选中收纳格，仍受零重叠约束
    let rd = with(|s| s.redraw.clone());
    if let Some((kind, zid)) = rd {
        if kind == "zone" {
            let ok = zone_obstacles(Some(&zid)).map(|(obs, bx)| geom::inside_box(desired, bx) && !obs.iter().any(|o| geom::overlaps(desired, *o))).unwrap_or(false);
            if !ok {
                toast("新形状与其它收纳格重叠或超出区域，请重画（Esc 取消）");
                return;
            }
            apply_redraw_shape(&kind, &zid, Shape::rect(x, y, w, h));
            end_redraw("");
            return;
        }
    }
    // 压到恰好一个矩形格子时，改为把它切开——这才是自由切分的自然交互
    if with(|s| s.area().map(|a| geom::can_carve(desired, &a.zones).is_some()).unwrap_or(false)) {
        let (zid, zname) = (uid("z"), with(|s| format!("新收纳格 {}", s.area().map(|a| a.zones.len()).unwrap_or(0) + 1)));
        let zid2 = zid.clone();
        commit(move |s| {
            let mut n = 0;
            let prefix = zid2.clone();
            if let Some(a) = s.area_mut() {
                let _ = geom::carve_rect(desired, &mut a.zones, zid.clone(), zname.clone(), || {
                    n += 1;
                    format!("{}_{}", prefix, n)
                });
            }
            s.selected_zone = Some(zid);
        });
        toast("已在原格子内切出新收纳格 · 全程零重叠");
        return;
    }
    let found = zone_obstacles(None).and_then(|(obs, bx)| geom::free_rect(desired, &obs, bx, 60.0).map(|(r, sh)| (r, sh)));
    let ((r, shrunk)) = match found {
        Some(v) => v,
        None => {
            toast("该区域已无可用空间，请先切分或删除收纳格");
            return;
        }
    };
    let moved = shrunk || (r.x - x).abs() > 1.0 || (r.y - y).abs() > 1.0;
    let count = with(|s| s.area().map(|a| a.zones.len()).unwrap_or(0));
    let zid = uid("z");
    commit(move |s| {
        if let Some(a) = s.area_mut() {
            a.zones.push(Zone { id: zid.clone(), name: format!("新收纳格 {}", count + 1), kind: "custom".into(), cap: 8, tags: vec!["自定义".into()], note: String::new(), shape: Shape::rect(r.x, r.y, r.w, r.h) });
        }
        s.selected_zone = Some(zid);
    });
    if moved {
        toast("已自动避开相邻格子并放入空白区");
    } else {
        toast("已新建收纳格 · 可继续横切 / 竖切");
    }
}

fn reset_poly() {
    POLY.with(|p| p.borrow_mut().clear());
    DRAFT.with(|d| *d.borrow_mut() = None);
    sync_poly_btn();
    render_draft();
}

fn set_poly_draft(cursor: Option<Pt>) {
    let pts = POLY.with(|p| p.borrow().clone());
    DRAFT.with(|d| *d.borrow_mut() = Some(Draft::Poly { pts, cursor }));
    sync_poly_btn();
    render_draft();
}

fn finish_poly() {
    let mut pts = POLY.with(|p| p.borrow().clone());
    if pts.len() < 3 {
        toast("异形绘制至少需要 3 个顶点");
        return;
    }
    // 轮廓重绘：使用原始顶点替换，不平移、不避让，但校验零重叠
    let rd = with(|s| s.redraw.clone());
    if let Some((kind, id)) = rd {
        let bb2 = Shape::poly(pts.clone()).bbox();
        let ok = if kind == "room" {
            true
        } else if kind == "area" {
            with(|s| {
                let room = s.doc.rooms.iter().find(|rr| rr.areas.iter().any(|a| a.id == id))?;
                let obs: Vec<R> = room.areas.iter().filter(|a| a.id != id).map(|a| a.room_shape.bbox()).collect();
                Some(geom::inside_box(bb2, geom::outline_box(&room.outline)) && !obs.iter().any(|o| geom::overlaps(bb2, *o)))
            })
            .unwrap_or(false)
        } else {
            zone_obstacles(Some(&id)).map(|(obs, bx)| geom::inside_box(bb2, bx) && !obs.iter().any(|o| geom::overlaps(bb2, *o))).unwrap_or(false)
        };
        if !ok {
            toast("新轮廓与现有图形重叠或越界，请重画（Esc 取消）");
            reset_poly();
            return;
        }
        apply_redraw_shape(&kind, &id, Shape::poly(pts));
        reset_poly();
        end_redraw("");
        return;
    }
    let is_room = with(|s| s.view_mode == ViewMode::Room);
    let bb = Shape::poly(pts.clone()).bbox();
    // 越界或与已有图形重叠时，平移到最近的空白位置
    let target = with(|s| {
        let (obs, bx): (Vec<R>, R) = if is_room {
            let room = s.room()?;
            (room.areas.iter().map(|a| a.room_shape.bbox()).collect(), geom::outline_box(&room.outline))
        } else {
            let a = s.area()?;
            (a.zones.iter().map(|z| z.shape.bbox()).collect(), geom::outline_box(&a.outline))
        };
        let bad = !geom::inside_box(bb, bx) || obs.iter().any(|o| geom::overlaps(bb, *o));
        let min = if is_room { 90.0 } else { 60.0 };
        Some(if bad { geom::free_rect(bb, &obs, bx, min).map(|(r, _)| r) } else { Some(bb) })
    });
    let target = match target.flatten() {
        Some(t) => t,
        None => {
            toast("已无可用空间，请先删除或切分现有格子");
            reset_poly();
            return;
        }
    };
    let (dx, dy) = (target.x - bb.x, target.y - bb.y);
    let adjusted = dx.abs() > 0.5 || dy.abs() > 0.5;
    if adjusted {
        pts = pts.iter().map(|p| (p.0 + dx, p.1 + dy)).collect();
    }
    reset_poly();
    if is_room {
        add_area_from_shape(Shape::poly(pts));
    } else {
        let zid = uid("z");
        let zname = with(|s| format!("异形收纳格 {}", s.area().map(|a| a.zones.len()).unwrap_or(0) + 1));
        commit(move |s| {
            if let Some(a) = s.area_mut() {
                a.zones.push(Zone { id: zid.clone(), name: zname, kind: "custom".into(), cap: 8, tags: vec!["自定义".into()], note: String::new(), shape: Shape::poly(pts) });
            }
            s.selected_zone = Some(zid);
        });
        toast(if adjusted { "异形格已自动避让相邻格子" } else { "异形收纳格已创建 · 矩形格可继续横切 / 竖切" });
    }
    fit_view();
}

fn cut_zone(id: &str, at: Pt, dir: char) {
    if with(|s| s.layer("dividers").locked) {
        toast("分区隔板图层已锁定，请先解锁");
        return;
    }
    let prep = with(|s| {
        let z = s.zone(id)?;
        if z.shape.is_poly() {
            return None;
        }
        Some((z.clone(), s.doc.items_in(id).len()))
    });
    let (z, count) = match prep {
        Some(v) => v,
        None => {
            toast("异形收纳格暂不支持直线切分，请用矩形工具重新划分");
            return;
        }
    };
    let r = z.shape.bbox();
    let min = 46.0;
    let (mut p, mut q) = (z.clone(), z.clone());
    q.id = uid("z");
    if dir == 'h' {
        let yy = snapv(at.1).clamp(r.y + min, r.y + r.h - min);
        p.shape = Shape::rect(r.x, r.y, r.w, yy - r.y);
        q.shape = Shape::rect(r.x, yy, r.w, r.y + r.h - yy);
        p.name = format!("{} · 上", z.name);
        q.name = format!("{} · 下", z.name);
        p.cap = (count as u32).max(((z.cap as f64) * p.shape.bbox().h / r.h).round() as u32);
    } else {
        let xx = snapv(at.0).clamp(r.x + min, r.x + r.w - min);
        p.shape = Shape::rect(r.x, r.y, xx - r.x, r.h);
        q.shape = Shape::rect(xx, r.y, r.x + r.w - xx, r.h);
        p.name = format!("{} · 左", z.name);
        q.name = format!("{} · 右", z.name);
        p.cap = (count as u32).max(((z.cap as f64) * p.shape.bbox().w / r.w).round() as u32);
    }
    q.cap = 1u32.max(z.cap.saturating_sub(p.cap));
    let sel = p.id.clone();
    commit(move |s| {
        if let Some(a) = s.area_mut() {
            if let Some(i) = a.zones.iter().position(|x| x.id == sel) {
                a.zones.splice(i..=i, [p, q]);
            }
        }
        s.selected_zone = Some(sel);
    });
    toast(&format!("已{}为 2 个收纳格 · 可继续切分", if dir == 'h' { "横切" } else { "竖切" }));
}

fn add_note(p: Pt, text: String) {
    let (id, is_room) = (uid("n"), with(|s| s.view_mode == ViewMode::Room));
    commit(move |s| {
        let note = Note { id, x: p.0, y: p.1, text };
        if is_room {
            if let Some(r) = s.doc.room_mut(&s.active_space.clone()) {
                r.notes.push(note);
            }
        } else if let Some(a) = s.area_mut() {
            a.notes.push(note);
        }
    });
    toast("标注已添加");
}

fn delete_selected() {
    if with(|s| s.view_mode != ViewMode::Area || s.sel().is_none()) {
        return;
    }
    let id = with(|s| s.selected_zone.clone()).unwrap_or_default();
    commit(move |s| {
        for it in s.doc.items.iter_mut() {
            if it.zone.as_deref() == Some(id.as_str()) {
                it.zone = None;
                it.area = None;
                it.space = None;
            }
        }
        if let Some(a) = s.area_mut() {
            a.zones.retain(|z| z.id != id);
        }
        s.selected_zone = None;
    });
    toast("收纳格已删除，格内物品已移回托盘");
}

fn apply_template(tpl: &str) {
    if with(|s| s.view_mode == ViewMode::Room) {
        with_m(|s| s.view_mode = ViewMode::Area);
    }
    let tpl = tpl.to_string();
    let name = render::TPL.iter().find(|t| t.id == tpl).map(|t| t.name).unwrap_or("").to_string();
    commit(move |s| {
        let mut zones = render::tpl_zones(&tpl);
        let outline = s.area().map(|a| a.outline.clone()).unwrap_or_else(|| Shape::rect(60.0, 60.0, 920.0, 540.0));
        geom::normalize_zones(&mut zones, &outline);
        if let Some(a) = s.area_mut() {
            let aid = a.id.clone();
            a.zones = zones;
            a.notes.clear();
            a.lines.clear();
            s.selected_zone = a.zones.first().map(|z| z.id.clone());
            for it in s.doc.items.iter_mut() {
                if it.area.as_deref() == Some(aid.as_str()) {
                    it.zone = None;
                    it.area = None;
                    it.space = None;
                }
            }
        }
        s.armed = None;
    });
    close_tpl();
    fit_view();
    toast(&format!("「{}」已插入当前区域 · 可继续横切 / 竖切", name));
}

fn toggle_theme() {
    let dark = !with(|s| s.dark);
    set_theme(dark);
}
pub(crate) fn set_theme(dark: bool) {
    with_m(|s| s.dark = dark);
    ls_set("gejian.theme", if dark { "dark" } else { "light" });
    if let Some(d) = doc().document_element() {
        d.set_attribute("data-theme", if dark { "dark" } else { "light" }).ok();
    }
    if let Some(m) = q("meta[name=\"theme-color\"]") {
        m.set_attribute("content", if dark { "#14181e" } else { "#f3f6fa" }).ok();
    }
    el("themeToggle").set_inner_html(&render::icon(if dark { "sun" } else { "moon" }, 18));
    el("mTheme").set_inner_html(&render::icon(if dark { "sun" } else { "moon" }, 19));
    render_all();
    if cls_contains("tplModal", "show") {
        set_html("tplGrid", &with(|s| render::templates(s)));
    }
    toast(if dark { "已切换为深色 · 深炭黑 / 灰蓝" } else { "已切换为浅色 · 冷白 / 浅灰 / 低饱和靛蓝" });
}
pub(crate) fn reset_layout() {
    if let Ok(Some(ls)) = win().local_storage() {
        for k in ["gejian.leftW", "gejian.rightW", "gejian.trayH", "gejian.trayDock"] {
            let _ = ls.remove_item(k);
        }
    }
    if let Some(r) = doc().document_element() {
        for v in ["--left-w", "--right-w", "--tray-h"] {
            let _ = estyle(&r).remove_property(v);
        }
    }
    apply_layout();
    toast("已恢复默认布局");
}

fn set_tool(id: &str) {
    if id == "snap" {
        with_m(|s| s.snap = !s.snap);
        toast(if with(|s| s.snap) { "吸附已开启" } else { "吸附已关闭" });
        set_html("toolbar", &with(|s| render::toolbar(s)));
        return;
    }
    if id == "grid" {
        with_m(|s| s.grid = !s.grid);
        toast(if with(|s| s.grid) { "网格已显示" } else { "网格已隐藏" });
        render_scene();
        set_html("toolbar", &with(|s| render::toolbar(s)));
        return;
    }
    with_m(|s| s.tool = id.to_string());
    reset_poly();
    el("plan").class_list().toggle_with_force("drawing", id != "select").ok();
    if id == "select" {
        set_hidden("canvasTip", true);
    } else if let Some(t) = render::tool_of(id) {
        set_hidden("canvasTip", false);
        let hint = if with(|s| s.view_mode == ViewMode::Room) { t.room_hint } else { t.hint };
        set_html("canvasTip", &format!(r#"<b style="color:var(--accent-2);font-weight:600">{}</b> · {}"#, t.label, hint));
    }
    set_html("toolbar", &with(|s| render::toolbar(s)));
    let (c, t, h) = with(|s| render::corner(s));
    set_text("cornerCount", &c);
    set_text("cornerTool", &t);
    set_text("cornerHint", &h);
}

fn add_tag() {
    let v = q("#propBody [data-field=\"tag\"]").map(|i| value_of(&i)).unwrap_or_default().trim().to_string();
    if v.is_empty() {
        return;
    }
    if with(|s| s.sel().map(|z| z.tags.contains(&v)).unwrap_or(true)) {
        toast("该标签已存在");
        return;
    }
    commit(move |s| {
        if let Some(z) = s.sel_zone_mut() {
            z.tags.push(v);
        }
    });
}

fn render_search() {
    let qv = q("#searchInput").map(|i| value_of(&i)).unwrap_or_default();
    if qv.trim().is_empty() {
        set_hidden("searchResults", true);
        return;
    }
    let hits = with(|s| render::search(s, &qv));
    set_html("searchResults", &with(|s| render::search_html(s, &hits, &qv)));
    SEARCH.with(|s| *s.borrow_mut() = hits);
    set_hidden("searchResults", false);
}

fn goto_hit(i: usize) {
    let hit = match SEARCH.with(|s| s.borrow().get(i).cloned()) {
        Some(h) => h,
        None => return,
    };
    set_hidden("searchResults", true);
    if let Some(h) = el("searchInput").dyn_ref::<HtmlElement>() {
        h.blur();
    }
    match hit.kind {
        "room" => {
            switch_room(&hit.room, ViewMode::Room);
            close_drawers();
            toast(&format!("已定位到房间「{}」", hit.label));
        }
        "item" if hit.zone.is_none() => {
            with_m(|s| s.armed = hit.item.clone());
            render_tray();
            close_drawers();
            toast(&format!("「{}」还在待收纳托盘 · 已选中，进入区域后点击收纳格放置", hit.label));
        }
        _ => {
            let (area, zid) = (hit.area.clone(), hit.zone.clone());
            with_m(|s| {
                s.active_space = hit.room.clone();
                s.active_area = area.or_else(|| s.doc.room(&hit.room).and_then(|r| r.areas.first()).map(|a| a.id.clone())).unwrap_or_default();
                s.view_mode = ViewMode::Area;
                s.ensure_expanded();
            });
            close_drawers();
            match zid {
                Some(z) => {
                    focus_zone(&z);
                    toast(&format!("已定位到「{}」", hit.label));
                }
                None => {
                    render_all();
                    fit_view();
                    toast(&format!("已进入区域「{}」", hit.label));
                }
            }
        }
    }
}

/* ------------------------------------------------------------------ 画布手势 */
fn clear_drop_targets() {
    if let Ok(list) = doc().query_selector_all("#scene .drop-target") {
        for i in 0..list.length() {
            if let Some(e) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                e.class_list().remove_1("drop-target").ok();
            }
        }
    }
}

fn begin_rect(w: Pt) {
    let p = (snapv(w.0), snapv(w.1));
    G.with(|g| *g.borrow_mut() = Some(Gesture::Rect));
    DRAFT.with(|d| *d.borrow_mut() = Some(Draft::Rect { r: R::new(p.0, p.1, 0.0, 0.0), invalid: false, origin: p }));
    render_draft();
}

fn begin_line(w: Pt) {
    G.with(|g| *g.borrow_mut() = Some(Gesture::Line { pts: vec![w] }));
    DRAFT.with(|d| *d.borrow_mut() = Some(Draft::Line { pts: vec![w] }));
    render_draft();
}

fn plan_down(e: Event) {
    let pe = e.unchecked_ref::<PointerEvent>();
    if pe.pointer_type() == "mouse" && pe.button() != 0 {
        return;
    }
    close_menus();
    set_hidden("inlineEditor", true);
    let w = to_world(pe.client_x() as f64, pe.client_y() as f64);
    let (is_room, tool) = with(|s| (s.view_mode == ViewMode::Room, s.tool.clone()));
    let t = target(&e);
    let zid = closest(&t, "[data-zone]").and_then(|x| attr(&x, "data-zone"));
    let aid = closest(&t, "[data-area]").and_then(|x| attr(&x, "data-area"));
    let capture = |pe: &PointerEvent| el("plan").set_pointer_capture(pe.pointer_id()).ok();

    // 右下角尺寸手柄
    if closest(&t, "[data-handle]").is_some() && !is_room && tool == "select" && !layer_blocked("dividers") {
        if let Some((id, b)) = with(|s| s.sel().map(|z| (z.id.clone(), z.shape.bbox()))) {
            G.with(|g| *g.borrow_mut() = Some(Gesture::Resize { id, start: w, orig: (b.w, b.h), moved: false }));
            capture(pe);
            return;
        }
    }

    if is_room {
        match tool.as_str() {
            "select" => {
                if let Some(a) = aid {
                    enter_area(&a);
                    return;
                }
                let (vx, vy) = with(|s| (s.view.x, s.view.y));
                G.with(|g| *g.borrow_mut() = Some(Gesture::Pan { cx: pe.client_x() as f64, cy: pe.client_y() as f64, vx, vy }));
                cls_add("plan", "panning");
                capture(pe);
            }
            "hcut" | "vcut" => toast("切分作用于第三级收纳格，请先点击区域进入"),
            "note" => {
                if !layer_blocked("notes") {
                    open_inline(pe.client_x() as f64, pe.client_y() as f64, w);
                }
            }
            "poly" | "rect" | "line" => {
                if !layer_blocked("dividers") {
                    match tool.as_str() {
                        "poly" => {
                            POLY.with(|p| p.borrow_mut().push((snapv(w.0), snapv(w.1))));
                            set_poly_draft(None);
                        }
                        "rect" => {
                            begin_rect(w);
                            capture(pe);
                        }
                        _ => {
                            begin_line(w);
                            capture(pe);
                        }
                    }
                }
            }
            _ => {}
        }
        return;
    }

    match tool.as_str() {
        "select" => {
            let armed = with(|s| s.armed.clone());
            if let (Some(a), Some(z)) = (armed, &zid) {
                place_item(&a, z);
                return;
            }
            if let Some(z) = zid {
                with_m(|s| s.selected_zone = Some(z.clone()));
                render_all();
                let orig = with(|s| s.zone(&z).map(|z| z.shape.bbox())).map(|b| (b.x, b.y)).unwrap_or((0.0, 0.0));
                G.with(|g| *g.borrow_mut() = Some(Gesture::Move { id: z, start: w, orig, moved: false, blocked: false }));
            } else {
                with_m(|s| s.selected_zone = None);
                render_all();
                let (vx, vy) = with(|s| (s.view.x, s.view.y));
                G.with(|g| *g.borrow_mut() = Some(Gesture::Pan { cx: pe.client_x() as f64, cy: pe.client_y() as f64, vx, vy }));
                cls_add("plan", "panning");
            }
            capture(pe);
        }
        "poly" => {
            if !layer_blocked("dividers") {
                POLY.with(|p| p.borrow_mut().push((snapv(w.0), snapv(w.1))));
                set_poly_draft(None);
            }
        }
        "note" => {
            if !layer_blocked("notes") {
                open_inline(pe.client_x() as f64, pe.client_y() as f64, w);
            }
        }
        "hcut" | "vcut" => match zid {
            Some(z) => cut_zone(&z, w, if tool == "hcut" { 'h' } else { 'v' }),
            None => toast("请点击一个矩形收纳格进行切分"),
        },
        "rect" | "line" => {
            if !layer_blocked("dividers") {
                if tool == "rect" {
                    begin_rect(w);
                } else {
                    begin_line(w);
                }
                capture(pe);
            }
        }
        _ => {}
    }
}

/// 把格子平移到 (x, y)（仅矩形格）
fn move_zone_to(id: &str, x: f64, y: f64) {
    with_m(|s| {
        if let Some(z) = s.area_mut().and_then(|a| a.zones.iter_mut().find(|z| z.id == id)) {
            if let Shape::Rect { x: zx, y: zy, .. } = &mut z.shape {
                *zx = x;
                *zy = y;
            }
        }
    });
}

fn plan_move(e: Event) {
    let pe = e.unchecked_ref::<PointerEvent>();
    let w = to_world(pe.client_x() as f64, pe.client_y() as f64);
    // 先把手势所需的信息拷贝出来，避免在借用期间调用会再次借用的函数
    let g = match G.with(|g| g.borrow().clone()) {
        Some(g) => g,
        None => return,
    };
    match g {
        Gesture::Move { id, start, orig, moved, .. } => {
            let (dx, dy) = (w.0 - start.0, w.1 - start.1);
            let was_moved = moved;
            if !moved && (dx.abs() + dy.abs()) <= 5.0 {
                return;
            }
            if !was_moved {
                if layer_blocked("dividers") {
                    G.with(|g| *g.borrow_mut() = None);
                    return;
                }
                push_history();
            }
            let res = zone_obstacles(Some(&id)).and_then(|(obs, bx)| {
                let cur = with(|s| s.zone(&id).map(|z| z.shape.bbox()))?;
                Some(geom::slide_move(cur, &obs, snapv(orig.0 + dx), snapv(orig.1 + dy), bx))
            });
            if let Some((x, y, blocked)) = res {
                move_zone_to(&id, x, y);
                G.with(|g| {
                    if let Some(Gesture::Move { moved: m, blocked: b, .. }) = g.borrow_mut().as_mut() {
                        *m = true;
                        *b = blocked;
                    }
                });
                render_scene();
            }
        }
        Gesture::Resize { id, start, orig, moved } => {
            let (dx, dy) = (w.0 - start.0, w.1 - start.1);
            if !moved && (dx.abs() + dy.abs()) <= 4.0 {
                return;
            }
            if !moved {
                push_history();
                G.with(|g| {
                    if let Some(Gesture::Resize { moved: m, .. }) = g.borrow_mut().as_mut() {
                        *m = true;
                    }
                });
            }
            let res = zone_obstacles(Some(&id)).and_then(|(obs, bx)| {
                let cur = with(|s| s.zone(&id).map(|z| z.shape.bbox()))?;
                Some(geom::resize_limit(cur, &obs, orig.0 + dx, orig.1 + dy, bx))
            });
            if let Some((nw, nh)) = res {
                with_m(|s| {
                    let (mut a, mut b) = (nw, nh);
                    if s.snap {
                        a = (a / 20.0).round() * 20.0;
                        b = (b / 20.0).round() * 20.0;
                    }
                    if let Some(z) = s.area_mut().and_then(|a| a.zones.iter_mut().find(|z| z.id == id)) {
                        if let Shape::Rect { w, h, .. } = &mut z.shape {
                            *w = 60.0f64.max(a.min(nw));
                            *h = 60.0f64.max(b.min(nh));
                        }
                    }
                });
                render_scene();
            }
        }
        Gesture::Pan { cx, cy, vx, vy } => {
            // 屏幕位移 → 世界位移
            let (sx, sy) = match screen_ctm() {
                Some((a, _, _, d, _, _)) if a.abs() > 1e-9 && d.abs() > 1e-9 => (1.0 / a, 1.0 / d),
                _ => return,
            };
            with_m(|s| {
                s.view.x = vx - (pe.client_x() as f64 - cx) * sx;
                s.view.y = vy - (pe.client_y() as f64 - cy) * sy;
            });
            apply_view();
        }
        Gesture::Rect => {
            let (bx, by) = match DRAFT.with(|d| match d.borrow().as_ref() {
                Some(Draft::Rect { origin, .. }) => Some(*origin),
                _ => None,
            }) {
                Some(o) => o,
                None => return,
            };
            let nr = R::new(bx.min(snapv(w.0)), by.min(snapv(w.1)), (snapv(w.0) - bx).abs(), (snapv(w.1) - by).abs());
            let invalid = with(|s| {
                if s.view_mode == ViewMode::Room {
                    let room = s.room()?;
                    let obs: Vec<R> = room.areas.iter().map(|a| a.room_shape.bbox()).collect();
                    Some(!geom::inside_box(nr, geom::outline_box(&room.outline)) || obs.iter().any(|o| geom::overlaps(nr, *o)))
                } else {
                    let a = s.area()?;
                    let obs: Vec<R> = a.zones.iter().map(|z| z.shape.bbox()).collect();
                    Some(!geom::inside_box(nr, geom::outline_box(&a.outline)) || obs.iter().any(|o| geom::overlaps(nr, *o)))
                }
            })
            .unwrap_or(true);
            DRAFT.with(|d| *d.borrow_mut() = Some(Draft::Rect { r: nr, invalid, origin: (bx, by) }));
            render_draft();
        }
        Gesture::Line { mut pts } => {
            if let Some(l) = pts.last().copied() {
                if (w.0 - l.0).abs() + (w.1 - l.1).abs() > 5.0 {
                    pts.push(w);
                    G.with(|g| *g.borrow_mut() = Some(Gesture::Line { pts: pts.clone() }));
                    DRAFT.with(|d| *d.borrow_mut() = Some(Draft::Line { pts }));
                    render_draft();
                }
            }
        }
        Gesture::DragItem { .. } => {}
    }
}

/// 没有手势时：异形预览线、横竖切参考线
fn plan_hover(e: Event) {
    let pe = e.unchecked_ref::<PointerEvent>();
    let tool = with(|s| s.tool.clone());
    if tool == "poly" && POLY.with(|p| !p.borrow().is_empty()) {
        set_poly_draft(Some(to_world(pe.client_x() as f64, pe.client_y() as f64)));
        return;
    }
    if with(|s| s.view_mode == ViewMode::Area) && (tool == "hcut" || tool == "vcut") {
        clear_drop_targets();
        let hit = closest(&target(&e), "[data-zone]").and_then(|x| attr(&x, "data-zone")).and_then(|z| with(|s| s.zone(&z).filter(|z| !z.shape.is_poly()).map(|z| (z.id.clone(), z.shape.bbox()))));
        match hit {
            Some((id, r)) => {
                let at = to_world(pe.client_x() as f64, pe.client_y() as f64);
                DRAFT.with(|d| *d.borrow_mut() = Some(Draft::Guide { r, dir: if tool == "hcut" { 'h' } else { 'v' }, at: if tool == "hcut" { at.1 } else { at.0 } }));
                if let Some(g) = q(&format!("#scene [data-zone=\"{}\"]", id)) {
                    g.class_list().add_1("drop-target").ok();
                }
            }
            None => DRAFT.with(|d| *d.borrow_mut() = None),
        }
        render_draft();
    }
}

fn end_gesture() {
    let g = match G.with(|g| g.borrow_mut().take()) {
        Some(g) => g,
        None => return,
    };
    cls_remove("plan", "panning");
    match g {
        Gesture::Rect => {
            let r = DRAFT.with(|d| d.borrow().as_ref().and_then(|x| match x {
                Draft::Rect { r, .. } => Some(*r),
                _ => None,
            }));
            DRAFT.with(|d| *d.borrow_mut() = None);
            render_draft();
            if let Some(r) = r {
                if with(|s| s.view_mode == ViewMode::Room) {
                    add_area_from_shape(Shape::rect(r.x, r.y, r.w, r.h));
                } else {
                    add_rect_zone(r.x, r.y, r.w, r.h);
                }
            }
        }
        Gesture::Line { pts } => {
            DRAFT.with(|d| *d.borrow_mut() = None);
            render_draft();
            if pts.len() > 1 {
                let (id, is_room) = (uid("ln"), with(|s| s.view_mode == ViewMode::Room));
                commit(move |s| {
                    let line = Line { id, pts };
                    if is_room {
                        if let Some(r) = s.doc.room_mut(&s.active_space.clone()) {
                            r.lines.push(line);
                        }
                    } else if let Some(a) = s.area_mut() {
                        a.lines.push(line);
                    }
                });
            }
        }
        Gesture::Move { moved, blocked, .. } => {
            if moved {
                render_all();
                schedule_save();
                if blocked {
                    toast("已贴边停靠 · 收纳格不会互相重叠");
                }
            }
        }
        Gesture::Resize { moved, .. } => {
            if moved {
                render_all();
                schedule_save();
            }
        }
        Gesture::DragItem { id, moved, ghost, hover, .. } => {
            if let Some(g) = ghost {
                g.remove();
            }
            if let Some(h) = hover {
                h.class_list().remove_1("drop-target").ok();
            }
            let last = DRAG_LAST.with(|d| d.borrow_mut().take());
            if moved {
                match last {
                    Some(z) => place_item(&id, &z),
                    None => toast("松开的位置没有收纳格 · 也可点选物品后点击收纳格"),
                }
            } else {
                set_armed(&id);
            }
        }
        _ => {}
    }
}

/* ------------------------------------------------------------------ 行内标注 */
fn open_inline(cx: f64, cy: f64, w: Pt) {
    let wrap = el("canvasWrap").get_bounding_client_rect();
    INLINE.with(|i| *i.borrow_mut() = Some(w));
    set_hidden("inlineEditor", false);
    let left = (cx - wrap.left() + 8.0).clamp(8.0, (wrap.width() - 240.0).max(8.0));
    let top = (cy - wrap.top() + 8.0).clamp(8.0, (wrap.height() - 56.0).max(8.0));
    estyle(&el("inlineEditor")).set_property("left", &format!("{}px", left)).ok();
    estyle(&el("inlineEditor")).set_property("top", &format!("{}px", top)).ok();
    if let Some(i) = el("inlineInput").dyn_ref::<HtmlInputElement>() {
        i.set_value("");
        i.focus();
    }
}

fn confirm_inline() {
    let v = q("#inlineInput").map(|i| value_of(&i)).unwrap_or_default();
    let pt = INLINE.with(|i| i.borrow_mut().take());
    set_hidden("inlineEditor", true);
    if !v.trim().is_empty() {
        if let Some(p) = pt {
            add_note(p, v.trim().to_string());
        }
    }
}

/* ------------------------------------------------------------------ 托盘拖拽 */
fn tray_drag_move(cx: f64, cy: f64) -> bool {
    let (id, x0, y0, moved) = match G.with(|g| match g.borrow().as_ref() {
        Some(Gesture::DragItem { id, x, y, moved, .. }) => Some((id.clone(), *x, *y, *moved)),
        _ => None,
    }) {
        Some(v) => v,
        None => return false,
    };
    let dist = ((cx - x0).powi(2) + (cy - y0).powi(2)).sqrt();
    if !moved && dist > 7.0 {
        let ghost = doc().create_element("div").ok();
        if let Some(g) = &ghost {
            g.set_class_name("drag-ghost");
            let name = with(|s| s.doc.item(&id).map(|i| i.name.clone())).unwrap_or_default();
            g.set_inner_html(&format!("{} {}", render::icon("box", 15), esc(&name)));
            if let Some(b) = doc().body() {
                let _ = b.append_child(g);
            }
        }
        G.with(|g| {
            if let Some(Gesture::DragItem { moved: m, ghost: gh, .. }) = g.borrow_mut().as_mut() {
                *m = true;
                *gh = ghost;
            }
        });
    }
    if !moved && dist <= 7.0 {
        return false;
    }
    let (ghost, hover) = G.with(|g| match g.borrow().as_ref() {
        Some(Gesture::DragItem { ghost, hover, .. }) => (ghost.clone(), hover.clone()),
        _ => (None, None),
    });
    if let Some(g) = &ghost {
        estyle(g).set_property("left", &format!("{}px", cx)).ok();
        estyle(g).set_property("top", &format!("{}px", cy)).ok();
    }
    let under = doc().element_from_point(cx as f32, cy as f32).and_then(|u| u.closest("[data-zone]").ok().flatten());
    let changed = match (&hover, &under) {
        (None, None) => false,
        (Some(a), Some(b)) => !same_el(a, b),
        _ => true,
    };
    if changed {
        if let Some(h) = &hover {
            h.class_list().remove_1("drop-target").ok();
        }
        if let Some(z) = &under {
            z.class_list().add_1("drop-target").ok();
        }
        G.with(|g| {
            if let Some(Gesture::DragItem { hover, .. }) = g.borrow_mut().as_mut() {
                *hover = under.clone();
            }
        });
    }
    DRAG_LAST.with(|d| *d.borrow_mut() = under.as_ref().and_then(|z| attr(z, "data-zone")));
    true
}

/* ------------------------------------------------------------------ 绑定 */
fn bind() {
    hydrate_icons();
    el("themeToggle").set_inner_html(&render::icon("moon", 18));
    el("mTheme").set_inner_html(&render::icon("moon", 19));
    el("mMore").set_inner_html(&render::icon("more", 19));
    el("undoBtn").set_inner_html(&render::icon("undo", 18));
    el("redoBtn").set_inner_html(&render::icon("redo", 18));
    el("zoomIn").set_inner_html(&render::icon("zoomIn", 16));
    el("zoomOut").set_inner_html(&render::icon("zoomOut", 16));
    el("mZoomIn").set_inner_html(&render::icon("zoomIn", 18));
    el("mZoomOut").set_inner_html(&render::icon("zoomOut", 18));
    el("tplClose").set_inner_html(&render::icon("x", 18));
    el("itemClose").set_inner_html(&render::icon("x", 18));

    let mut menu = String::new();
    for (k, ico, label, tail) in [("svg", "image", "平面图 SVG", "矢量"), ("png", "download", "平面图 PNG", "2× 位图"), ("json", "braces", "三级数据 JSON", "含照片")] {
        menu.push_str(&format!(r#"<button class="dd-item" data-export="{}">{}<span>{}</span><span>{}</span></button>"#, k, render::icon(ico, 16), label, tail));
    }
    set_html("exportMenu", &menu);
    let mut mm = String::new();
    for (k, ico, label) in [("undo", "undo", "撤销"), ("redo", "redo", "重做"), ("tpl", "grid", "模板库"), ("settings", "edit", "设置中心")] {
        mm.push_str(&format!(r#"<button class="dd-item" data-m="{}">{}<span>{}</span></button>"#, k, render::icon(ico, 16), label));
    }
    mm.push_str("<div style=\"height:1px;background:var(--line);margin:5px 2px\"></div>");
    for (k, ico, label) in [("svg", "image", "导出 SVG"), ("png", "download", "导出 PNG"), ("json", "braces", "导出 JSON")] {
        mm.push_str(&format!(r#"<button class="dd-item" data-m="{}">{}<span>{}</span></button>"#, k, render::icon(ico, 16), label));
    }
    set_html("mobileMoreMenu", &mm);

    if let Ok(list) = doc().query_selector_all(".drawer-close") {
        for i in 0..list.length() {
            if let Some(b) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                b.set_inner_html(&render::icon("x", 18));
                on_ev(&b, "click", |_| close_drawers());
            }
        }
    }
    if let Ok(list) = doc().query_selector_all(".mobile-nav button") {
        for i in 0..list.length() {
            if let Some(b) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let which = attr(&b, "data-drawer").unwrap_or_default();
                on_ev(&b, "click", move |_| open_drawer(&which));
            }
        }
    }

    on_id("themeToggle", "click", toggle_theme);
    on_id("mTheme", "click", toggle_theme);
    on_id("undoBtn", "click", undo);
    on_id("redoBtn", "click", redo);
    on_id("tplBtn", "click", open_tpl);
    on_id("tplClose", "click", close_tpl);
    on_id("tplScrim", "click", close_tpl);
    on_id("itemClose", "click", close_item);
    on_id("itemScrim", "click", close_item);
    on_id("drawerScrim", "click", close_drawers);
    on_id("armedCancel", "click", || {
        with_m(|s| s.armed = None);
        render_tray();
    });
    on_id("inlineOk", "click", confirm_inline);
    on_ev(&el("inlineInput"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" {
            confirm_inline();
        }
    });
    on_ev(&el("tplGrid"), "click", |e| {
        if let Some(c) = closest(&target(&e), "[data-tpl]").and_then(|x| attr(&x, "data-tpl")) {
            apply_template(&c);
        }
    });
    on_id("exportBtn", "click", || {
        set_hidden("mobileMoreMenu", true);
        set_hidden("searchResults", true);
        set_hidden("exportMenu", !is_hidden("exportMenu"));
    });
    on_id("mMore", "click", || {
        set_hidden("exportMenu", true);
        set_hidden("searchResults", true);
        set_hidden("mobileMoreMenu", !is_hidden("mobileMoreMenu"));
    });
    on_ev(doc().as_ref(), "click", |e| {
        let t = target(&e);
        if let Some(id) = closest(&t, "[data-item-info]").and_then(|x| attr(&x, "data-item-info")) {
            open_item(&id);
            return;
        }
        if let Some(id) = closest(&t, "[data-goto-area]").and_then(|x| attr(&x, "data-goto-area")) {
            set_hidden("areaMenu", true);
            enter_area(&id);
            return;
        }
        if let Some(k) = closest(&t, "[data-export]").and_then(|x| attr(&x, "data-export")) {
            do_export(&k);
            return;
        }
        if let Some(k) = closest(&t, "[data-m]").and_then(|x| attr(&x, "data-m")) {
            set_hidden("mobileMoreMenu", true);
            match k.as_str() {
                "undo" => undo(),
                "redo" => redo(),
                "tpl" => open_tpl(),
                "settings" => v2::open_settings(),
                _ => do_export(&k),
            }
            return;
        }
        let inside = |sel: &str| closest(&t, sel).is_some();
        if !inside("#exportMenu") && !inside("#exportBtn") && !inside("#mobileMoreMenu") && !inside("#mMore") {
            set_hidden("exportMenu", true);
            set_hidden("mobileMoreMenu", true);
        }
        if !inside(".search-wrap") {
            set_hidden("searchResults", true);
        }
        if !inside("#areaMenu") && !inside("[data-crumb-area]") {
            set_hidden("areaMenu", true);
        }
        if !inside("#rowMenu") && !inside(".tree-more") {
            set_hidden("rowMenu", true);
        }
    });
    on_ev(&el("toolbar"), "click", |e| {
        if let Some(b) = closest(&target(&e), "[data-tool]").and_then(|x| attr(&x, "data-tool")) {
            set_tool(&b);
        }
    });
    on_id("zoomIn", "click", || zoom_center(1.2));
    on_id("zoomOut", "click", || zoom_center(1.0 / 1.2));
    on_id("mZoomIn", "click", || zoom_center(1.2));
    on_id("mZoomOut", "click", || zoom_center(1.0 / 1.2));
    for id in ["fitBtn", "mFit"] {
        on_id(id, "click", || {
            fit_view();
            toast("已适应轮廓宽度");
        });
    }
    on_id("backRoomBtn", "click", || {
        go_room();
        toast("已回到房间概览 · 点击区域进入切分");
    });
    on_id("detailBtn", "click", || open_drawer(if cls_contains("rightPanel", "open") { "canvas" } else { "right" }));
    on_ev(&el("crumb"), "click", |e| {
        let t = target(&e);
        if closest(&t, "[data-crumb-room]").is_some() {
            go_room();
            return;
        }
        if let Some(b) = closest(&t, "[data-crumb-area]") {
            let id = attr(&b, "data-crumb-area").unwrap_or_default();
            let menu = el("areaMenu");
            if !is_hidden("areaMenu") && attr(&menu, "data-for").as_deref() == Some(id.as_str()) {
                set_hidden("areaMenu", true);
                return;
            }
            set_html("areaMenu", &with(|s| render::area_menu(s)));
            menu.set_attribute("data-for", &id).ok();
            let r = b.get_bounding_client_rect();
            let left = r.left().clamp(8.0, (inner_w() - 200.0).max(8.0));
            estyle(&menu).set_property("left", &format!("{}px", left)).ok();
            estyle(&menu).set_property("top", &format!("{}px", r.bottom() + 6.0)).ok();
            set_hidden("areaMenu", false);
        }
    });
    on_ev(&el("itemBody"), "change", |e| {
        let f = closest(&target(&e), "[data-item-field]").map(|x| (attr(&x, "data-item-field").unwrap_or_default(), value_of(&x)));
        let id = PHOTO_TARGET.with(|p| p.borrow().clone());
        if let (Some((f, v)), Some(id)) = (f, id) {
            let changed = with(|s| match (f.as_str(), s.doc.item(&id)) {
                ("name", Some(it)) => !v.trim().is_empty() && v.trim() != it.name,
                ("cat", Some(it)) => !v.trim().is_empty() && v.trim() != it.cat,
                ("note", Some(it)) => v != it.note,
                _ => false,
            });
            if changed {
                commit(move |s| {
                    if let Some(it) = s.doc.item_mut(&id) {
                        if f == "name" {
                            it.name = v.trim().to_string();
                        } else if f == "cat" {
                            it.cat = v.trim().to_string();
                        } else {
                            it.note = v;
                        }
                    }
                });
                render_item_modal();
            }
        }
    });
    on_ev(&el("itemBody"), "click", |e| {
        let t = target(&e);
        let id = PHOTO_TARGET.with(|p| p.borrow().clone());
        if let Some(x) = closest(&t, "[data-photo]") {
            match (id, attr(&x, "data-photo").as_deref()) {
                (Some(_), Some("upload")) => {
                    if let Some(i) = el("photoInput").dyn_ref::<HtmlInputElement>() {
                        i.click();
                    }
                }
                (Some(id), _) => delete_photo(id),
                _ => {}
            }
            return;
        }
        if let Some(x) = closest(&t, "[data-item-switch]") {
            PHOTO_TARGET.with(|p| *p.borrow_mut() = attr(&x, "data-item-switch"));
            render_item_modal();
            return;
        }
        if let Some(act) = closest(&t, "[data-item-act]").and_then(|x| attr(&x, "data-item-act")) {
            if let Some(id) = id {
                if act == "delete" {
                    let name = with(|s| s.doc.item(&id).map(|i| i.name.clone())).unwrap_or_default();
                    let iid = id.clone();
                    ask_confirm(format!("永久删除「{}」？物品记录可用撤销找回，但照片文件会从 NAS 删除。", name), move || delete_item_permanent(&iid));
                    return;
                }
                if with(|s| s.doc.item(&id).map(|i| i.zone.is_some()).unwrap_or(false)) {
                    remove_item(&id);
                    render_item_modal();
                } else {
                    set_armed(&id);
                    close_item();
                    toast("已选中物品 · 点击画布中的收纳格放置");
                }
            }
        }
    });
    on_ev(&el("mobileSelBar"), "click", |e| {
        match closest(&target(&e), "[data-mb]").and_then(|x| attr(&x, "data-mb")).as_deref() {
            Some("detail") => open_drawer("right"),
            Some("photo") => {
                let first = with(|s| s.sel().and_then(|z| s.doc.items_in(&z.id).first().map(|i| i.id.clone())));
                match first {
                    Some(id) => {
                        v2::set_insp("item", &id);
                        set_photo_target(Some(id));
                        render_all();
                        if let Some(i) = el("photoInput").dyn_ref::<HtmlInputElement>() { i.click(); }
                    }
                    None => toast("该收纳格暂无物品 · 先从底部托盘放入"),
                }
            }
            Some(_) => {
                let first = with(|s| s.sel().and_then(|z| s.doc.items_in(&z.id).first().map(|i| i.id.clone())));
                match first {
                    Some(id) => open_item(&id),
                    None => toast("该收纳格暂无物品 · 先从底部托盘放入"),
                }
            }
            None => {}
        }
    });
    on_ev(&el("photoInput"), "change", |_| {
        let file = el("photoInput").dyn_ref::<HtmlInputElement>().and_then(|i| i.files()).and_then(|f| f.item(0));
        if let Some(i) = el("photoInput").dyn_ref::<HtmlInputElement>() {
            i.set_value("");
        }
        let id = PHOTO_TARGET.with(|p| p.borrow().clone()).or_else(|| {
            with(|s| s.insp.as_ref().filter(|(k, _)| k == "item").map(|(_, i)| i.clone()))
        });
        match (file, id) {
            (Some(file), Some(id)) => {
                let id = Rc::new(id);
                read_file(file, Rc::new(move |bytes, mime| {
                    let id = id.clone();
                    compress(bytes, mime, Rc::new(move |b, m| upload_photo((*id).clone(), b, m)));
                }));
            }
            (None, _) => {}
            (_, None) => toast("请先选中一个物品，再上传照片"),
        }
    });
    on_ev(&el("spaceTree"), "keydown", |e| {
        if let Some(i) = closest(&target(&e), "[data-rename]") {
            let ke = e.unchecked_ref::<KeyboardEvent>();
            if ke.key() == "Enter" {
                e.prevent_default();
                commit_rename(value_of(&i));
            } else if ke.key() == "Escape" {
                e.prevent_default();
                with_m(|s| s.rename = None);
                render_tree();
            }
        }
    });
    on_ev(&el("spaceTree"), "focusout", |e| {
        if let Some(i) = closest(&target(&e), "[data-rename]") {
            let v = value_of(&i);
            later(0, move || commit_rename(v));
        }
    });
    on_ev(&el("spaceTree"), "click", |e| {
        let t = target(&e);
        // 重命名输入框内部点击不触发导航
        if closest(&t, ".tree-rename").is_some() {
            return;
        }
        // 批量勾选框
        if let Some(cb) = closest(&t, "[data-act=\"batch\"]") {
            let k = attr(&cb, "data-kind").unwrap_or_default();
            let id = attr(&cb, "data-id").unwrap_or_default();
            toggle_batch_sel(&k, &id);
            return;
        }
        // 行「⋯」菜单
        if let Some(m) = closest(&t, "[data-act=\"row-menu\"]") {
            let k = attr(&m, "data-kind").unwrap_or_default();
            let id = attr(&m, "data-id").unwrap_or_default();
            let r = m.get_bounding_client_rect();
            open_row_menu(&k, &id, r.left(), r.bottom());
            return;
        }
        // 批量模式：行点击 = 勾选
        if with(|s| s.batch) {
            let hit = closest(&t, "[data-zone]").map(|x| ("zone", attr(&x, "data-zone").unwrap_or_default()))
                .or_else(|| closest(&t, "[data-area]").map(|x| ("area", attr(&x, "data-area").unwrap_or_default())))
                .or_else(|| closest(&t, "[data-room]").map(|x| ("room", attr(&x, "data-room").unwrap_or_default())));
            if let Some((k, id)) = hit {
                toggle_batch_sel(&k, &id);
            }
            return;
        }
        if let Some(c) = closest(&t, "[data-caret]").and_then(|x| attr(&x, "data-caret")) {
            let mut it = c.splitn(2, ':');
            let (kind, id) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
            with_m(|s| {
                let map = if kind == "room" { &mut s.expanded_rooms } else { &mut s.expanded_areas };
                let v = map.get(&id).copied().unwrap_or(false);
                map.insert(id, !v);
            });
            render_tree();
            return;
        }
        if let Some(b) = closest(&t, "[data-zone]") {
            let (zid, aid, rid) = (attr(&b, "data-zone"), attr(&b, "data-area"), attr(&b, "data-room"));
            with_m(|s| {
                s.active_space = rid.unwrap_or_else(|| s.active_space.clone());
                s.active_area = aid.unwrap_or_else(|| s.active_area.clone());
                s.view_mode = ViewMode::Area;
                s.ensure_expanded();
            });
            close_drawers();
            if let Some(z) = zid {
                focus_zone(&z);
            }
            return;
        }
        if let Some(b) = closest(&t, "[data-area]") {
            if let Some(r) = attr(&b, "data-room") {
                with_m(|s| {
                    s.active_space = r;
                    s.ensure_expanded();
                });
            }
            close_drawers();
            if let Some(a) = attr(&b, "data-area") {
                enter_area(&a);
            }
            return;
        }
        if let Some(r) = closest(&t, "[data-room]").and_then(|x| attr(&x, "data-room")) {
            close_drawers();
            switch_room(&r, ViewMode::Room);
        }
    });
    // 新建房间 / 区域 / 收纳格统一由 v2 的「新建节点」编辑开关处理
    on_ev(&el("layerList"), "click", |e| {
        let b = match closest(&target(&e), "[data-layer]") {
            Some(b) => b,
            None => return,
        };
        let (k, act) = (attr(&b, "data-layer").unwrap_or_default(), attr(&b, "data-act").unwrap_or_default());
        let msg = with_m(|s| {
            let l = s.layer_mut(&k);
            if act == "visible" {
                l.visible = !l.visible;
                format!("{}图层已{}", l.name, if l.visible { "显示" } else { "隐藏" })
            } else {
                l.locked = !l.locked;
                format!("{}图层已{}", l.name, if l.locked { "锁定" } else { "解锁" })
            }
        });
        render_all();
        toast(&msg);
    });
    on_ev(&el("propBody"), "change", |e| {
        let f = closest(&target(&e), "[data-field]").map(|x| (attr(&x, "data-field").unwrap_or_default(), value_of(&x)));
        let (f, v) = match f {
            Some(v) => v,
            None => return,
        };
        let changed = with(|s| match f.as_str() {
            "room-name" => s.room().map(|r| !v.trim().is_empty() && v.trim() != r.name).unwrap_or(false),
            "name" => s.sel().map(|z| !v.trim().is_empty() && v.trim() != z.name).unwrap_or(false),
            "note" => s.sel().map(|z| v != z.note).unwrap_or(false),
            _ => false,
        });
        if !changed {
            return;
        }
        commit(move |s| match f.as_str() {
            "room-name" => {
                let rid = s.active_space.clone();
                if let Some(r) = s.doc.room_mut(&rid) {
                    r.name = v.trim().to_string();
                }
            }
            "name" => {
                if let Some(z) = s.sel_zone_mut() {
                    z.name = v.trim().to_string();
                }
            }
            "note" => {
                if let Some(z) = s.sel_zone_mut() {
                    z.note = v;
                }
            }
            _ => {}
        });
    });
    on_ev(&el("propBody"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" && closest(&target(&e), "[data-field=\"tag\"]").is_some() {
            e.prevent_default();
            add_tag();
        }
    });
    on_ev(&el("propBody"), "click", |e| {
        let t = target(&e);
        if let Some(id) = closest(&t, "[data-item-open]").and_then(|x| attr(&x, "data-item-open")) {
            open_item(&id);
            return;
        }
        if let Some(id) = closest(&t, "[data-enter]").and_then(|x| attr(&x, "data-enter")) {
            enter_area(&id);
            close_drawers();
            return;
        }
        if let Some(id) = closest(&t, "[data-remove]").and_then(|x| attr(&x, "data-remove")) {
            remove_item(&id);
            return;
        }
        let a = closest(&t, "[data-act]").and_then(|x| attr(&x, "data-act")).unwrap_or_default();
        match a.as_str() {
            "cap+" => {
                if with(|s| s.view_mode == ViewMode::Area) {
                    commit(|s| {
                        if let Some(z) = s.sel_zone_mut() {
                            z.cap = (z.cap + 1).min(99);
                        }
                    });
                }
            }
            "cap-" => {
                if with(|s| s.sel().map(|z| z.cap <= 1).unwrap_or(true)) {
                    toast("容量至少为 1 件");
                    return;
                }
                commit(|s| {
                    if let Some(z) = s.sel_zone_mut() {
                        z.cap -= 1;
                    }
                });
            }
            "tag-add" => add_tag(),
            "delete-zone" => delete_selected(),
            "clear-zone" => {
                let zid = with(|s| s.selected_zone.clone());
                if let Some(zid) = zid {
                    let n = with(|s| s.zone(&zid).map(|z| s.doc.items_in(&z.id).len()).unwrap_or(0));
                    if n == 0 {
                        toast("该收纳格没有物品");
                        return;
                    }
                    commit(move |s| {
                        for it in s.doc.items.iter_mut() {
                            if it.zone.as_deref() == Some(zid.as_str()) {
                                it.zone = None;
                                it.area = None;
                                it.space = None;
                            }
                        }
                    });
                    toast(&format!("{} 件物品已移回托盘", n));
                }
            }
            "redraw-room" => {
                let rid = with(|s| s.active_space.clone());
                start_redraw("room", &rid);
            }
            _ => {}
        }
    });
    on_ev(&el("searchInput"), "input", |_| render_search());
    on_ev(&el("searchInput"), "keydown", |e| {
        match e.unchecked_ref::<KeyboardEvent>().key().as_str() {
            "Enter" => goto_hit(0),
            "Escape" => {
                set_hidden("searchResults", true);
                if let Some(h) = el("searchInput").dyn_ref::<HtmlElement>() {
                    h.blur();
                }
            }
            _ => {}
        }
    });
    on_ev(&el("searchResults"), "click", |e| {
        if let Some(i) = closest(&target(&e), "[data-result]").and_then(|x| attr(&x, "data-result")).and_then(|v| v.parse::<usize>().ok()) {
            goto_hit(i);
        }
    });

    /* 画布 */
    let plan = el("plan");
    on_ev(&plan, "pointerdown", plan_down);
    on_ev(&plan, "pointermove", |e| {
        let active = G.with(|g| g.borrow().is_some());
        if active {
            plan_move(e);
        } else {
            plan_hover(e);
        }
    });
    on_ev(&plan, "pointerup", |_| end_gesture());
    on_ev(&plan, "pointercancel", |_| end_gesture());
    on_ev(&plan, "dblclick", |e| {
        if with(|s| s.tool == "poly") {
            e.prevent_default();
            finish_poly();
        }
    });
    on_ev(&plan, "contextmenu", |e| {
        if with(|s| s.tool == "poly") && POLY.with(|p| p.borrow().len() >= 3) {
            e.prevent_default();
            finish_poly();
        }
    });
    on_ev(&plan, "wheel", |e| {
        let we = e.unchecked_ref::<WheelEvent>();
        we.prevent_default();
        zoom_at(if we.delta_y() < 0.0 { 1.12 } else { 1.0 / 1.12 }, we.client_x() as f64, we.client_y() as f64);
    });

    /* 托盘：按住拖动 = 拖到收纳格；轻点 = 选中后再点击收纳格放置 */
    on_ev(&el("trayList"), "pointerdown", |e| {
        // 托盘批量模式：点卡片 = 勾选
        if with(|s| s.item_batch) {
            if let Some(id) = closest(&target(&e), "[data-item]").and_then(|c| attr(&c, "data-item")) {
                e.prevent_default();
                tray_toggle(&id);
            }
            return;
        }
        if closest(&target(&e), "[data-item-info]").is_some() {
            return;
        }
        let id = match closest(&target(&e), "[data-item]").and_then(|c| attr(&c, "data-item")) {
            Some(i) => i,
            None => return,
        };
        let pe = e.unchecked_ref::<PointerEvent>();
        e.prevent_default();
        G.with(|g| *g.borrow_mut() = Some(Gesture::DragItem { id, x: pe.client_x() as f64, y: pe.client_y() as f64, moved: false, ghost: None, hover: None }));
    });
    on_ev(doc().as_ref(), "pointermove", |e| {
        let pe = e.unchecked_ref::<PointerEvent>();
        tray_drag_move(pe.client_x() as f64, pe.client_y() as f64);
    });
    on_ev(doc().as_ref(), "pointerup", |e| {
        if !G.with(|g| matches!(g.borrow().as_ref(), Some(Gesture::DragItem { .. }))) {
            return;
        }
        let pe = e.unchecked_ref::<PointerEvent>();
        // 拖拽影像不拦截指针，落点即指针位置
        if G.with(|g| matches!(g.borrow().as_ref(), Some(Gesture::DragItem { moved: true, .. }))) {
            let under = doc().element_from_point(pe.client_x() as f32, pe.client_y() as f32).and_then(|u| u.closest("[data-zone]").ok().flatten()).and_then(|z| attr(&z, "data-zone"));
            DRAG_LAST.with(|d| *d.borrow_mut() = under);
        }
        end_gesture();
    });

    /* 键盘 */
    on_ev(doc().as_ref(), "keydown", |e| {
        let ke = e.unchecked_ref::<KeyboardEvent>();
        let key = ke.key();
        if key == "/" && !typing_now() {
            e.prevent_default();
            if let Some(h) = el("searchInput").dyn_ref::<HtmlElement>() {
                h.focus();
            }
            return;
        }
        let ctrl = ke.ctrl_key() || ke.meta_key();
        if ctrl && key.eq_ignore_ascii_case("z") {
            e.prevent_default();
            if ke.shift_key() {
                redo();
            } else {
                undo();
            }
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("y") {
            e.prevent_default();
            redo();
            return;
        }
        if key == "Escape" {
            close_menus();
            close_tpl();
            close_item();
            close_confirm();
            close_item_new();
            close_drawers();
            set_hidden("inlineEditor", true);
            reset_poly();
            if with(|s| s.redraw.is_some()) {
                with_m(|s| s.redraw = None);
                render_all();
                toast("已取消重绘");
            }
            return;
        }
        if typing_now() {
            return;
        }
        if key == "Enter" && with(|s| s.tool == "poly") && POLY.with(|p| p.borrow().len() >= 3) {
            e.prevent_default();
            finish_poly();
            return;
        }
        if (key == "Delete" || key == "Backspace") && with(|s| s.view_mode == ViewMode::Area && s.selected_zone.is_some()) {
            e.prevent_default();
            delete_selected();
            return;
        }
        // 方向键微调选中格（Shift 加大步长），同样受防重叠约束
        if matches!(key.as_str(), "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown") && with(|s| s.view_mode == ViewMode::Area && s.selected_zone.is_some() && !s.layer("dividers").locked) {
            e.prevent_default();
            let step = if ke.shift_key() { 20.0 } else { 10.0 };
            let (dx, dy) = match key.as_str() {
                "ArrowLeft" => (-step, 0.0),
                "ArrowRight" => (step, 0.0),
                "ArrowUp" => (0.0, -step),
                _ => (0.0, step),
            };
            let res = with(|s| {
                let id = s.selected_zone.clone()?;
                let z = s.zone(&id)?;
                if z.shape.is_poly() {
                    return None;
                }
                let a = s.area()?;
                let cur = z.shape.bbox();
                let obs: Vec<R> = a.zones.iter().filter(|z| z.id != id).map(|z| z.shape.bbox()).collect();
                Some((id, cur, obs, geom::outline_box(&a.outline)))
            });
            if let Some((id, cur, obs, bx)) = res {
                let (x, y, blocked) = geom::slide_move(cur, &obs, cur.x + dx, cur.y + dy, bx);
                if (x - cur.x).abs() < 0.5 && (y - cur.y).abs() < 0.5 {
                    if blocked {
                        toast("已贴边 · 收纳格不会互相重叠");
                    }
                } else {
                    commit(move |s| {
                        if let Some(z) = s.area_mut().and_then(|a| a.zones.iter_mut().find(|z| z.id == id)) {
                            if let Shape::Rect { x: zx, y: zy, .. } = &mut z.shape {
                                *zx = x;
                                *zy = y;
                            }
                        }
                    });
                }
            }
        }
    });
    on_ev(win().as_ref(), "resize", |_| {
        if inner_w() > 1199.0 {
            close_drawers();
        }
        render_head();
        apply_layout();
    });

    /* ===== 三级节点：批量 / 行菜单 / 确认弹窗 ===== */
    on_id("batchBtn", "click", || {
        with_m(|s| {
            s.batch = !s.batch;
            if !s.batch {
                s.batch_sel.clear();
            }
            s.rename = None;
        });
        render_tree();
        if with(|s| s.batch) {
            toast("批量管理：点击节点勾选，可跨层级混合删除");
        }
    });
    on_id("batchExit", "click", exit_batch);
    on_id("batchDelete", "click", batch_delete_clicked);
    on_id("confirmCancel", "click", close_confirm);
    on_ev(&el("confirmScrim"), "click", |_| close_confirm());
    on_id("confirmOk", "click", || {
        let f = CONFIRM_CB.with(|c| c.borrow_mut().take());
        close_confirm();
        if let Some(f) = f {
            f();
        }
    });
    on_ev(&el("rowMenu"), "click", |e| {
        let t = target(&e);
        let act = closest(&t, "[data-rm]").and_then(|x| attr(&x, "data-rm"));
        let ctx = ROW_MENU_CTX.with(|c| c.borrow().clone());
        if let (Some(act), Some((kind, id))) = (act, ctx) {
            set_hidden("rowMenu", true);
            match act.as_str() {
                "rename" => {
                    with_m(|s| s.rename = Some((kind.clone(), id.clone())));
                    render_tree();
                    focus_rename();
                }
                "redraw" => start_redraw(&kind, &id),
                _ => delete_node_confirmed(&kind, &id),
            }
        }
    });

    /* ===== 物品：新建 / 托盘批量 ===== */
    on_id("trayAddBtn", "click", open_item_new);
    on_id("itemNewCancel", "click", close_item_new);
    on_id("itemNewClose", "click", close_item_new);
    on_ev(&el("itemNewScrim"), "click", |_| close_item_new());
    on_id("itemNewOk", "click", create_item);
    on_ev(&el("newItemName"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" {
            e.prevent_default();
            create_item();
        }
    });
    on_id("trayBatchBtn", "click", || {
        with_m(|s| {
            s.item_batch = !s.item_batch;
            if !s.item_batch {
                s.item_sel.clear();
            }
            s.armed = None;
        });
        render_tray();
    });
    on_id("trayBatchExit", "click", || {
        with_m(|s| {
            s.item_batch = false;
            s.item_sel.clear();
        });
        render_tray();
    });
    on_id("trayBatchDel", "click", tray_batch_delete);
    on_id("trayBatchPlace", "click", tray_batch_place);

    /* ===== 布局：托盘停靠 / 折叠 / 分栏拖拽 ===== */
    on_id("trayDockBtn", "click", || {
        let cur = ls_get("gejian.trayDock");
        if cur.as_deref() == Some("right") {
            ls_set("gejian.trayDock", "bottom");
        } else {
            ls_set("gejian.trayDock", "right");
        }
        apply_layout();
    });
    on_id("trayFoldBtn", "click", || {
        let folded = ls_get("gejian.trayFold").as_deref() == Some("1");
        ls_set("gejian.trayFold", if folded { "0" } else { "1" });
        apply_layout();
    });
    bind_splits();
    apply_layout();
    v2::bind_v2();
}

fn hydrate_icons() {
    if let Ok(list) = doc().query_selector_all("[data-icon]") {
        for i in 0..list.length() {
            if let Some(e) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let name = attr(&e, "data-icon").unwrap_or_default();
                e.set_inner_html(&render::icon(&name, 16));
                if let Some(h) = e.dyn_ref::<HtmlElement>() {
                    h.style().set_property("display", "inline-flex").ok();
                }
            }
        }
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    bind();
    if ls_get("gejian.theme").as_deref() == Some("dark") {
        with_m(|s| s.dark = true);
        if let Some(d) = doc().document_element() { d.set_attribute("data-theme", "dark").ok(); }
        if let Some(m) = q("meta[name=\"theme-color\"]") { m.set_attribute("content", "#14181e").ok(); }
        el("themeToggle").set_inner_html(&render::icon("sun", 18));
        el("mTheme").set_inner_html(&render::icon("sun", 19));
    }
    with_m(|s| s.ensure_expanded());
    v2::start_auth();
    Ok(())
}
