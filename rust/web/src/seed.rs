//! 示例数据：6 个房间 / 19 个区域，与原型保持一致，用于首次打开时展示完整层级。
use crate::model::*;

const CATS: &[(&str, &[&str])] = &[
    ("布艺", &["被褥", "床品", "床单", "被套", "毛毯", "毛巾", "抱枕", "枕", "围巾", "大衣", "衣物", "羽绒", "毛衣", "衬衫", "睡衣", "袜子", "手套", "裤", "裙", "帽子", "布"]),
    ("书籍", &["绘本", "书", "文件", "证件", "杂志", "画册", "说明书", "笔记本", "资料", "合同", "票据"]),
    ("箱包", &["行李箱", "收纳箱", "收纳袋", "相机包", "杂物箱", "购物袋", "背包", "手提袋", "书包", "包"]),
    ("日用", &["香薰", "蜡烛", "收纳篮", "药盒", "茶具", "雨具", "伞", "餐具", "杯具", "保温杯", "保鲜", "餐盘", "锅", "洗漱", "纸巾", "清洁", "牙"]),
    ("装备", &["露营", "工具盒", "折叠椅", "护具", "瑜伽垫", "运动", "拖把", "扫帚", "吸尘器", "园艺", "帐篷", "钓"]),
    ("电子", &["数据线", "电池", "充电", "移动硬盘", "遥控器", "机顶盒", "耳机", "键盘", "鼠标", "电脑", "手机", "插线板", "U盘", "硬盘", "充电器"]),
    ("装饰", &["相框", "摆件", "装饰", "纪念品", "花瓶", "挂画", "玩偶", "手办"]),
    ("玩具", &["玩具", "扑克牌", "积木", "拼图", "棋", "娃娃", "乐高"]),
];

pub fn guess_cat(n: &str) -> &'static str {
    for (k, ws) in CATS {
        if ws.iter().any(|w| n.contains(w)) {
            return k;
        }
    }
    "其他"
}

/// 根据名称与类别自动识别多个标签。
/// 规则覆盖：品类、季节、材质、场景、功能、人群，单件物品可同时命中多个维度。
pub fn guess_tags(name: &str, cat: &str) -> Vec<String> {
    let rules: &[(&str, &[&str])] = &[
        /* --- 品类 --- */
        ("床品", &["被褥", "被子", "羽绒被", "棉被", "蚕丝被", "夏凉被", "床品", "床单", "被套", "抱枕", "毛毯", "枕", "床垫", "蚊帐"]),
        ("衣物", &["大衣", "衣物", "羽绒服", "毛衣", "衬衫", "袜子", "手套", "围巾", "睡衣", "运动服", "T恤", "卫衣", "外套", "裤子", "牛仔裤", "裙子", "内衣", "衣服"]),
        ("鞋帽", &["鞋", "靴", "拖鞋", "帽子", "棒球帽", "围脖"]),
        ("书册", &["绘本", "图书", "书籍", "书", "画册", "杂志", "说明书", "笔记本", "教材", "字典", "漫画"]),
        ("证件", &["证件", "合同", "文件", "票据", "保修卡", "护照", "身份证", "户口", "发票", "档案", "资料"]),
        ("箱包", &["行李箱", "收纳箱", "收纳袋", "相机包", "购物袋", "背包", "双肩包", "书包", "手提包", "通勤包", "旅行包"]),
        ("收纳", &["收纳", "整理箱", "储物", "分隔盒", "置物架", "挂钩", "衣架"]),
        ("厨具", &["餐具", "杯具", "茶具", "保鲜", "餐盘", "锅", "碗", "筷子", "刀具", "砧板", "水壶", "保温杯", "咖啡", "烘焙"]),
        ("日化", &["香薰", "蜡烛", "药盒", "洗漱", "清洁", "纸巾", "洗衣", "沐浴", "洗发", "牙膏", "化妆品", "护肤品", "毛巾", "消毒"]),
        ("医药", &["药", "体温计", "创可贴", "急救", "保健品", "维生素"]),
        ("工具", &["工具盒", "工具", "螺丝刀", "扳手", "胶带", "剪刀", "针线", "维修", "五金", "电工"]),
        ("电子", &["数据线", "电池", "充电", "移动硬盘", "遥控器", "机顶盒", "耳机", "键盘", "鼠标", "电脑", "手机", "插线板", "U盘", "硬盘", "显示器", "平板", "相机"]),
        ("线材", &["数据线", "充电线", "电源线", "网线", "HDMI", "转接头", "适配器", "插线板"]),
        ("运动", &["护具", "瑜伽垫", "运动", "跑步", "健身", "哑铃", "球", "骑行", "游泳"]),
        ("户外", &["露营", "折叠椅", "帐篷", "睡袋", "登山", "钓", "野餐", "徒步", "户外"]),
        ("装饰", &["相框", "摆件", "装饰", "纪念品", "花瓶", "挂画", "绿植", "摆花", "彩灯"]),
        ("玩具", &["玩具", "扑克牌", "积木", "拼图", "棋", "娃娃", "乐高", "手办", "模型", "桌游"]),
        ("文具", &["笔", "本子", "便签", "文件夹", "订书机", "胶带纸", "画纸", "颜料", "文具"]),
        ("清洁", &["拖把", "扫帚", "吸尘器", "抹布", "刷子", "垃圾袋", "清洁剂", "除垢"]),
        /* --- 季节 / 材质 / 功能 --- */
        ("冬装", &["羽绒", "棉服", "毛毯", "围巾", "手套", "保暖", "加绒", "羊毛", "冬季", "冬"]),
        ("夏装", &["凉席", "夏凉", "短袖", "防晒", "夏季", "风扇", "蚊帐", "冰"]),
        ("换季", &["换季", "过季", "反季", "压缩袋"]),
        ("棉麻", &["棉", "麻", "毛巾", "床单", "被褥", "抱枕"]),
        ("皮革", &["皮", "真皮", "皮革", "皮包", "皮鞋"]),
        ("木质", &["木", "竹", "藤", "实木"]),
        ("金属", &["不锈钢", "铁", "铝", "铜", "金属", "钢"]),
        ("纸质", &["纸", "书", "文件", "票据", "证件", "画册", "杂志", "说明书"]),
        ("玻璃", &["玻璃", "杯", "花瓶", "镜子"]),
        ("易碎", &["玻璃", "瓷", "陶瓷", "杯", "碗", "花瓶", "相框", "易碎"]),
        ("保暖", &["保温", "保暖", "羽绒", "羊毛", "毛毯", "被褥", "热"]),
        ("防潮", &["防潮", "干燥剂", "除湿", "密封", "压缩袋", "真空"]),
        ("便携", &["便携", "旅行", "折叠", "随身", "迷你", "车载", "户外"]),
        ("贵重", &["证件", "合同", "护照", "相机", "电脑", "首饰", "手表", "保修卡", "硬盘"]),
        /* --- 场景 / 人群 --- */
        ("卧室", &["床", "被", "枕", "睡衣", "衣柜", "卧室"]),
        ("厨房", &["厨", "锅", "碗", "餐", "茶", "保鲜", "杯", "筷", "咖啡", "烘焙"]),
        ("卫浴", &["洗漱", "牙刷", "牙膏", "沐浴", "洗发", "毛巾", "浴巾", "马桶", "卫浴"]),
        ("书房", &["书", "文具", "文件", "笔记本", "电脑", "办公", "书桌"]),
        ("办公", &["办公", "文件", "合同", "票据", "文具", "电脑", "键盘", "鼠标"]),
        ("旅行", &["旅行", "行李箱", "护照", "出差", "登机", "洗漱包", "便携"]),
        ("儿童", &["儿童", "宝宝", "婴儿", "绘本", "玩具", "积木", "奶瓶", "尿不湿", "乐高"]),
        ("宠物", &["宠物", "猫", "狗", "猫粮", "狗粮", "猫砂", "牵引绳"]),
        ("车用", &["车载", "车用", "后备箱", "行车", "驾照"]),
    ];
    let mut out: Vec<String> = Vec::new();
    for (tag, ws) in rules {
        if ws.iter().any(|w| name.contains(w)) && !out.iter().any(|t| t == tag) {
            out.push(tag.to_string());
        }
    }
    if !cat.is_empty() && cat != "其他" && !out.iter().any(|t| t == cat) {
        out.push(cat.to_string());
    }
    out.truncate(8);
    out
}

fn item(n: &str, room: &str, area: &str, zone: &str) -> Item {
    let cat = guess_cat(n).to_string();
    let tags = guess_tags(n, &cat);
    Item {
        id: format!("it_{}", n_id()),
        name: n.to_string(),
        cat,
        space: Some(room.to_string()),
        area: Some(area.to_string()),
        zone: Some(zone.to_string()),
        photo: false,
        photo_v: 0,
        tags,
        note: String::new(),
    }
}

fn tray_item(n: &str) -> Item {
    let cat = guess_cat(n).to_string();
    let tags = guess_tags(n, &cat);
    Item { id: format!("it_{}", n_id()), name: n.to_string(), cat, space: None, area: None, zone: None, photo: false, photo_v: 0, tags, note: String::new() }
}

fn n_id() -> usize {
    use std::cell::Cell;
    thread_local! { static N: Cell<usize> = Cell::new(1000); }
    N.with(|n| {
        let v = n.get() + 1;
        n.set(v);
        v
    })
}

fn z(id: &str, name: &str, kind: &str, x: f64, y: f64, w: f64, h: f64, cap: u32, tags: &[&str], note: &str) -> Zone {
    Zone { id: id.to_string(), name: name.to_string(), kind: kind.to_string(), cap, tags: tags.iter().map(|s| s.to_string()).collect(), note: note.to_string(), shape: Shape::rect(x, y, w, h) }
}

/// 行优先的等分网格；`names[i]` 中的物品依次放进第 i 个格子
fn grid(room: &str, area: &str, cols: usize, rows: usize, prefix: &str, kind: &str, cap: u32, names: &[&[&str]]) -> (Vec<Zone>, Vec<Item>) {
    let (gap, x0, y0, tw, th) = (14.0, 80.0, 80.0, 880.0, 520.0);
    let cw = (tw - gap * (cols as f64 - 1.0)) / cols as f64;
    let rh = (th - gap * (rows as f64 - 1.0)) / rows as f64;
    let mut zones = Vec::new();
    let mut items = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let id = format!("{}_z{}", area, i + 1);
            zones.push(z(&id, &format!("{} {}", prefix, i + 1), kind, x0 + c as f64 * (cw + gap), y0 + r as f64 * (rh + gap), cw, rh, cap, &[], ""));
            if let Some(ns) = names.get(i) {
                for n in ns.iter() {
                    items.push(item(n, room, area, &id));
                }
            }
        }
    }
    (zones, items)
}

fn area(id: &str, name: &str, kind: &str, room_shape: Shape, zones: Vec<Zone>, notes: Vec<Note>) -> Area {
    Area { id: id.into(), name: name.into(), kind: kind.into(), outline: Shape::rect(60.0, 60.0, 920.0, 540.0), room_shape, zones, notes, lines: vec![] }
}

fn room(id: &str, name: &str, outline: Shape, areas: Vec<Area>) -> Room {
    Room { id: id.into(), name: name.into(), outline, areas, notes: vec![], lines: vec![] }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Shape {
    Shape::rect(x, y, w, h)
}

pub fn seed() -> Doc {
    let rect_outline = || rect(60.0, 60.0, 920.0, 540.0);
    let mut items: Vec<Item> = Vec::new();

    // 主卧 · 榻榻米（手工划分的 6 个格子）
    let tz = vec![
        z("z_t1", "换季被褥格", "box", 80.0, 80.0, 400.0, 230.0, 12, &["换季"], "地台南侧，换季物品统一归置。"),
        z("z_t2", "床品格", "box", 496.0, 80.0, 220.0, 230.0, 10, &["布艺"], ""),
        z("z_t3", "行李箱格", "box", 732.0, 80.0, 228.0, 230.0, 6, &["箱包"], ""),
        z("z_t4", "抽屉格 A", "drawer", 80.0, 326.0, 280.0, 254.0, 8, &["小件"], ""),
        z("z_t5", "开放格", "open", 376.0, 326.0, 280.0, 254.0, 10, &["大件"], ""),
        z("z_t6", "预留区", "reserve", 672.0, 326.0, 288.0, 254.0, 12, &["待规划"], "暂不分配用途，留出后续调整余地。"),
    ];
    for (zi, ns) in [("z_t1", &["换季被褥", "羽绒收纳袋", "备用床品"][..]), ("z_t2", &["床品四件套", "备用毛巾", "抱枕套"][..]), ("z_t3", &["24 寸行李箱", "旅行收纳袋"][..]), ("z_t4", &["内衣袜子", "围巾手套"][..]), ("z_t5", &["瑜伽垫", "折叠椅", "儿童玩具"][..])] {
        for n in ns {
            items.push(item(n, "bedroom", "a_tatami", zi));
        }
    }
    let tatami = area("a_tatami", "榻榻米", "tatami", rect(80.0, 80.0, 420.0, 250.0), tz, vec![Note { id: "n_t1".into(), x: 660.0, y: 612.0, text: "门洞 · 预留 80 cm 通道".into() }]);

    let mut add = |room: &'static str, area: &'static str, cols: usize, rows: usize, prefix: &str, kind: &str, cap: u32, names: &[&[&str]]| -> Vec<Zone> {
        let (zs, mut its) = grid(room, area, cols, rows, prefix, kind, cap, names);
        items.append(&mut its);
        zs
    };
    let bedroom = room(
        "bedroom",
        "主卧",
        rect_outline(),
        vec![
            tatami,
            area("a_wardrobe", "衣柜", "closet", rect(516.0, 80.0, 220.0, 250.0), add("bedroom", "a_wardrobe", 2, 3, "衣柜格", "closet", 8, &[&["长款大衣", "外套"], &["毛衣"], &["衬衫"], &["内衣"], &["围巾"], &[]]), vec![]),
            area("a_shelfwall", "置物架墙", "shelf", rect(752.0, 80.0, 208.0, 250.0), add("bedroom", "a_shelfwall", 1, 5, "架列", "shelf", 14, &[&["常读绘本", "香薰"], &["相框摆件"], &["收纳篮"], &["药盒"], &[]]), vec![]),
            area("a_bedside", "床头抽屉柜", "drawer", rect(80.0, 346.0, 880.0, 254.0), add("bedroom", "a_bedside", 4, 1, "抽屉", "drawer", 8, &[&["证件文件", "数据线"], &["备用电池"], &["签字笔"], &[]]), vec![]),
        ],
    );
    let living = room(
        "living",
        "客厅",
        rect_outline(),
        vec![
            area("a_tvcab", "电视柜", "cabinet", rect(80.0, 80.0, 480.0, 250.0), add("living", "a_tvcab", 3, 2, "柜格", "open", 8, &[&["机顶盒", "游戏手柄"], &["备用遥控器"], &["桌布"], &["蜡烛"], &["扑克牌"], &[]]), vec![]),
            area("a_bookcase", "开放书架", "shelf", rect(576.0, 80.0, 384.0, 250.0), add("living", "a_bookcase", 2, 3, "书格", "shelf", 12, &[&["画册"], &["旅行纪念品"], &["相框"], &["杂志"], &["文件盒"], &[]]), vec![]),
            area("a_sofa", "沙发下收纳", "box", rect(80.0, 346.0, 880.0, 254.0), add("living", "a_sofa", 3, 1, "收纳箱", "box", 10, &[&["毛毯", "折叠收纳箱"], &["儿童绘本"], &[]]), vec![]),
        ],
    );
    let kitchen = room(
        "kitchen",
        "厨房",
        rect_outline(),
        vec![
            area("a_wallcab", "吊柜", "cabinet", rect(80.0, 80.0, 540.0, 250.0), add("kitchen", "a_wallcab", 2, 2, "吊柜格", "rack", 10, &[&["备用餐盘", "茶具套装"], &["干货罐"], &["保鲜盒"], &[]]), vec![]),
            area("a_spice", "调料架", "rack", rect(636.0, 80.0, 324.0, 250.0), add("kitchen", "a_spice", 1, 4, "层板", "rack", 12, &[&["香料罐"], &["酱料瓶"], &["油壶"], &[]]), vec![]),
            area("a_basecab", "地柜", "cabinet", rect(80.0, 346.0, 880.0, 254.0), add("kitchen", "a_basecab", 4, 1, "地柜格", "drawer", 9, &[&["保鲜袋", "厨房纸巾"], &["汤锅"], &["烘焙模具"], &["清洁海绵"]]), vec![]),
        ],
    );
    let entry = room(
        "entry",
        "玄关",
        rect_outline(),
        vec![
            area("a_shoes", "鞋柜", "cabinet", Shape::poly(vec![(80.0, 80.0), (500.0, 80.0), (500.0, 380.0), (340.0, 380.0), (340.0, 600.0), (80.0, 600.0)]), add("entry", "a_shoes", 2, 3, "鞋格", "rack", 10, &[&["拖鞋", "鞋油"], &["运动鞋"], &["雨靴"], &["鞋刷"], &["备用鞋带"], &[]]), vec![]),
            area("a_coat", "挂衣区", "closet", rect(516.0, 80.0, 444.0, 240.0), add("entry", "a_coat", 2, 2, "挂衣格", "closet", 8, &[&["外套"], &["通勤包"], &["围巾"], &[]]), vec![]),
            area("a_bench", "换鞋凳", "box", rect(516.0, 336.0, 444.0, 264.0), add("entry", "a_bench", 2, 2, "凳内格", "box", 6, &[&["购物袋"], &["折叠伞"], &[], &[]]), vec![]),
        ],
    );
    let study = room(
        "study",
        "书房",
        rect_outline(),
        vec![
            area("a_books", "书架墙", "shelf", rect(80.0, 80.0, 560.0, 330.0), add("study", "a_books", 3, 3, "书格", "shelf", 14, &[&["专业书"], &["笔记本"], &["文件盒"], &["画册"], &["工具书"], &["归档文件"], &["杂志"], &[], &[]]), vec![]),
            area("a_files", "文件柜", "cabinet", rect(656.0, 80.0, 304.0, 330.0), add("study", "a_files", 1, 4, "文件格", "open", 8, &[&["合同"], &["发票"], &["说明书"], &[]]), vec![]),
            area("a_desk", "书桌抽屉", "drawer", rect(80.0, 426.0, 880.0, 174.0), add("study", "a_desk", 4, 1, "抽屉", "drawer", 6, &[&["签字笔", "便签"], &["移动硬盘"], &["备用电池"], &[]]), vec![]),
        ],
    );
    let balcony = room(
        "balcony",
        "阳台储物",
        Shape::poly(vec![(60.0, 160.0), (220.0, 60.0), (820.0, 60.0), (980.0, 160.0), (980.0, 500.0), (820.0, 600.0), (220.0, 600.0), (60.0, 500.0)]),
        vec![
            area("a_clean", "清洁角", "custom", Shape::poly(vec![(80.0, 160.0), (160.0, 80.0), (460.0, 80.0), (460.0, 520.0), (160.0, 600.0), (80.0, 520.0)]), add("balcony", "a_clean", 2, 2, "清洁格", "custom", 8, &[&["拖把", "扫帚"], &["吸尘器头"], &["园艺手套"], &[]]), vec![]),
            area("a_boxes", "杂物箱组", "box", rect(476.0, 80.0, 484.0, 240.0), add("balcony", "a_boxes", 2, 2, "箱格", "box", 10, &[&["工具盒"], &["备用灯泡"], &["折叠凳"], &[]]), vec![]),
            area("a_spare", "备用区", "open", rect(476.0, 336.0, 484.0, 264.0), add("balcony", "a_spare", 2, 2, "备用格", "reserve", 12, &[&[], &[], &[], &[]]), vec![]),
        ],
    );
    for n in ["冬季大衣", "相机包", "工具盒", "儿童绘本", "旅行收纳袋", "备用抱枕", "茶具套装", "运动护具"] {
        items.push(tray_item(n));
    }
    let mut doc = Doc { rooms: vec![bedroom, living, kitchen, entry, study, balcony], items, tags: vec![] };
    // 汇总默认标签库
    let mut all = doc.all_tags();
    for r in &doc.rooms {
        for a in &r.areas {
            for z in &a.zones {
                for t in &z.tags {
                    if !all.contains(t) { all.push(t.clone()); }
                }
            }
        }
    }
    all.sort();
    doc.tags = all;
    doc
}

/// 为新建收纳格返回一个空白位置（先用整块中部，零重叠逻辑会避让）
pub fn next_zone_shape(_count: usize) -> Shape {
    Shape::rect(120.0, 120.0, 240.0, 160.0)
}
