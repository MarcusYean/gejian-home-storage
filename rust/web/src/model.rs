//! 数据模型：房间(1) › 区域 / 柜体轮廓(2) › 区域内划分的收纳格(3)。
//! 该结构经 serde 直接序列化，与服务端 `/api/state` 的 JSON 一一对应。
use serde::{Deserialize, Serialize};

pub type Pt = (f64, f64);

/// 平面矩形（仅用于几何计算，不参与序列化）
#[derive(Clone, Copy, Debug)]
pub struct R {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl R {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> R {
        R { x, y, w, h }
    }
}

/// 轮廓：矩形或异形多边形
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Shape {
    Rect { x: f64, y: f64, w: f64, h: f64 },
    Poly { pts: Vec<Pt> },
}

impl Shape {
    pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Shape {
        Shape::Rect { x, y, w, h }
    }
    pub fn poly(pts: Vec<Pt>) -> Shape {
        Shape::Poly { pts }
    }
    pub fn is_poly(&self) -> bool {
        matches!(self, Shape::Poly { .. })
    }
    /// 以数值尺寸（世界坐标）重设形状：矩形直接替换，异形按包围盒等比缩放平移
    pub fn with_bbox(&self, r: R) -> Shape {
        match self {
            Shape::Rect { .. } => Shape::rect(r.x, r.y, r.w, r.h),
            Shape::Poly { pts } => {
                let old = self.bbox();
                let sx = if old.w > 0.1 { r.w / old.w } else { 1.0 };
                let sy = if old.h > 0.1 { r.h / old.h } else { 1.0 };
                let scaled: Vec<Pt> = pts.iter().map(|p| (r.x + (p.0 - old.x) * sx, r.y + (p.1 - old.y) * sy)).collect();
                Shape::poly(scaled)
            }
        }
    }
    pub fn bbox(&self) -> R {
        match self {
            Shape::Rect { x, y, w, h } => R::new(*x, *y, *w, *h),
            Shape::Poly { pts } => {
                let mut r = R::new(f64::INFINITY, f64::INFINITY, 0.0, 0.0);
                for p in pts {
                    r.x = r.x.min(p.0);
                    r.y = r.y.min(p.1);
                }
                let mut x1 = f64::NEG_INFINITY;
                let mut y1 = f64::NEG_INFINITY;
                for p in pts {
                    x1 = x1.max(p.0);
                    y1 = y1.max(p.1);
                }
                r.w = (x1 - r.x).max(0.0);
                r.h = (y1 - r.y).max(0.0);
                r
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub cap: u32,
    pub tags: Vec<String>,
    pub note: String,
    pub shape: Shape,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub id: String,
    pub pts: Vec<Pt>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Area {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// 区域自身的边界（进入区域后画布上显示的轮廓）
    pub outline: Shape,
    /// 该区域在房间概览中的位置
    pub room_shape: Shape,
    pub zones: Vec<Zone>,
    pub notes: Vec<Note>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub outline: Shape,
    pub areas: Vec<Area>,
    pub notes: Vec<Note>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub cat: String,
    #[serde(default)]
    pub space: Option<String>,
    #[serde(default)]
    pub area: Option<String>,
    #[serde(default)]
    pub zone: Option<String>,
    /// 照片文件是否存在（文件本体存在服务端数据目录）
    #[serde(default)]
    pub photo: bool,
    /// 照片版本号，用于让浏览器在更换照片后立即刷新
    #[serde(default)]
    pub photo_v: u64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub note: String,
}

/// 需要持久化的全部业务数据
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Doc {
    pub rooms: Vec<Room>,
    pub items: Vec<Item>,
    /// 用户维护的标签库
    #[serde(default)]
    pub tags: Vec<String>,
}

pub const CELL_TYPES: &[(&str, &str)] = &[
    ("tatami", "榻榻米格"),
    ("shelf", "置物格"),
    ("rack", "层板格"),
    ("drawer", "抽屉格"),
    ("open", "开放格"),
    ("reserve", "预留格"),
    ("closet", "挂衣格"),
    ("box", "储物格"),
    ("custom", "自定义格"),
];

pub const AREA_KINDS: &[(&str, &str)] = &[
    ("tatami", "榻榻米"),
    ("closet", "衣柜"),
    ("shelf", "置物架"),
    ("rack", "货架"),
    ("cabinet", "柜体"),
    ("drawer", "抽屉柜"),
    ("open", "开放格墙"),
    ("box", "储物箱组"),
    ("custom", "自定义区域"),
];

pub fn cell_type(k: &str) -> &'static str {
    CELL_TYPES.iter().find(|p| p.0 == k).map(|p| p.1).unwrap_or("自定义格")
}

pub fn area_kind(k: &str) -> &'static str {
    AREA_KINDS.iter().find(|p| p.0 == k).map(|p| p.1).unwrap_or("自定义区域")
}

impl Doc {
    pub fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == id)
    }
    pub fn room_mut(&mut self, id: &str) -> Option<&mut Room> {
        self.rooms.iter_mut().find(|r| r.id == id)
    }
    pub fn items_in(&self, zone: &str) -> Vec<&Item> {
        self.items.iter().filter(|i| i.zone.as_deref() == Some(zone)).collect()
    }
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }
    /// 全部已维护/已使用标签（去重排序）
    pub fn all_tags(&self) -> Vec<String> {
        let mut set: std::collections::BTreeSet<String> = self.tags.iter().cloned().collect();
        for i in &self.items {
            for t in &i.tags {
                if !t.trim().is_empty() {
                    set.insert(t.clone());
                }
            }
        }
        set.into_iter().collect()
    }
    /// 注册标签到标签库
    pub fn register_tag(&mut self, t: &str) {
        let t = t.trim();
        if !t.is_empty() && !self.tags.iter().any(|x| x == t) {
            self.tags.push(t.to_string());
        }
    }
    /// 定位某个收纳格所在的房间与区域
    pub fn locate(&self, zone: &str) -> Option<(&Room, &Area, &Zone)> {
        for r in &self.rooms {
            for a in &r.areas {
                if let Some(z) = a.zones.iter().find(|z| z.id == zone) {
                    return Some((r, a, z));
                }
            }
        }
        None
    }
}
