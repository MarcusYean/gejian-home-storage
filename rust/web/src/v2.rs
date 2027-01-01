//! v2 产品级交互：账号 / 双视图 / 统一属性检查器 / 物品管理页 / 标签库 / 尺寸数值编辑。
use crate::model::*;
use crate::render;
use crate::state::*;
use crate::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

/* ------------------------------------------------------------------ 登录与账号 */
pub fn start_auth() {
    set_hidden("authScreen", true);
    set_hidden("app", true);
    spawn_local(async move {
        let resp = JsFuture::from(win().fetch_with_str("/api/auth/me")).await.ok().and_then(|v| v.dyn_into::<Response>().ok());
        let ok = resp.as_ref().map(|r| r.ok()).unwrap_or(false);
        let text = match resp {
            Some(r) => match r.text() {
                Ok(p) => JsFuture::from(p).await.ok().and_then(|v| v.as_string()).unwrap_or_default(),
                Err(_) => String::new(),
            },
            None => String::new(),
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
        let user = if ok {
            v.get("user").and_then(|u| u.as_object()).map(|m| {
                (
                    m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    m.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    m.get("admin").and_then(|x| x.as_bool()).unwrap_or(false),
                )
            })
        } else {
            None
        };
        if let Some(u) = user {
            cancel_save();
            with_m(|s| {
                s.auth = Some(u);
                s.doc = Default::default();
                s.undo.clear(); s.redo.clear();
                s.items_sel.clear(); s.insp = None;
            });
            hide_auth();
            render_all();
            apply_layout();
            load_remote();
            later(600, || toast("房间 › 区域 › 收纳格 · 所有修改会自动保存到 NAS"));
        } else {
            show_auth(v.get("needs_setup").and_then(|x| x.as_bool()).unwrap_or(false));
        }
    });
}
fn show_auth(needs_setup: bool) {
    set_hidden("app", true);
    set_hidden("authScreen", false);
    set_hidden("authSetup", !needs_setup);
    set_hidden("authLogin", needs_setup);
    set_hidden("authError", true);
    if needs_setup {
        if let Some(i) = el("setupUser").dyn_ref::<HtmlInputElement>() {
            i.focus().ok();
        }
    } else if let Some(i) = el("loginUser").dyn_ref::<HtmlInputElement>() {
        i.focus().ok();
    }
}
fn hide_auth() {
    set_hidden("authScreen", true);
    set_hidden("app", false);
}
fn show_auth_error(msg: &str) {
    set_text("authError", msg);
    set_hidden("authError", false);
}
fn auth_post(url: String, body: serde_json::Value, cb: impl FnOnce(serde_json::Value) + 'static) {
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&JsValue::from_str(&body.to_string()));
    let req = match Request::new_with_str_and_init(&url, &init) {
        Ok(r) => r,
        Err(_) => {
            show_auth_error("无法连接服务，请检查网络");
            return;
        }
    };
    req.headers().set("content-type", "application/json").ok();
    spawn_local(async move {
        let resp = JsFuture::from(win().fetch_with_request(&req)).await.ok().and_then(|v| v.dyn_into::<Response>().ok());
        let ok = resp.as_ref().map(|r| r.ok()).unwrap_or(false);
        let text = match resp {
            Some(r) => match r.text() {
                Ok(p) => JsFuture::from(p).await.ok().and_then(|v| v.as_string()).unwrap_or_default(),
                Err(_) => String::new(),
            },
            None => String::new(),
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
        if ok {
            set_hidden("authError", true);
            cb(v);
        } else {
            let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("操作失败");
            show_auth_error(msg);
        }
    });
}

fn api_post(url: String, body: serde_json::Value, cb: impl FnOnce(serde_json::Value) + 'static) {
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&JsValue::from_str(&body.to_string()));
    let req = match Request::new_with_str_and_init(&url, &init) {
        Ok(r) => r,
        Err(_) => { toast("无法连接服务"); return; }
    };
    req.headers().set("content-type", "application/json").ok();
    spawn_local(async move {
        let resp = JsFuture::from(win().fetch_with_request(&req)).await.ok().and_then(|v| v.dyn_into::<Response>().ok());
        let ok = resp.as_ref().map(|r| r.ok()).unwrap_or(false);
        let text = match resp {
            Some(r) => match r.text() {
                Ok(p) => JsFuture::from(p).await.ok().and_then(|v| v.as_string()).unwrap_or_default(),
                Err(_) => String::new(),
            },
            None => String::new(),
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
        if ok { cb(v); }
        else {
            let msg = v.get("message").and_then(|x| x.as_str()).unwrap_or("操作失败");
            toast(msg);
        }
    });
}

/* ------------------------------------------------------------------ 统一渲染入口 */
pub fn set_insp(kind: &str, id: &str) {
    with_m(|s| s.insp = Some((kind.to_string(), id.to_string())));
}
fn canvas_insp(s: &State) -> (String, String) {
    if s.view_mode == ViewMode::Room {
        ("room".into(), s.active_space.clone())
    } else if let Some(zid) = s.selected_zone.clone() {
        ("zone".into(), zid)
    } else {
        ("area".into(), s.active_area.clone())
    }
}
fn ensure_insp(s: &mut State) {
    if let Some((k, id)) = &s.insp {
        if s.doc.room(id).is_some() && k == "room"
            || s.doc.rooms.iter().flat_map(|r| r.areas.iter()).any(|a| a.id == *id) && k == "area"
            || s.doc.rooms.iter().flat_map(|r| r.areas.iter()).flat_map(|a| a.zones.iter()).any(|z| z.id == *id) && k == "zone"
            || s.doc.item(id).is_some() && k == "item"
        {
            return;
        }
    }
    if s.app_view == AppView::Items {
        s.insp = None;
        return;
    }
    s.insp = Some(canvas_insp(s));
}
thread_local! {
    static LAST_SEL: RefCell<Option<(String, String, String, ViewMode, AppView)>> = const { RefCell::new(None) };
}
pub fn render_all() {
    with_m(|s| {
        let sig = (s.active_space.clone(), s.active_area.clone(),
            s.selected_zone.clone().unwrap_or_default(), s.view_mode, s.app_view);
        let changed = LAST_SEL.with(|l| {
            let prev = l.borrow().clone();
            if prev.as_ref() != Some(&sig) {
                *l.borrow_mut() = Some(sig);
                true
            } else { false }
        });
        if changed {
            // 切换房间 / 区域 / 收纳格或视图时，右侧检查器始终跟随当前选中对象
            if s.app_view == AppView::Canvas {
                s.insp = Some(canvas_insp(s));
            } else if s.insp.as_ref().map(|(k, _)| k.as_str()) != Some("item") {
                s.insp = None;
            }
        }
        ensure_insp(s);
    });
    crate::render_base();
    render_inspector();
    render_view();
    render_create_form();
    render_user_chip();
    if with(|s| s.app_view == AppView::Items) {
        render_items_view();
    }
    if with(|s| s.settings_open) {
        render_settings();
    }
}
pub fn render_settings() {
    let html = with(|s| render::settings_modal(s));
    set_html("settingsBody", &html);
}
pub fn open_settings() {
    open_settings_tab(0);
}
pub fn open_settings_tab(tab: u8) {
    close_menus();
    set_hidden("userMenu", true);
    with_m(|s| { s.settings_open = true; s.settings_tab = tab; s.settings_sub = None; });
    cls_add("settingsModal", "show");
    cls_add("settingsScrim", "show");
    refresh_users();
    render_settings();
}
pub fn close_settings() {
    with_m(|s| { s.settings_open = false; s.settings_sub = None; });
    cls_remove("settingsModal", "show");
    cls_remove("settingsScrim", "show");
}
pub fn do_logout() {
    spawn_local(async move {
        let i = RequestInit::new(); i.set_method("POST");
        if let Ok(r) = Request::new_with_str_and_init("/api/auth/logout", &i) {
            let _ = JsFuture::from(win().fetch_with_request(&r)).await;
        }
        cancel_save();
        close_settings();
        with_m(|s| {
            s.auth = None; s.user_panel = 0; s.settings_open = false;
            s.doc = Default::default();
            s.undo.clear(); s.redo.clear();
            s.items_sel.clear(); s.insp = None;
        });
        set_hidden("userMenu", true);
        show_auth(false);
    });
}
fn render_view() {
    let items = with(|s| s.app_view == AppView::Items);
    set_hidden("canvasView", items);
    set_hidden("itemsView", !items);
    if let Ok(list) = doc().query_selector_all(".view-tabs button") {
        for i in 0..list.length() {
            if let Some(b) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let on = attr(&b, "data-view").as_deref() == Some(if items { "items" } else { "canvas" });
                let _ = b.class_list().toggle_with_force("active", on);
            }
        }
    }
}
fn render_inspector() {
    let (crumb, body) = with(|s| render::inspector(s));
    set_html("propEmpty", "");
    set_text("propEmpty", "选择画布中的房间、区域、收纳格或物品，在此查看详情并编辑属性");
    set_html("propBody", &body);
    set_hidden("propEmpty", !body.is_empty());
    set_hidden("propBody", body.is_empty());
    let _ = crumb;
}
fn render_user_chip() {
    let name = with(|s| s.auth.as_ref().map(|(_, n, _)| n.clone()).unwrap_or_default());
    set_text("userName", &name);
    set_text("userAvatar", &name.chars().next().unwrap_or('?').to_string());
}
fn render_create_form() {
    let open = with(|s| s.create_open);
    set_hidden("createForm", !open);
    cls_force("createToggle", "is-on", open);
    if !open {
        return;
    }
    let kind = with(|s| s.create_kind.clone());
    let opts = [("room", "房间"), ("area", "区域"), ("zone", "收纳格")]
        .iter()
        .map(|(k, n)| format!(r#"<option value="{k}"{sel}>{n}</option>"#, k = k, n = n, sel = if *k == kind { " selected" } else { "" }))
        .collect::<String>();
    set_html("newKind", &opts);
    set_hidden("newParentRow", kind == "room");
    let parents = if kind == "area" {
        with(|s| s.doc.rooms.iter().map(|r| format!(r#"<option value="{id}">{n}</option>"#, id = r.id, n = esc(&r.name))).collect::<String>())
    } else if kind == "zone" {
        with(|s| s.doc.rooms.iter().flat_map(|r| r.areas.iter().map(move |a| (r.id.clone(), a.id.clone(), a.name.clone())))
            .map(|(rid, aid, an)| format!(r#"<option value="{rid}:{aid}"{sel}>{rn} / {an}</option>"#, rid = rid, aid = aid, rn = esc(&with(|s| s.doc.room(&rid).map(|r| r.name.clone()).unwrap_or_default())), an = esc(&an), sel = if s.active_area == aid { " selected" } else { "" })).collect::<String>())
    } else {
        String::new()
    };
    set_html("newParent", &parents);
    set_text("createTitle", match kind.as_str() { "room" => "新建房间", "area" => "新建区域", _ => "新建收纳格" });
}

fn render_items_view() {
    set_text("itemsSummary", &with(|s| render::items_summary(s)));
    set_html("itemsTableRows", &with(|s| render::items_rows(s)));
    set_html("itemsCards", &with(|s| render::items_cards(s)));
    set_html("tagFilterRow", &with(|s| render::items_tag_filter(s)));
    set_html("tagManagerList", &with(|s| render::tag_manager_html(s)));
    set_hidden("tagManager", !with(|s| s.tag_mgr_open));
    set_html("itemsCatFilter", &with(|s| render::items_cat_options(s)));
    set_html("itemsBatchZone", &with(|s| render::items_zone_options(s)));
    let n = with(|s| s.items_sel.len());
    set_text("itemsBatchCount", &n.to_string());
    set_hidden("itemsBatchBar", n == 0);
}

/* ------------------------------------------------------------------ 数值尺寸与属性编辑 */
fn apply_dim(field: &str, val: f64) {
    let Some((prefix, axis)) = field.split_once('-') else { return };
    if !val.is_finite() || val < 10.0 || val > 3000.0 {
        toast("请输入合理的尺寸（10–3000 cm）");
        render_inspector();
        return;
    }
    let world = val * 2.0;
    let id = with(|s| s.insp.as_ref().map(|(_, i)| i.clone())).unwrap_or_default();
    let ok = match prefix {
        "room" => {
            let r = with(|s| s.doc.room(&id).map(|x| x.outline.bbox())).unwrap_or(R::new(0.0, 0.0, 0.0, 0.0));
            let nr = with_axis(r, axis, world, 120.0);
            if nr.w < 120.0 || nr.h < 120.0 {
                false
            } else {
                commit(move |s| {
                    if let Some(rm) = s.doc.room_mut(&id) {
                        rm.outline = rm.outline.with_bbox(nr);
                    }
                });
                true
            }
        }
        "area" => {
            let Some((rid, r, obs, bx)) = with(|s| {
                let (rid, a) = s.doc.rooms.iter().find_map(|r| r.areas.iter().find(|a| a.id == id).map(|a| (r.id.clone(), a)))?;
                let obs: Vec<R> = s.doc.rooms.iter().find(|r| r.id == rid)?.areas.iter().filter(|x| x.id != id).map(|x| x.room_shape.bbox()).collect();
                let bx = geom::outline_box(&s.doc.room(&rid)?.outline);
                Some((rid, a.room_shape.bbox(), obs, bx))
            }) else { return };
            let nr = with_axis(r, axis, world, 60.0);
            if nr.w < 60.0 || nr.h < 60.0 || !geom::inside_box(nr, bx) || obs.iter().any(|o| geom::overlaps(nr, *o)) {
                false
            } else {
                commit(move |s| {
                    if let Some(rm) = s.doc.room_mut(&rid) {
                        if let Some(a) = rm.areas.iter_mut().find(|a| a.id == id) {
                            a.room_shape = a.room_shape.with_bbox(nr);
                        }
                    }
                });
                true
            }
        }
        "zone" => {
            let Some((r, obs, bx)) = with(|s| {
                let (_, a, z) = s.doc.locate(&id)?;
                let obs: Vec<R> = a.zones.iter().filter(|x| x.id != id).map(|x| x.shape.bbox()).collect();
                let bx = geom::outline_box(&a.outline);
                Some((z.shape.bbox(), obs, bx))
            }) else { return };
            let nr = with_axis(r, axis, world, 40.0);
            if nr.w < 40.0 || nr.h < 40.0 || !geom::inside_box(nr, bx) || obs.iter().any(|o| geom::overlaps(nr, *o)) {
                false
            } else {
                commit(move |s| {
                    for rm in s.doc.rooms.iter_mut() {
                        for a in rm.areas.iter_mut() {
                            if let Some(z) = a.zones.iter_mut().find(|z| z.id == id) {
                                z.shape = z.shape.with_bbox(nr);
                            }
                        }
                    }
                });
                true
            }
        }
        _ => false,
    };
    if ok {
        toast("尺寸已更新");
    } else {
        toast("尺寸与相邻区域冲突或越出边界，已保持原值");
        render_inspector();
    }
}
fn with_axis(r: R, axis: &str, v: f64, min: f64) -> R {
    match axis {
        "w" => R::new(r.x, r.y, v.max(min), r.h),
        "h" => R::new(r.x, r.y, r.w, v.max(min)),
        "x" => R::new(v, r.y, r.w, r.h),
        "y" => R::new(r.x, v, r.w, r.h),
        _ => r,
    }
}
fn apply_insp_field(field: &str, v: String) {
    let (kind, id) = with(|s| s.insp.clone().unwrap_or_default());
    let v2 = v.trim().to_string();
    let changed = match (field, kind.as_str(), id.as_str()) {
        ("room-name", "room", i) => with(|s| s.doc.room(i).map(|r| !v2.is_empty() && r.name != v2).unwrap_or(false)),
        ("area-name", "area", i) => with(|s| s.doc.rooms.iter().flat_map(|r| r.areas.iter()).find(|a| a.id == i).map(|a| !v2.is_empty() && a.name != v2).unwrap_or(false)),
        ("area-kind", "area", i) => with(|s| s.doc.rooms.iter().flat_map(|r| r.areas.iter()).find(|a| a.id == i).map(|a| a.kind != v2).unwrap_or(false)),
        ("name", "zone", i) => with(|s| s.doc.rooms.iter().flat_map(|r| r.areas.iter()).flat_map(|a| a.zones.iter()).find(|z| z.id == i).map(|z| !v2.is_empty() && z.name != v2).unwrap_or(false)),
        ("note", "zone", i) => with(|s| s.doc.rooms.iter().flat_map(|r| r.areas.iter()).flat_map(|a| a.zones.iter()).find(|z| z.id == i).map(|z| z.note != v).unwrap_or(false)),
        ("item-name", "item", i) => with(|s| s.doc.item(i).map(|it| !v2.is_empty() && it.name != v2).unwrap_or(false)),
        ("item-cat", "item", i) => with(|s| s.doc.item(i).map(|it| !v2.is_empty() && it.cat != v2).unwrap_or(false)),
        ("item-note", "item", i) => with(|s| s.doc.item(i).map(|it| it.note != v).unwrap_or(false)),
        _ => false,
    };
    if !changed {
        return;
    }
    commit(move |s| match (field, kind.as_str(), id.as_str()) {
        ("room-name", "room", i) => {
            if let Some(r) = s.doc.room_mut(i) { r.name = v2.clone(); }
        }
        ("area-name", "area", i) => {
            for r in s.doc.rooms.iter_mut() {
                for a in r.areas.iter_mut() { if a.id == i { a.name = v2.clone(); } }
            }
        }
        ("area-kind", "area", i) => {
            for r in s.doc.rooms.iter_mut() {
                for a in r.areas.iter_mut() { if a.id == i { a.kind = v2.clone(); } }
            }
        }
        ("name", "zone", i) => {
            for r in s.doc.rooms.iter_mut() {
                for a in r.areas.iter_mut() {
                    for z in a.zones.iter_mut() { if z.id == i { z.name = v2.clone(); } }
                }
            }
        }
        ("note", "zone", i) => {
            for r in s.doc.rooms.iter_mut() {
                for a in r.areas.iter_mut() {
                    for z in a.zones.iter_mut() { if z.id == i { z.note = v.clone(); } }
                }
            }
        }
        ("item-name", "item", i) => {
            let tags = seed::guess_tags(&v2, &with(|s| s.doc.item(i).map(|x| x.cat.clone()).unwrap_or_default()));
            for t in &tags { s.doc.register_tag(t); }
            if let Some(it) = s.doc.item_mut(i) {
                it.name = v2.clone();
                for t in tags { if !it.tags.contains(&t) { it.tags.push(t); } }
            }
        }
        ("item-cat", "item", i) => {
            let tags = seed::guess_tags(&with(|s| s.doc.item(i).map(|x| x.name.clone()).unwrap_or_default()), &v2);
            for t in &tags { s.doc.register_tag(t); }
            if let Some(it) = s.doc.item_mut(i) {
                it.cat = v2.clone();
                for t in tags { if !it.tags.contains(&t) { it.tags.push(t); } }
            }
        }
        ("item-note", "item", i) => {
            if let Some(it) = s.doc.item_mut(i) { it.note = v.clone(); }
        }
        _ => {}
    });
}

/* ------------------------------------------------------------------ 标签操作 */
fn toggle_entity_tag(kind: &str, tag: &str) {
    let id = with(|s| s.insp.as_ref().map(|(_, i)| i.clone())).unwrap_or_default();
    commit(move |s| {
        s.doc.register_tag(tag);
        match kind {
            "item" => {
                if let Some(it) = s.doc.item_mut(&id) {
                    if let Some(p) = it.tags.iter().position(|x| x.as_str() == tag) { it.tags.remove(p); } else { it.tags.push(tag.to_string()); }
                }
            }
            _ => {
                for r in s.doc.rooms.iter_mut() {
                    for a in r.areas.iter_mut() {
                        for z in a.zones.iter_mut() {
                            if z.id == id {
                                if let Some(p) = z.tags.iter().position(|x| x.as_str() == tag) { z.tags.remove(p); } else { z.tags.push(tag.to_string()); }
                            }
                        }
                    }
                }
            }
        }
    });
}
fn add_entity_tag(kind: &str, tag: &str) {
    let tag = tag.trim();
    if tag.is_empty() { return; }
    let id = with(|s| s.insp.as_ref().map(|(_, i)| i.clone())).unwrap_or_default();
    commit(move |s| {
        s.doc.register_tag(tag);
        match kind {
            "item" => {
                if let Some(it) = s.doc.item_mut(&id) {
                    if !it.tags.iter().any(|x| x == tag) { it.tags.push(tag.to_string()); }
                }
            }
            _ => {
                for r in s.doc.rooms.iter_mut() {
                    for a in r.areas.iter_mut() {
                        for z in a.zones.iter_mut() {
                            if z.id == id && !z.tags.iter().any(|x| x == tag) { z.tags.push(tag.to_string()); }
                        }
                    }
                }
            }
        }
    });
}
fn auto_tags(kind: &str) {
    let id = with(|s| s.insp.as_ref().map(|(_, i)| i.clone())).unwrap_or_default();
    commit(move |s| {
        if kind == "item" {
            let tags = s.doc.item(&id).map(|it| seed::guess_tags(&it.name, &it.cat)).unwrap_or_default();
            for t in &tags { s.doc.register_tag(t); }
            if let Some(it) = s.doc.item_mut(&id) {
                for t in tags { if !it.tags.contains(&t) { it.tags.push(t); } }
            }
        } else {
            let name = s.doc.rooms.iter().flat_map(|r| r.areas.iter()).flat_map(|a| a.zones.iter())
                .find(|z| z.id == id).map(|z| z.name.clone()).unwrap_or_default();
            let tags = seed::guess_tags(&name, "");
            for t in &tags {
                s.doc.register_tag(t);
                for r in s.doc.rooms.iter_mut() {
                    for a in r.areas.iter_mut() {
                        for z in a.zones.iter_mut() {
                            if z.id == id && !z.tags.contains(t) { z.tags.push(t.clone()); }
                        }
                    }
                }
            }
        }
    });
    toast("已按名称自动识别标签");
}
fn delete_tag_from_lib(tag: &str) {
    commit(move |s| {
        s.doc.tags.retain(|t| t != &tag);
        for it in s.doc.items.iter_mut() { it.tags.retain(|t| t != &tag); }
        for r in s.doc.rooms.iter_mut() {
            for a in r.areas.iter_mut() {
                for z in a.zones.iter_mut() { z.tags.retain(|t| t != &tag); }
            }
        }
        if s.items_tag.as_deref() == Some(tag) { s.items_tag = None; }
    });
    toast("标签已移除");
}
fn selected_create_tags() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(list) = doc().query_selector_all("#icTags button.on") {
        for i in 0..list.length() {
            if let Some(b) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                if let Some(t) = attr(&b, "data-ic-tag") { out.push(t); }
            }
        }
    }
    out
}

/* ------------------------------------------------------------------ 创建表单（编辑开关） */
fn render_ic_tags(selected: &[String]) {
    let all = with(|s| s.doc.all_tags());
    set_html("icTags", &render::tag_picker(selected, &all, "data-ic-tag"));
}
/// 根据物品名称 / 类别实时匹配多个标签。
/// reset=true 时以识别结果为准（点「自动识别」或新建表单打开/保存后）；
/// reset=false 时只追加识别到的标签，不清除用户手动勾选的标签。
fn sync_ic_tags(reset: bool) -> usize {
    let name = value_of(&el("icName"));
    let cat_raw = value_of(&el("icCat"));
    let cat = if cat_raw.trim().is_empty() {
        seed::guess_cat(&name).to_string()
    } else {
        cat_raw.clone()
    };
    let guessed = seed::guess_tags(&name, &cat);
    let mut chosen = if reset { Vec::new() } else { selected_create_tags() };
    for t in &guessed {
        if !chosen.contains(t) {
            chosen.push(t.clone());
        }
    }
    if name.trim().is_empty() && cat_raw.trim().is_empty() {
        chosen.clear();
    }
    let existing: Vec<String> = with(|s| s.doc.all_tags());
    let missing = guessed.iter().any(|t| !existing.contains(t));
    if missing {
        render_ic_tags(&chosen);
    } else if let Ok(list) = doc().query_selector_all("#icTags button") {
        for i in 0..list.length() {
            if let Some(b) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                if let Some(t) = attr(&b, "data-ic-tag") {
                    let _ = b.class_list().toggle_with_force("on", chosen.contains(&t));
                }
            }
        }
    }
    guessed.len()
}
fn create_node() {
    let kind = value_of(&el("newKind"));
    let name = value_of(&el("newName")).trim().to_string();
    let parent = value_of(&el("newParent"));
    with_m(|s| { s.create_open = false; });
    match kind.as_str() {
        "room" => {
            let (rid, aid, zid) = (uid("room"), uid("a"), uid("z"));
            commit(move |s| {
                s.doc.rooms.push(Room {
                    id: rid.clone(), name: if name.is_empty() { format!("新房间 {}", s.doc.rooms.len() + 1) } else { name },
                    outline: Shape::rect(40.0, 30.0, 960.0, 580.0), notes: vec![], lines: vec![],
                    areas: vec![Area {
                        id: aid.clone(), name: "整块区域".into(), kind: "custom".into(),
                        outline: Shape::rect(60.0, 60.0, 920.0, 540.0), room_shape: next_room_shape(0),
                        zones: vec![Zone { id: zid.clone(), name: "整块区域".into(), kind: "custom".into(), cap: 20, tags: vec![], note: String::new(), shape: Shape::rect(80.0, 80.0, 880.0, 520.0) }],
                        notes: vec![], lines: vec![],
                    }],
                });
                s.active_space = rid; s.active_area = aid; s.selected_zone = Some(zid);
                s.view_mode = ViewMode::Room; s.ensure_expanded();
            });
            render_all(); fit_view();
            toast("房间已创建");
        }
        "area" => {
            let rid = if parent.is_empty() { with(|s| s.active_space.clone()) } else { parent };
            with_m(|s| { s.active_space = rid.clone(); s.view_mode = ViewMode::Room; });
            let shape = next_room_shape(with(|s| s.doc.room(&rid).map(|r| r.areas.len()).unwrap_or(0)));
            let count = with(|s| s.doc.room(&rid).map(|r| r.areas.len()).unwrap_or(0));
            add_area_from_shape(shape);
            if !name.is_empty() {
                let aid = with(|s| s.active_area.clone());
                commit(move |s| {
                    for r in s.doc.rooms.iter_mut() {
                        for a in r.areas.iter_mut() { if a.id == aid { a.name = name.clone(); } }
                    }
                });
            }
            render_all();
        }
        _ => {
            let mut parts = parent.splitn(2, ':');
            let rid = parts.next().unwrap_or("");
            let aid = parts.next().unwrap_or("");
            with_m(|s| {
                if !rid.is_empty() && !aid.is_empty() {
                    s.active_space = rid.to_string();
                    s.active_area = aid.to_string();
                }
                s.view_mode = ViewMode::Area;
                s.ensure_expanded();
            });
            let count = with(|s| s.area().map(|a| a.zones.len()).unwrap_or(0));
            let shape = crate::seed::next_zone_shape(count);
            let r = shape.bbox();
            add_rect_zone(r.x, r.y, r.w, r.h);
            if !name.is_empty() {
                let zid = with(|s| s.selected_zone.clone()).unwrap_or_default();
                commit(move |s| {
                    for r in s.doc.rooms.iter_mut() {
                        for a in r.areas.iter_mut() {
                            for z in a.zones.iter_mut() { if z.id == zid { z.name = name.clone(); } }
                        }
                    }
                });
            }
            render_all();
        }
    }
}
fn create_item_common(name: String, cat: String, note: String, explicit_tags: Vec<String>) -> bool {
    let name = name.trim().to_string();
    if name.is_empty() { toast("请填写物品名称"); return false; }
    let cat = cat.trim().to_string();
    let cat = if cat.is_empty() { seed::guess_cat(&name).to_string() } else { cat };
    let mut tags = seed::guess_tags(&name, &cat);
    for t in explicit_tags {
        if !tags.contains(&t) {
            tags.push(t);
        }
    }
    let n_tags = tags.len();
    let label = name.clone();
    let id = uid("it");
    let idc = id.clone();
    commit(move |s| {
        for t in &tags { s.doc.register_tag(t); }
        s.doc.items.push(Item { id: idc, name: name.clone(), cat: cat.clone(), space: None, area: None, zone: None, photo: false, photo_v: 0, tags, note: note.clone() });
    });
    toast(&format!("已添加「{label}」· 自动匹配 {n_tags} 个标签 · 可继续录入"));
    true
}
fn tray_create_save() {
    if create_item_common(value_of(&el("trayNewName")), value_of(&el("trayNewCat")), String::new(), vec![]) {
        set_value("trayNewName", "");
        set_value("trayNewCat", "");
        set_hidden("trayCreateForm", false);
        cls_force("trayAddBtn", "is-on", true);
        focus_id("trayNewName");
    }
}
fn ic_create_save() {
    if create_item_common(value_of(&el("icName")), value_of(&el("icCat")), value_of(&el("icNote")), selected_create_tags()) {
        set_value("icName", "");
        set_value("icCat", "");
        set_value("icNote", "");
        render_ic_tags(&[]);
        set_hidden("itemCreateForm", false);
        cls_force("itemCreateToggle", "is-on", true);
        render_items_view();
        focus_id("icName");
    }
}

/* ------------------------------------------------------------------ 视图切换与用户菜单 */
fn set_view(view: AppView) {
    with_m(|s| {
        s.app_view = view;
        if view == AppView::Items && s.insp.as_ref().map(|(k, _)| k.as_str()) != Some("item") {
            s.insp = None;
        }
    });
    render_all();
    if view == AppView::Canvas {
        fit_view();
    }
}
fn render_user_menu() {
    let html = with(|s| render::user_menu(s.auth.as_ref(), s.user_panel));
    set_html("userMenu", &html);
}

/* ------------------------------------------------------------------ 事件绑定 */
pub fn bind_v2() {
    /* 登录 / 初始化 */
    on_id("setupBtn", "click", || {
        let u = value_of(&el("setupUser"));
        let p = value_of(&el("setupPass"));
        let p2 = value_of(&el("setupPass2"));
        if p != p2 { show_auth_error("两次输入的密码不一致"); return; }
        auth_post("/api/auth/setup".into(), serde_json::json!({"username": u, "password": p}), |v| {
            let u = v.get("user").and_then(|x| x.as_object()).map(|m| (
                m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                m.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                m.get("admin").and_then(|x| x.as_bool()).unwrap_or(false),
            ));
            if let Some(u) = u {
                cancel_save();
                with_m(|s| {
                    s.auth = Some(u);
                    s.doc = Default::default();
                    s.undo.clear(); s.redo.clear();
                    s.items_sel.clear(); s.insp = None;
                });
                hide_auth();
                render_all(); apply_layout(); load_remote();
                toast("欢迎使用格间");
            }
        });
    });
    on_id("loginBtn", "click", || {
        let u = value_of(&el("loginUser"));
        let p = value_of(&el("loginPass"));
        auth_post("/api/auth/login".into(), serde_json::json!({"username": u, "password": p}), |v| {
            let u = v.get("user").and_then(|x| x.as_object()).map(|m| (
                m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                m.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                m.get("admin").and_then(|x| x.as_bool()).unwrap_or(false),
            ));
            if let Some(u) = u {
                cancel_save();
                with_m(|s| {
                    s.auth = Some(u);
                    s.doc = Default::default();
                    s.undo.clear(); s.redo.clear();
                    s.items_sel.clear(); s.insp = None;
                });
                hide_auth();
                render_all(); apply_layout(); load_remote();
                toast("登录成功");
            }
        });
    });
    for id in ["loginPass", "setupPass", "setupPass2"] {
        on_ev(&el(id), "keydown", move |e| {
            if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" {
                e.prevent_default();
                if id == "loginPass" { if let Some(h) = el("loginBtn").dyn_ref::<HtmlElement>() { h.click(); } } else if let Some(h) = el("setupBtn").dyn_ref::<HtmlElement>() { h.click(); }
            }
        });
    }

    /* 视图切换 */
    on_ev(&el("viewTabs"), "click", |e| {
        let t = target(&e);
        if let Some(v) = closest(&t, "[data-view]").and_then(|x| attr(&x, "data-view")) {
            set_view(if v == "items" { AppView::Items } else { AppView::Canvas });
        }
    });

    /* 用户菜单 */
    on_id("userBtn", "click", || {
        let open = is_hidden("userMenu");
        if open {
            with_m(|s| s.user_panel = 0);
            render_user_menu();
        }
        set_hidden("userMenu", !open);
    });
    on_ev(&el("userMenu"), "click", |e| {
        let t = target(&e);
        let Some(act) = closest(&t, "[data-uact]").and_then(|x| attr(&x, "data-uact")) else { return };
        match act.as_str() {
            "settings" => open_settings(),
            "logout" => do_logout(),
            "password" => open_settings_tab(0),
            "users" => open_settings_tab(1),
            "pwd-save" => {
                let old = value_of(&el("pwdOld")); let new = value_of(&el("pwdNew"));
                auth_post("/api/auth/password".into(), serde_json::json!({"old": old, "new": new}), |_| {
                    with_m(|s| s.user_panel = 0);
                    render_user_menu();
                    toast("密码已更新");
                });
            }
            "u-add" => {
                let u = value_of(&el("uNewName")); let p = value_of(&el("uNewPass"));
                auth_post("/api/auth/register".into(), serde_json::json!({"username": u, "password": p}), |_| {
                    toast("用户已添加");
                    refresh_users();
                });
            }
            "u-del" => {
                let uid = closest(&t, "[data-uact]").and_then(|x| attr(&x, "data-uid")).unwrap_or_default();
                if uid.is_empty() { return; }
                ask_confirm("删除该用户及其全部空间与照片数据？此操作不可恢复。".into(), move || {
                    spawn_local(async move {
                        let i = RequestInit::new(); i.set_method("DELETE");
                        if let Ok(r) = Request::new_with_str_and_init(&format!("/api/users/{uid}"), &i) {
                            if JsFuture::from(win().fetch_with_request(&r)).await.ok().and_then(|v| v.dyn_into::<Response>().ok()).map(|r| r.ok()) == Some(true) {
                                toast("用户已删除");
                                USERS.with(|u| u.borrow_mut().retain(|(id, _, _)| id != &uid));
                                render_user_menu();
                            }
                        }
                    });
                });
            }
            _ => {}
        }
    });

    /* 设置中心 */
    on_id("settingsBtn", "click", open_settings);
    on_ev(&el("settingsScrim"), "click", |_| close_settings());
    on_ev(&el("settingsModal"), "click", |e| {
        let t = target(&e);
        let Some(act) = closest(&t, "[data-sact]").and_then(|x| attr(&x, "data-sact")) else { return };
        let uid = closest(&t, "[data-uid]").and_then(|x| attr(&x, "data-uid")).unwrap_or_default();
        match act.as_str() {
            "close" => close_settings(),
            "tab" => {
                let tab = closest(&t, "[data-tab]").and_then(|x| attr(&x, "data-tab"))
                    .and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
                with_m(|s| { s.settings_tab = tab; s.settings_sub = None; });
                if tab == 1 { refresh_users(); }
                render_settings();
            }
            "pwd-save" => {
                let old = value_of(&el("setPwdOld"));
                let new = value_of(&el("setPwdNew"));
                let new2 = value_of(&el("setPwdNew2"));
                if new != new2 { toast("两次输入的新密码不一致"); return; }
                api_post("/api/auth/password".into(), serde_json::json!({"old": old, "new": new}), |_| {
                    set_value("setPwdOld", "");
                    set_value("setPwdNew", "");
                    set_value("setPwdNew2", "");
                    toast("密码已更新");
                });
            }
            "logout" => do_logout(),
            "u-add" => {
                let u = value_of(&el("setNewUser"));
                let p = value_of(&el("setNewPass"));
                let admin = value_of(&el("setNewRole")) == "true";
                api_post("/api/auth/register".into(), serde_json::json!({"username": u, "password": p, "admin": admin}), |_| {
                    set_value("setNewUser", "");
                    set_value("setNewPass", "");
                    toast("用户已添加");
                    refresh_users();
                });
            }
            "u-role" => {
                let admin = closest(&t, "[data-admin]").and_then(|x| attr(&x, "data-admin")) == Some("true".into());
                api_post(format!("/api/users/{uid}/role"), serde_json::json!({"admin": admin}), |_| {
                    toast("角色已更新");
                    refresh_users();
                });
            }
            "u-pwd" => { with_m(|s| s.settings_sub = Some(uid)); render_settings(); }
            "u-pwd-cancel" => { with_m(|s| s.settings_sub = None); render_settings(); }
            "u-pwd-save" => {
                let p = value_of(&el("setResetPwd"));
                api_post(format!("/api/users/{uid}/password"), serde_json::json!({"password": p}), |_| {
                    with_m(|s| s.settings_sub = None);
                    toast("密码已重置，该用户需重新登录");
                    render_settings();
                });
            }
            "u-del" => {
                if uid.is_empty() { return; }
                ask_confirm("删除该用户及其全部空间、物品与照片数据？此操作不可恢复。".into(), move || {
                    spawn_local(async move {
                        let i = RequestInit::new(); i.set_method("DELETE");
                        if let Ok(r) = Request::new_with_str_and_init(&format!("/api/users/{uid}"), &i) {
                            if JsFuture::from(win().fetch_with_request(&r)).await.ok().and_then(|v| v.dyn_into::<Response>().ok()).map(|x| x.ok()) == Some(true) {
                                toast("用户已删除");
                                refresh_users();
                            } else {
                                toast("删除失败，请确认当前账号权限");
                            }
                        } else {
                            toast("删除失败，无法连接服务");
                        }
                    });
                });
            }
            "theme" => {
                let dark = closest(&t, "[data-dark]").and_then(|x| attr(&x, "data-dark")) == Some("true".into());
                set_theme(dark);
                render_settings();
            }
            "reset-layout" => reset_layout(),
            "export-json" => do_export("json"),
            "import-json" => { if let Some(i) = el("importInput").dyn_ref::<HtmlInputElement>() { i.click(); } }
            _ => {}
        }
    });
    on_ev(&el("importInput"), "change", |_| {
        let file = el("importInput").dyn_ref::<HtmlInputElement>().and_then(|i| i.files()).and_then(|f| f.item(0));
        if let Some(i) = el("importInput").dyn_ref::<HtmlInputElement>() { i.set_value(""); }
        if let Some(file) = file {
            read_file(file, Rc::new(move |bytes, _| {
                let text = match String::from_utf8(bytes) { Ok(t) => t, Err(_) => { toast("备份文件不是有效的 UTF-8 文本"); return; } };
                let doc: Doc = match serde_json::from_str(&text) { Ok(d) => d, Err(_) => { toast("备份文件格式不正确"); return; } };
                let first_room = doc.rooms.first().map(|r| r.id.clone()).unwrap_or_default();
                let first_area = doc.rooms.first().and_then(|r| r.areas.first()).map(|a| a.id.clone()).unwrap_or_default();
                commit(move |s| {
                    s.doc = doc;
                    s.active_space = first_room;
                    s.active_area = first_area;
                    s.selected_zone = None;
                    s.view_mode = ViewMode::Room;
                    s.undo.clear(); s.redo.clear();
                    s.ensure_expanded();
                });
                fit_view();
                toast("备份已导入并保存");
            }));
        }
    });

    /* 左栏新建编辑开关 */
    on_id("createToggle", "click", || {
        let open = !with(|s| s.create_open);
        with_m(|s| {
            s.create_open = open;
            if open && s.create_kind.is_empty() {
                s.create_kind = if s.view_mode == ViewMode::Room { "room" } else { "area" }.into();
            }
        });
        render_create_form();
        if open { if let Some(i) = el("newName").dyn_ref::<HtmlInputElement>() { i.focus().ok(); } }
    });
    on_ev(&el("newKind"), "change", |_| {
        with_m(|s| s.create_kind = value_of(&el("newKind")));
        render_create_form();
    });
    on_id("createCancel", "click", || {
        with_m(|s| s.create_open = false);
        render_create_form();
    });
    on_id("createSave", "click", create_node);
    on_ev(&el("newName"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" { e.prevent_default(); create_node(); }
    });

    /* 托盘新建编辑开关 */
    on_id("trayAddBtn", "click", || {
        let open = is_hidden("trayCreateForm");
        set_hidden("trayCreateForm", !open);
        cls_force("trayAddBtn", "is-on", open);
        if open { if let Some(i) = el("trayNewName").dyn_ref::<HtmlInputElement>() { i.focus().ok(); } }
    });
    on_id("trayCreateCancel", "click", || {
        set_hidden("trayCreateForm", true);
        cls_force("trayAddBtn", "is-on", false);
    });
    on_id("trayCreateSave", "click", tray_create_save);
    on_ev(&el("trayNewName"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" { e.prevent_default(); tray_create_save(); }
    });
    on_ev(&el("trayNewCat"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" { e.prevent_default(); tray_create_save(); }
    });

    /* 统一属性检查器：字段编辑 */
    on_ev(&el("propBody"), "change", |e| {
        if let Some(i) = closest(&target(&e), "[data-ifield]") {
            let f = attr(&i, "data-ifield").unwrap_or_default();
            apply_insp_field(&f, value_of(&i));
        }
    });
    on_ev(&el("propBody"), "keydown", |e| {
        let t = target(&e);
        let ke = e.unchecked_ref::<KeyboardEvent>();
        if ke.key() == "Enter" {
            if let Some(i) = closest(&t, "[data-iact='tag-add-zone']") {
                e.prevent_default();
                add_entity_tag("zone", &value_of(&i));
            } else if let Some(i) = closest(&t, "[data-iact='tag-add-item']") {
                e.prevent_default();
                add_entity_tag("item", &value_of(&i));
            }
        }
    });
    on_ev(&el("propBody"), "click", |e| {
        let t = target(&e);
        if let Some(b) = closest(&t, "[data-ztag]") {
            toggle_entity_tag("zone", &attr(&b, "data-ztag").unwrap_or_default());
            return;
        }
        if let Some(b) = closest(&t, "[data-itag]") {
            toggle_entity_tag("item", &attr(&b, "data-itag").unwrap_or_default());
            return;
        }
        let Some(act) = closest(&t, "[data-iact]").and_then(|x| attr(&x, "data-iact")) else { return };
        let id = closest(&t, "[data-id]").and_then(|x| attr(&x, "data-id")).unwrap_or_default();
        match act.as_str() {
            "tag-add-zone-btn" => {
                let v = value_of(&el("propBody").query_selector("[data-iact='tag-add-zone']").ok().flatten().unwrap_or_else(|| el("propBody")));
                add_entity_tag("zone", &v);
            }
            "tag-add-item-btn" => {
                let v = value_of(&el("propBody").query_selector("[data-iact='tag-add-item']").ok().flatten().unwrap_or_else(|| el("propBody")));
                add_entity_tag("item", &v);
            }
            "auto-tag-item" => auto_tags("item"),
            "auto-tag-zone" => auto_tags("zone"),
            "cap+" => {
                let zid = with(|s| s.insp.as_ref().filter(|(k, _)| k == "zone").map(|(_, i)| i.clone())).unwrap_or_default();
                commit(move |s| { for r in s.doc.rooms.iter_mut() { for a in r.areas.iter_mut() { for z in a.zones.iter_mut() { if z.id == zid { z.cap = (z.cap + 1).min(99); } } } } });
            }
            "cap-" => {
                let zid = with(|s| s.insp.as_ref().filter(|(k, _)| k == "zone").map(|(_, i)| i.clone())).unwrap_or_default();
                commit(move |s| { for r in s.doc.rooms.iter_mut() { for a in r.areas.iter_mut() { for z in a.zones.iter_mut() { if z.id == zid && z.cap > 1 { z.cap -= 1; } } } } });
            }
            "enter-area" => {
                let rid = with(|s| s.doc.rooms.iter().find(|r| r.areas.iter().any(|a| a.id == id)).map(|r| r.id.clone())).unwrap_or_default();
                with_m(|s| { s.active_space = rid; s.ensure_expanded(); });
                enter_area(&id);
                set_insp("area", &id);
                render_all(); fit_view();
            }
            "open-item" => { set_insp("item", &id); render_inspector(); }
            "redraw-room" => { let rid = with(|s| s.active_space.clone()); start_redraw("room", &rid); }
            "redraw-area" => start_redraw("area", &id),
            "redraw-zone" => start_redraw("zone", &id),
            "delete-room" => delete_node_confirmed("room", &id),
            "delete-area" => delete_node_confirmed("area", &id),
            "delete-zone" => delete_node_confirmed("zone", &id),
            "clear-zone" => {
                let zid = with(|s| s.insp.as_ref().filter(|(k, _)| k == "zone").map(|(_, i)| i.clone())).unwrap_or_default();
                let n = with(|s| s.doc.items_in(&zid).len());
                if n == 0 { toast("该收纳格没有物品"); return; }
                commit(move |s| {
                    for it in s.doc.items.iter_mut() {
                        if it.zone.as_deref() == Some(zid.as_str()) { it.zone = None; it.area = None; it.space = None; }
                    }
                });
                toast(&format!("{} 件物品已移回托盘", n));
            }
            "photo-upload" => {
                let iid = if id.is_empty() {
                    with(|s| s.insp.as_ref().filter(|(k, _)| k == "item").map(|(_, i)| i.clone())).unwrap_or_default()
                } else { id };
                if iid.is_empty() {
                    toast("请先选中一个物品");
                } else {
                    crate::set_photo_target(Some(iid));
                    if let Some(i) = el("photoInput").dyn_ref::<HtmlInputElement>() { i.click(); }
                }
            }
            "photo-remove" => {
                let iid = with(|s| s.insp.as_ref().filter(|(k, _)| k == "item").map(|(_, i)| i.clone())).unwrap_or_default();
                crate::set_photo_target(None);
                delete_photo(iid);
            }
            "item-back" => {
                let iid = with(|s| s.insp.as_ref().filter(|(k, _)| k == "item").map(|(_, i)| i.clone())).unwrap_or_default();
                if !iid.is_empty() { remove_item(&iid); }
            }
            "item-delete" => {
                let iid = with(|s| s.insp.as_ref().filter(|(k, _)| k == "item").map(|(_, i)| i.clone())).unwrap_or_default();
                let name = with(|s| s.doc.item(&iid).map(|i| i.name.clone())).unwrap_or_default();
                ask_confirm(format!("永久删除「{}」？物品记录可用撤销找回，但照片文件会从 NAS 删除。", name), move || delete_item_permanent(&iid));
            }
            _ => {}
        }
    });

    /* 物品管理页 */
    on_id("itemCreateToggle", "click", || {
        let open = is_hidden("itemCreateForm");
        set_hidden("itemCreateForm", !open);
        cls_force("itemCreateToggle", "is-on", open);
        if open {
            set_value("icName", "");
            set_value("icCat", "");
            set_value("icNote", "");
            render_ic_tags(&[]);
            focus_id("icName");
        }
    });
    on_id("icCancel", "click", || {
        set_hidden("itemCreateForm", true);
        cls_force("itemCreateToggle", "is-on", false);
    });
    on_ev(&el("icName"), "input", |_| { sync_ic_tags(false); });
    on_ev(&el("icCat"), "input", |_| { sync_ic_tags(false); });
    on_ev(&el("icName"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" { e.prevent_default(); ic_create_save(); }
    });
    on_ev(&el("icNote"), "keydown", |e| {
        if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" { e.prevent_default(); ic_create_save(); }
    });
    on_id("icAutoTag", "click", || {
        let n = sync_ic_tags(true);
        let msg = if n > 0 { format!("已按名称匹配 {n} 个标签") } else { "输入名称后自动匹配标签".into() };
        toast(&msg);
    });
    on_ev(&el("icTags"), "click", |e| {
        if let Some(b) = closest(&target(&e), "[data-ic-tag]") {
            let on = b.class_list().contains("on");
            let _ = b.class_list().toggle_with_force("on", !on);
        }
    });
    on_id("icSave", "click", ic_create_save);
    on_id("itemsFilterToggle", "click", || {
        let open = cls_contains("itemsFilterWrap", "open");
        cls_force("itemsFilterWrap", "open", !open);
        cls_force("itemsFilterToggle", "is-on", !open);
    });
    on_ev(&el("itemsSearch"), "input", |_| {
        with_m(|s| s.items_q = value_of(&el("itemsSearch")));
        render_items_view();
    });
    on_ev(&el("itemsCatFilter"), "change", |_| {
        with_m(|s| s.items_cat = value_of(&el("itemsCatFilter")));
        render_items_view();
    });
    on_ev(&el("itemsLocFilter"), "change", |_| {
        with_m(|s| s.items_loc = value_of(&el("itemsLocFilter")));
        render_items_view();
    });
    on_ev(&el("tagFilterRow"), "click", |e| {
        if let Some(b) = closest(&target(&e), "[data-itag-filter]") {
            let t = attr(&b, "data-itag-filter").unwrap_or_default();
            with_m(|s| {
                s.items_tag = if s.items_tag.as_deref() == Some(t.as_str()) { None } else { Some(t) };
            });
            render_items_view();
        }
    });
    on_id("tagMgrToggle", "click", || {
        with_m(|s| s.tag_mgr_open = !s.tag_mgr_open);
        render_items_view();
    });
    on_id("tagNewBtn", "click", || {
        let v = value_of(&el("tagNewInput"));
        if v.trim().is_empty() { return; }
        commit(|s| s.doc.register_tag(&v));
        render_items_view();
    });
    on_ev(&el("tagManagerList"), "click", |e| {
        if let Some(b) = closest(&target(&e), "[data-itag-del]") {
            delete_tag_from_lib(&attr(&b, "data-itag-del").unwrap_or_default());
            render_items_view();
        }
    });
    on_ev(&el("itemsRows"), "click", |e| {
        let t = target(&e);
        if let Some(b) = closest(&t, "[data-iopen]") {
            set_insp("item", &attr(&b, "data-iopen").unwrap_or_default());
            render_inspector();
            render_items_view();
            if narrow() { open_drawer("right"); }
            return;
        }
        if let Some(b) = closest(&t, "[data-idel]") {
            let id = attr(&b, "data-idel").unwrap_or_default();
            let name = with(|s| s.doc.item(&id).map(|i| i.name.clone())).unwrap_or_default();
            ask_confirm(format!("永久删除「{}」？照片文件会一并从 NAS 删除。", name), move || {
                let ids = vec![id.clone()];
                delete_photo(id);
                commit(move |s| {
                    s.doc.items.retain(|i| !ids.contains(&i.id));
                    s.items_sel.retain(|i| !ids.contains(i));
                });
                toast("物品已删除");
            });
        }
    });
    on_id("itemsCheckAll", "change", || {
        let on = el("itemsCheckAll").unchecked_ref::<HtmlInputElement>().checked();
        with_m(|s| {
            if on {
                let q = s.items_q.trim().to_lowercase();
                for it in &s.doc.items {
                    if !q.is_empty() && !format!("{} {} {}", it.name, it.cat, it.note).to_lowercase().contains(&q) { continue; }
                    if !s.items_cat.is_empty() && it.cat != s.items_cat { continue; }
                    if s.items_loc == "tray" && it.zone.is_some() { continue; }
                    if s.items_loc == "placed" && it.zone.is_none() { continue; }
                    if let Some(t) = &s.items_tag { if !it.tags.contains(t) { continue; } }
                    if !s.items_sel.contains(&it.id) { s.items_sel.push(it.id.clone()); }
                }
            } else { s.items_sel.clear(); }
        });
        render_items_view();
    });
    on_ev(&el("itemsRows"), "change", |e| {
        let t = target(&e);
        if let Some(cb) = closest(&t, "[data-icheck]") {
            let id = attr(&cb, "data-icheck").unwrap_or_default();
            let on = cb.unchecked_ref::<HtmlInputElement>().checked();
            with_m(|s| {
                if on { if !s.items_sel.contains(&id) { s.items_sel.push(id); } }
                else { s.items_sel.retain(|x| x != &id); }
            });
            render_items_view();
        } else if closest(&t, "#itemsCheckAll").is_some() {
            let on = el("itemsCheckAll").unchecked_ref::<HtmlInputElement>().checked();
            with_m(|s| {
                if on {
                    let q = s.items_q.trim().to_lowercase();
                    for it in &s.doc.items {
                        if !q.is_empty() && !format!("{} {} {}", it.name, it.cat, it.note).to_lowercase().contains(&q) { continue; }
                        if !s.items_cat.is_empty() && it.cat != s.items_cat { continue; }
                        if s.items_loc == "tray" && it.zone.is_some() { continue; }
                        if s.items_loc == "placed" && it.zone.is_none() { continue; }
                        if let Some(t) = &s.items_tag { if !it.tags.contains(t) { continue; } }
                        if !s.items_sel.contains(&it.id) { s.items_sel.push(it.id.clone()); }
                    }
                } else { s.items_sel.clear(); }
            });
            render_items_view();
        }
    });
    on_id("itemsBatchExit", "click", || {
        with_m(|s| s.items_sel.clear());
        render_items_view();
    });
    on_id("itemsBatchTray", "click", || {
        let sel = with(|s| s.items_sel.clone());
        commit(move |s| {
            for it in s.doc.items.iter_mut() {
                if sel.contains(&it.id) { it.zone = None; it.area = None; it.space = None; }
            }
            s.items_sel.clear();
        });
        toast("已移回待收纳托盘");
    });
    on_id("itemsBatchPlace", "click", || {
        let sel = with(|s| s.items_sel.clone());
        let zid = value_of(&el("itemsBatchZone"));
        if zid.is_empty() { toast("先选择目标收纳格"); return; }
        let mut placed = 0;
        let mut full = 0;
        commit(move |s| {
            let Some((rid, aid)) = zone_parents(s, &zid) else { return };
            for id in &sel {
                let cap = s.zone(&zid).map(|z| z.cap as usize).unwrap_or(0);
                let used = s.zone(&zid).map(|z| s.doc.items_in(&z.id).len()).unwrap_or(0);
                if used >= cap { full += 1; continue; }
                if let Some(it) = s.doc.item_mut(id) {
                    it.space = Some(rid.clone()); it.area = Some(aid.clone()); it.zone = Some(zid.clone());
                    placed += 1;
                }
            }
            s.items_sel.clear();
        });
        toast(&format!("已放入 {} 件{}", placed, if full > 0 { format!("，{} 件容量满跳过", full) } else { String::new() }));
    });
    on_id("itemsBatchDel", "click", || {
        let sel = with(|s| s.items_sel.clone());
        if sel.is_empty() { return; }
        ask_confirm(format!("永久删除 {} 件物品？照片文件会一并从 NAS 删除。", sel.len()), move || {
            for id in &sel { delete_photo(id.clone()); }
            commit(move |s| {
                s.doc.items.retain(|i| !sel.contains(&i.id));
                s.items_sel.clear();
            });
            toast("物品已删除");
        });
    });
}

thread_local! {
    static USERS: RefCell<Vec<(String, String, bool)>> = const { RefCell::new(vec![]) };
}

pub fn users_list() -> Vec<(String, String, bool)> {
    USERS.with(|u| u.borrow().clone())
}

fn refresh_users() {
    spawn_local(async move {
        let Ok(r) = JsFuture::from(win().fetch_with_str("/api/users")).await.and_then(|v| v.dyn_into::<Response>().map_err(|_| JsValue::NULL)) else { return };
        let Ok(p) = r.text() else { return };
        let Ok(txt) = JsFuture::from(p).await.ok().and_then(|v| v.as_string()).ok_or(()) else { return };
        let v: serde_json::Value = serde_json::from_str(&txt).unwrap_or(serde_json::Value::Null);
        if let Some(arr) = v.get("users").and_then(|x| x.as_array()) {
            USERS.with(|u| *u.borrow_mut() = arr.iter().filter_map(|x| {
                Some((x.get("id")?.as_str()?.to_string(), x.get("username")?.as_str()?.to_string(), x.get("admin")?.as_bool().unwrap_or(false)))
            }).collect());
            if with(|s| s.user_panel == 2) { render_user_menu(); }
            if with(|s| s.settings_open && s.settings_tab == 1) { render_settings(); }
        }
    });
}
