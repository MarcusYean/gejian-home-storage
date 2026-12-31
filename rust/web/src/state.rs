//! 界面状态：业务数据(doc) + 当前视图、工具、图层、撤销栈等。
use crate::model::Doc;
use crate::seed;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Room,
    Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppView {
    Canvas,
    Items,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub key: &'static str,
    pub name: &'static str,
    pub visible: bool,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub doc: Doc,
    pub active_space: String,
    pub active_area: String,
    pub selected_zone: Option<String>,
    pub area_view: bool,
}

pub struct State {
    pub doc: Doc,
    pub active_space: String,
    pub active_area: String,
    pub selected_zone: Option<String>,
    pub view_mode: ViewMode,
    pub armed: Option<String>,
    pub expanded_rooms: HashMap<String, bool>,
    pub expanded_areas: HashMap<String, bool>,
    pub tool: String,
    pub snap: bool,
    pub grid: bool,
    pub layers: Vec<Layer>,
    pub dark: bool,
    pub undo: Vec<String>,
    pub redo: Vec<String>,
    pub view: View,
    /// 批量管理模式（UI 态，不进撤销快照）
    pub batch: bool,
    pub batch_sel: Vec<(String, String)>,
    /// 树内正在重命名的节点 (kind, id)
    pub rename: Option<(String, String)>,
    /// 托盘物品批量模式
    pub item_batch: bool,
    pub item_sel: Vec<String>,
    /// 轮廓重绘目标 (kind, id)：room=房间轮廓 / area=区域边界 / zone=收纳格形状
    pub redraw: Option<(String, String)>,
    /* ---- v2：双视图 / 统一属性检查器 / 物品页 ---- */
    pub app_view: AppView,
    /// 右侧属性检查器当前选中 (kind: room|area|zone|item, id)
    pub insp: Option<(String, String)>,
    pub items_q: String,
    pub items_cat: String,
    pub items_loc: String,
    pub items_tag: Option<String>,
    pub items_sel: Vec<String>,
    pub tag_mgr_open: bool,
    pub auth: Option<(String, String, bool)>, // (id, username, admin)
    pub create_open: bool,
    pub create_kind: String,
    pub user_panel: u8, // 0=菜单 1=改密 2=用户管理
    pub settings_open: bool,
    pub settings_tab: u8, // 0=账号 1=用户管理 2=偏好与数据
    pub settings_sub: Option<String>, // 管理员重置某用户密码时对应的 uid
}

pub const BASE_W: f64 = 1040.0;
pub const BASE_H: f64 = 660.0;
pub const RATIO: f64 = BASE_H / BASE_W;

impl State {
    pub fn new() -> State {
        State {
            doc: seed::seed(),
            active_space: "bedroom".into(),
            active_area: "a_tatami".into(),
            selected_zone: Some("z_t1".into()),
            view_mode: ViewMode::Area,
            armed: None,
            expanded_rooms: HashMap::from([("bedroom".to_string(), true)]),
            expanded_areas: HashMap::from([("a_tatami".to_string(), true)]),
            tool: "select".into(),
            snap: true,
            grid: true,
            layers: vec![
                Layer { key: "outline", name: "空间轮廓", visible: true, locked: false },
                Layer { key: "dividers", name: "分区隔板", visible: true, locked: false },
                Layer { key: "items", name: "物品", visible: true, locked: false },
                Layer { key: "notes", name: "标注", visible: true, locked: false },
            ],
            dark: false,
            undo: vec![],
            redo: vec![],
            view: View { x: 0.0, y: 0.0, w: BASE_W, h: BASE_H },
            batch: false,
            batch_sel: vec![],
            rename: None,
            item_batch: false,
            item_sel: vec![],
            redraw: None,
            app_view: AppView::Canvas,
            insp: None,
            items_q: String::new(),
            items_cat: String::new(),
            items_loc: "all".into(),
            items_tag: None,
            items_sel: vec![],
            tag_mgr_open: false,
            auth: None,
            create_open: false,
            create_kind: String::new(),
            user_panel: 0,
            settings_open: false,
            settings_tab: 0,
            settings_sub: None,
        }
    }

    pub fn room(&self) -> Option<&crate::model::Room> {
        self.doc.room(&self.active_space).or_else(|| self.doc.rooms.first())
    }
    pub fn area(&self) -> Option<&crate::model::Area> {
        let r = self.room()?;
        r.areas.iter().find(|a| a.id == self.active_area).or_else(|| r.areas.first())
    }
    pub fn room_mut(&mut self) -> Option<&mut crate::model::Room> {
        let idx = self.doc.rooms.iter().position(|r| r.id == self.active_space).unwrap_or(0);
        self.doc.rooms.get_mut(idx)
    }
    pub fn area_mut(&mut self) -> Option<&mut crate::model::Area> {
        let id = self.active_area.clone();
        let r = self.room_mut()?;
        match r.areas.iter().position(|a| a.id == id) {
            Some(p) => r.areas.get_mut(p),
            None => r.areas.first_mut(),
        }
    }
    pub fn zone(&self, id: &str) -> Option<&crate::model::Zone> {
        self.doc.rooms.iter()
            .flat_map(|r| r.areas.iter())
            .flat_map(|a| a.zones.iter())
            .find(|z| z.id == id)
    }
    pub fn sel_zone_mut(&mut self) -> Option<&mut crate::model::Zone> {
        let id = self.selected_zone.clone()?;
        self.area_mut()?.zones.iter_mut().find(|z| z.id == id)
    }
    pub fn sel(&self) -> Option<&crate::model::Zone> {
        self.selected_zone.as_deref().and_then(|id| self.zone(id))
    }
    pub fn layer(&self, key: &str) -> &Layer {
        self.layers.iter().find(|l| l.key == key).expect("layer")
    }
    pub fn layer_mut(&mut self, key: &str) -> &mut Layer {
        self.layers.iter_mut().find(|l| l.key == key).expect("layer")
    }
    pub fn outline(&self) -> crate::model::Shape {
        match self.view_mode {
            ViewMode::Room => self.room().map(|r| r.outline.clone()).unwrap_or(crate::model::Shape::rect(60.0, 60.0, 920.0, 540.0)),
            ViewMode::Area => self.area().map(|a| a.outline.clone()).unwrap_or(crate::model::Shape::rect(60.0, 60.0, 920.0, 540.0)),
        }
    }
    pub fn tray(&self) -> Vec<&crate::model::Item> {
        self.doc.items.iter().filter(|i| i.zone.is_none()).collect()
    }
    pub fn area_item_count(&self, area: &str) -> usize {
        self.doc.items.iter().filter(|i| i.area.as_deref() == Some(area)).count()
    }
    pub fn ensure_expanded(&mut self) {
        self.expanded_rooms.insert(self.active_space.clone(), true);
        self.expanded_areas.insert(self.active_area.clone(), true);
    }
    /// 撤销 / 重做用的快照（JSON 字符串）
    pub fn snapshot(&self) -> String {
        let s = Snapshot {
            doc: self.doc.clone(),
            active_space: self.active_space.clone(),
            active_area: self.active_area.clone(),
            selected_zone: self.selected_zone.clone(),
            area_view: self.view_mode == ViewMode::Area,
        };
        serde_json::to_string(&s).unwrap_or_default()
    }
    pub fn restore(&mut self, json: &str) {
        if let Ok(s) = serde_json::from_str::<Snapshot>(json) {
            self.doc = s.doc;
            self.active_space = s.active_space;
            self.active_area = s.active_area;
            self.selected_zone = s.selected_zone;
            self.view_mode = if s.area_view { ViewMode::Area } else { ViewMode::Room };
            self.ensure_expanded();
        }
    }
    /// 仅持久化业务数据
    pub fn doc_json(&self) -> String {
        serde_json::to_string(&self.doc).unwrap_or_else(|_| "{}".into())
    }
}
