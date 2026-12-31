/** Rust 全栈版交互冒烟测试：跑在真实浏览器 + 真实 Axum 服务上 */
import { resolve, dirname } from 'node:path';
import { mkdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const url = process.env.SMOKE_URL || 'http://127.0.0.1:52888/';
const cdp = resolve('C:/Users/Administrator/.workbuddy/skills/design-taste-frontend/scripts/lib/cdp.mjs');
const { Browser: B } = await import(pathToFileURL(cdp).href);
mkdirSync(resolve(root, '.build/shots-rs'), { recursive: true });

const browser = await B.launch({ width: 1440, height: 900 });
const page = await browser.newPage({ width: 1440, height: 900 });
await page.goto(url, { settleMs: 600 });

/* 等待 WASM 初始化完成（树渲染出来为止） */
let ready = false;
for (let i = 0; i < 40; i++) {
  const n = await page.eval(() => document.querySelectorAll('#spaceTree .tree-row').length).catch(() => 0);
  if (n > 0) { ready = true; break; }
  await new Promise(r => setTimeout(r, 400));
}

const results = [];
const check = (name, cond, detail) => results.push([cond ? 'PASS' : 'FAIL', name, detail || '']);
async function mouse(selector) {
  const r = await page.eval((s) => {
    const e = document.querySelector(s); if (!e) return null;
    try { if (!e.ownerSVGElement && !e.closest('#plan')) e.scrollIntoView({ block: 'center', inline: 'center' }); } catch (err) {}
    const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  }, selector);
  if (!r) throw new Error('missing element ' + selector);
  await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await new Promise(r2 => setTimeout(r2, 150));
}
async function drag(x1, y1, x2, y2) {
  await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: x1, y: y1, button: 'left', clickCount: 1, buttons: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: (x1 + x2) / 2, y: (y1 + y2) / 2, button: 'left', buttons: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x2, y: y2, button: 'left', buttons: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x2, y: y2, button: 'left', clickCount: 1, buttons: 0 });
  await new Promise(r2 => setTimeout(r2, 260));
}
async function overlapsCount() {
  return await page.eval(() => {
    const rs = Array.from(document.querySelectorAll('#scene [data-zone] .zone-shape')).map(e => ({
      x: parseFloat(e.getAttribute('x')), y: parseFloat(e.getAttribute('y')),
      w: parseFloat(e.getAttribute('width')), h: parseFloat(e.getAttribute('height'))
    })).filter(r => Number.isFinite(r.x) && Number.isFinite(r.w));
    let bad = 0;
    for (let i = 0; i < rs.length; i++) for (let j = i + 1; j < rs.length; j++) {
      const a = rs[i], b = rs[j];
      if (a.x < b.x + b.w - 0.6 && a.x + a.w > b.x + 0.6 && a.y < b.y + b.h - 0.6 && a.y + a.h > b.y + 0.6) bad++;
    }
    return { n: rs.length, bad };
  });
}

check('WASM 初始化完成', ready, ready ? '' : 'tree rows never appeared');

if (ready) {
  /* 1. 基础渲染与三级层级 */
  const base = await page.eval(() => ({
    title: document.title,
    h1: document.querySelector('h1').textContent,
    crumb: document.querySelector('#crumb').textContent,
    zones: document.querySelectorAll('#scene [data-zone]').length,
    rooms: document.querySelectorAll('#spaceTree [data-room]:not([data-area])').length,
    treeAreas: document.querySelectorAll('#spaceTree .tree-row.lvl2').length,
    treeCells: document.querySelectorAll('#spaceTree .tree-row.lvl3').length,
    tools: document.querySelectorAll('#toolbar [data-tool]').length,
    tray: document.querySelectorAll('#trayList [data-item]').length,
    propName: document.querySelector('[data-field="name"]') && document.querySelector('[data-field="name"]').value,
    count: document.querySelector('#spaceCount').textContent
  }));
  check('单页加载 + 三级标题', /格间/.test(base.title) && /榻榻米/.test(base.h1), JSON.stringify(base));
  check('初始区域 6 个收纳格 / 9 工具 / 8 待收纳', base.zones === 6 && base.tools === 9 && base.tray === 8, 'zones=' + base.zones + ' tray=' + base.tray);
  check('空间树呈现房间 › 区域 › 收纳格三级', base.rooms === 6 && base.treeAreas === 4 && base.treeCells === 6 && /房间 ·/.test(base.count), JSON.stringify({ rooms: base.rooms, areas: base.treeAreas, cells: base.treeCells, count: base.count }));
  check('面包屑显示完整路径', /主卧/.test(base.crumb) && /榻榻米/.test(base.crumb) && /收纳格/.test(base.crumb), base.crumb);
  check('属性面板绑定第三级收纳格', base.propName === '换季被褥格', 'name=' + base.propName);

  /* 2. 持久化：首次访问自动回写示例数据 */
  await new Promise(r => setTimeout(r, 1300));
  const saved = await page.eval(async () => {
    const r = await fetch('/api/state'); const j = await r.json();
    return { rooms: (j.rooms || []).length, items: (j.items || []).length };
  });
  check('示例数据自动保存到服务端 state.json', saved.rooms === 6 && saved.items > 0, JSON.stringify(saved));

  /* 3. 主题 */
  await mouse('#themeToggle');
  const theme = await page.eval(() => ({ t: document.documentElement.dataset.theme, fill: document.querySelector('.zone-shape').getAttribute('fill') }));
  check('深浅主题切换并刷新画布配色', theme.t === 'dark' && theme.fill === '#1f2630', JSON.stringify(theme));
  await mouse('#themeToggle');

  /* 4. 房间概览（第一级 / 第二级） */
  await mouse('#backRoomBtn');
  const roomView = await page.eval(() => ({
    h1: document.querySelector('h1').textContent,
    areas: document.querySelectorAll('#scene [data-area]').length,
    roomProp: !!document.querySelector('[data-field="room-name"]'),
    backHidden: document.querySelector('#backRoomBtn').hidden
  }));
  check('房间概览显示 4 个区域轮廓 + 房间属性', /房间概览/.test(roomView.h1) && roomView.areas === 4 && roomView.roomProp && roomView.backHidden, JSON.stringify(roomView));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/room-overview.jpg') });
  await mouse('#scene [data-area="a_wardrobe"] .zone-shape');
  const ward = await page.eval(() => ({ h1: document.querySelector('h1').textContent, zones: document.querySelectorAll('#scene [data-zone]').length }));
  check('点击区域轮廓进入第二级', /衣柜/.test(ward.h1) && ward.zones === 6, JSON.stringify(ward));

  /* 5. 三级树导航 */
  await mouse('#spaceTree [data-room="kitchen"]');
  const kit = await page.eval(() => ({ h1: document.querySelector('h1').textContent, areas: document.querySelectorAll('#scene [data-area]').length }));
  check('树中点击房间 → 房间概览', /厨房/.test(kit.h1) && kit.areas === 3, JSON.stringify(kit));
  await mouse('#spaceTree [data-area="a_spice"]');
  const spice = await page.eval(() => ({ h1: document.querySelector('h1').textContent, zones: document.querySelectorAll('#scene [data-zone]').length }));
  check('树中点击区域 → 进入其内部 4 格', /调料架/.test(spice.h1) && spice.zones === 4, JSON.stringify(spice));
  await mouse('#spaceTree .tree-row.lvl3');
  const cellSel = await page.eval(() => ({ active: document.querySelectorAll('#spaceTree .tree-row.lvl3.active').length, prop: !!document.querySelector('[data-field="name"]') }));
  check('树中点击第三级收纳格 → 选中并绑定属性', cellSel.active === 1 && cellSel.prop, JSON.stringify(cellSel));

  /* 6. 新建区域 / 撤销重做 */
  await mouse('#addAreaBtn');
  const newArea = await page.eval(() => ({ h1: document.querySelector('h1').textContent, zones: document.querySelectorAll('#scene [data-zone]').length, added: Array.from(document.querySelectorAll('#spaceTree .tree-row.lvl2')).some(b => /新区域/.test(b.textContent)) }));
  check('新建区域自动带 1 格', /新区域/.test(newArea.h1) && newArea.zones === 1 && newArea.added, JSON.stringify(newArea));
  await mouse('#undoBtn');
  check('撤销回退新建区域', /榻榻米/.test(await page.eval(() => document.querySelector('h1').textContent)));
  await mouse('#redoBtn');
  check('重做恢复新建区域', /新区域/.test(await page.eval(() => document.querySelector('h1').textContent)));
  await mouse('#undoBtn');

  /* 7. 横切第三级 */
  await mouse('#spaceTree [data-room="bedroom"]');
  await mouse('#spaceTree [data-area="a_tatami"]');
  await mouse('#toolbar [data-tool="hcut"]');
  await mouse('#scene [data-zone="z_t1"] .zone-shape');
  const afterCut = await page.eval(() => ({ n: document.querySelectorAll('#scene [data-zone]').length, undo: !document.querySelector('#undoBtn').disabled }));
  check('横切把 1 个收纳格拆成 2 个', afterCut.n === 7 && afterCut.undo, JSON.stringify(afterCut));
  await mouse('#undoBtn');
  await mouse('#toolbar [data-tool="select"]');

  /* 8. 模板库 */
  await mouse('#tplBtn');
  check('模板库弹窗打开', await page.eval(() => document.querySelector('#tplModal').classList.contains('show')));
  await mouse('#tplGrid [data-tpl="drawer"]');
  const afterTpl = await page.eval(() => ({ n: document.querySelectorAll('#scene [data-zone]').length, open: document.querySelector('#tplModal').classList.contains('show') }));
  check('抽屉柜模板插入 12 格并关闭弹窗', afterTpl.n === 12 && !afterTpl.open, JSON.stringify(afterTpl));
  await mouse('#undoBtn');

  /* 9. 搜索 */
  await page.eval(() => { const i = document.querySelector('#searchInput'); i.value = '香薰'; i.dispatchEvent(new Event('input', { bubbles: true })); });
  const sr = await page.eval(() => ({ open: !document.querySelector('#searchResults').hidden, n: document.querySelectorAll('#searchResults [data-result]').length, sub: document.querySelector('#searchResults .sr-item') && document.querySelector('#searchResults .sr-item').textContent }));
  check('搜索物品返回三级路径', sr.open && sr.n >= 1 && /主卧/.test(sr.sub) && /置物架墙/.test(sr.sub), JSON.stringify(sr));
  await mouse('#searchResults [data-result="0"]');
  const focused = await page.eval(() => ({ flash: !!document.querySelector('#scene .zone.flash'), h1: document.querySelector('h1').textContent }));
  check('点击结果跨区域定位并高亮闪烁', focused.flash && /置物架墙/.test(focused.h1), JSON.stringify(focused));
  await page.eval(() => { const i = document.querySelector('#searchInput'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); });

  /* 10. 点选物品 → 点收纳格放置 + 持久化验证 */
  await mouse('#spaceTree [data-room="bedroom"]');
  await mouse('#spaceTree [data-area="a_tatami"]');
  await mouse('#trayList [data-item]');
  const armed = await page.eval(() => ({ bar: document.querySelector('#armedBar').classList.contains('show'), n: document.querySelectorAll('#trayList [data-item]').length }));
  check('点选物品进入待放置状态', armed.bar && armed.n === 8, JSON.stringify(armed));
  await mouse('#scene [data-zone="z_t6"] .zone-shape');
  const placed = await page.eval(() => ({ tray: document.querySelectorAll('#trayList [data-item]').length, bar: document.querySelector('#armedBar').classList.contains('show') }));
  check('点击目标收纳格完成放置', placed.tray === 7 && !placed.bar, JSON.stringify(placed));
  await new Promise(r => setTimeout(r, 1300));
  const persisted = await page.eval(async () => {
    const r = await fetch('/api/state'); const j = await r.json();
    const it = (j.items || []).find(x => x.zone === 'z_t6');
    return { room: it && it.area, trayN: (j.items || []).filter(x => !x.zone).length };
  });
  check('放置结果已持久化到服务端（归属主卧）', persisted.room === 'a_tatami' && persisted.trayN === 7, JSON.stringify(persisted));
  await mouse('#undoBtn');

  /* 11. 图层显隐 / 锁定 */
  await mouse('#layerList [data-layer="items"][data-act="visible"]');
  const hidden = await page.eval(() => ({ cls: document.querySelector('#layerList .layer-row.is-hidden') !== null, texts: Array.from(document.querySelectorAll('#scene text')).some(t => t.textContent === '拖入物品') }));
  check('隐藏物品图层生效', hidden.cls && !hidden.texts, JSON.stringify(hidden));
  await mouse('#layerList [data-layer="items"][data-act="visible"]');
  await mouse('#layerList [data-layer="notes"][data-act="lock"]');
  check('图层锁定可切换', await page.eval(() => !!document.querySelector('#layerList .layer-btn.is-locked')));

  /* 12. 导出菜单 & 缩放 */
  await mouse('#exportBtn');
  check('导出菜单包含 SVG / PNG / 三级 JSON', await page.eval(() => document.querySelectorAll('#exportMenu [data-export]').length) === 3);
  await page.eval(() => document.querySelector('#exportMenu').hidden = true);
  const z0 = await page.eval(() => document.querySelector('#zoomLabel').textContent);
  await mouse('#zoomIn');
  const z1 = await page.eval(() => document.querySelector('#zoomLabel').textContent);
  await mouse('#fitBtn');
  const z2 = await page.eval(() => document.querySelector('#zoomLabel').textContent);
  check('缩放 / 适应宽度可用', z0 !== z1 && z1 !== z2, [z0, z1, z2].join(' -> '));

  /* 13. 防重叠 / 尺寸微调 */
  const baseOv = await overlapsCount();
  check('初始收纳格零重叠', baseOv.n === 6 && baseOv.bad === 0, JSON.stringify(baseOv));
  await mouse('#toolbar [data-tool="rect"]');
  const rr = await page.eval(() => { const e = document.querySelector('#scene [data-zone="z_t1"] .zone-shape'); const b = e.getBoundingClientRect(); return { x: b.left, y: b.top, w: b.width, h: b.height }; });
  await drag(rr.x + 28, rr.y + 28, rr.x + rr.w * .62, rr.y + rr.h * .62);
  const carved = await overlapsCount();
  check('在已有格子上绘制 = 切开原格，零重叠', carved.n > 6 && carved.bad === 0, JSON.stringify(carved));
  await mouse('#undoBtn');
  await mouse('#toolbar [data-tool="select"]');
  check('选中格提供右下角尺寸手柄', await page.eval(() => document.querySelectorAll('#scene [data-handle="resize"]').length) === 1);
  const t1 = await page.eval(() => { const e = document.querySelector('#scene [data-zone="z_t1"] .zone-shape'); const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 }; });
  await drag(t1.x, t1.y, t1.x + 260, t1.y);
  check('拖动收纳格贴边停靠、零重叠', (await overlapsCount()).bad === 0, JSON.stringify(await overlapsCount()));
  await mouse('#undoBtn');
  await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
  await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
  await new Promise(r => setTimeout(r, 200));
  check('方向键微调仍保持零重叠', (await overlapsCount()).bad === 0);

  /* 14. 面包屑区域下拉 */
  await mouse('#crumb [data-crumb-area]');
  const am = await page.eval(() => ({ open: !document.querySelector('#areaMenu').hidden, n: document.querySelectorAll('#areaMenu [data-goto-area]').length }));
  check('面包屑区域下拉可快速切换', am.open && am.n === 4, JSON.stringify(am));
  await mouse('#areaMenu [data-goto-area="a_wardrobe"]');
  check('下拉切换区域生效', /衣柜/.test(await page.eval(() => document.querySelector('h1').textContent)));
  await mouse('#spaceTree [data-area="a_tatami"]');

  /* 15. 物品详情 + 照片上传到服务端 */
  await mouse('#trayList [data-item-info]');
  const im = await page.eval(() => ({ open: document.querySelector('#itemModal').classList.contains('show'), title: document.querySelector('#itemTitle').textContent, upload: !!document.querySelector('[data-photo="upload"]') }));
  check('物品详情弹窗含照片上传入口', im.open && im.upload, JSON.stringify(im));
  await page.eval(() => {
    const b64 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFAAH/q842iQAAAABJRU5ErkJggg==';
    const bytes = Uint8Array.from(atob(b64), c => c.charCodeAt(0));
    const f = new File([bytes], 't.png', { type: 'image/png' });
    const dt = new DataTransfer(); dt.items.add(f);
    const input = document.querySelector('#photoInput');
    Object.defineProperty(input, 'files', { value: dt.files, configurable: true });
    input.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await new Promise(r => setTimeout(r, 1200));
  const photo = await page.eval(() => ({
    modal: !!document.querySelector('#itemBody .item-photo img[src^="/api/items/"]'),
    tray: !!document.querySelector('#trayList img.ph[src^="/api/items/"]'),
    toast: document.querySelector('#toastText').textContent
  }));
  check('上传照片后弹窗与托盘显示服务端照片', photo.modal && photo.tray, JSON.stringify(photo));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/item-modal-photo.jpg') });
  const photoApi = await page.eval(async () => {
    const id = document.querySelector('#itemBody .item-photo img') ? document.querySelector('#itemBody .item-photo img').getAttribute('src').split('/')[3] : '';
    const r = await fetch('/api/items/' + id + '/photo');
    return { status: r.status, type: r.headers.get('content-type') };
  });
  check('照片已落到服务端并可回读', photoApi.status === 200 && /image\//.test(photoApi.type || ''), JSON.stringify(photoApi));
  await mouse('#itemClose');

  /* 16. 三种导出 */
  for (const k of ['svg', 'png', 'json']) {
    await mouse('#exportBtn');
    await mouse('#exportMenu [data-export="' + k + '"]');
    await new Promise(r => setTimeout(r, 350));
  }
  check('带照片的三种导出均无异常', page.consoleErrors.length === 0, page.consoleErrors.join(' | '));

  /* 16b. 三级节点增删改 + 批量 */
  await page.eval(() => localStorage.clear());
  await mouse('#spaceTree [data-room="bedroom"] .tree-more');
  check('树行「⋯」菜单打开', await page.eval(() => !document.querySelector('#rowMenu').hidden));
  await mouse('#rowMenu [data-rm="rename"]');
  await page.eval(() => { const i = document.querySelector('input[data-rename]'); i.value = '主卧改'; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); });
  await new Promise(r => setTimeout(r, 250));
  check('房间重命名生效', (await page.eval(() => document.querySelector('#spaceTree [data-room=\"bedroom\"] .tree-name').textContent)) === '主卧改');
  await mouse('#spaceTree [data-room="bedroom"] .tree-more');
  await mouse('#rowMenu [data-rm="rename"]');
  await page.eval(() => { const i = document.querySelector('input[data-rename]'); i.value = '主卧'; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); });
  await new Promise(r => setTimeout(r, 200));

  await mouse('#spaceTree [data-area="a_shelfwall"] .tree-more');
  await mouse('#rowMenu [data-rm="delete"]');
  check('删除弹确认框', await page.eval(() => document.querySelector('#confirmModal').classList.contains('show')));
  await mouse('#confirmOk');
  await new Promise(r => setTimeout(r, 300));
  const afterAreaDel = await page.eval(() => ({
    areas: document.querySelectorAll('#spaceTree [data-room=\"bedroom\"][data-area]:not([data-zone])').length,
    tray: document.querySelectorAll('#trayList [data-item]').length
  }));
  check('删除区域：物品退回托盘、数量减少', afterAreaDel.areas === 3 && afterAreaDel.tray >= 12, JSON.stringify(afterAreaDel));
  await mouse('#undoBtn');
  await new Promise(r => setTimeout(r, 250));
  check('撤销恢复被删区域', (await page.eval(() => document.querySelectorAll('#spaceTree [data-room=\"bedroom\"][data-area]:not([data-zone])').length)) === 4);

  await mouse('#batchBtn');
  const batchUi = await page.eval(() => ({ bar: !document.querySelector('#batchBar').hidden, checks: document.querySelectorAll('#spaceTree .tree-check').length }));
  check('批量模式：显示勾选框与操作条', batchUi.bar && batchUi.checks > 20, JSON.stringify(batchUi));
  await mouse('#spaceTree [data-zone="z_t1"]');
  await mouse('#spaceTree [data-zone="z_t2"]');
  const picked = await page.eval(() => document.querySelectorAll('#spaceTree .tree-row.picked').length);
  check('批量勾选生效', picked === 2, 'picked=' + picked);
  await mouse('#batchDelete');
  await mouse('#confirmOk');
  await new Promise(r => setTimeout(r, 300));
  const afterBatch = await page.eval(() => ({ zones: document.querySelectorAll('#scene [data-zone]').length, bar: document.querySelector('#batchBar').hidden }));
  check('批量删除 2 个收纳格', afterBatch.zones === 4 && afterBatch.bar, JSON.stringify(afterBatch));
  await mouse('#undoBtn');
  await new Promise(r => setTimeout(r, 250));
  check('撤销恢复批量删除', (await page.eval(() => document.querySelectorAll('#scene [data-zone]').length)) === 6);

  /* 16c. 物品增删改查 + 托盘批量 */
  const tray0 = await page.eval(() => document.querySelectorAll('#trayList [data-item]').length);
  await mouse('#trayAddBtn');
  await page.eval(() => { document.querySelector('#newItemName').value = '测试抱枕'; document.querySelector('#newItemCat').value = '测试类'; });
  await mouse('#itemNewOk');
  await new Promise(r => setTimeout(r, 250));
  const created = await page.eval(() => ({ n: document.querySelectorAll('#trayList [data-item]').length, last: (document.querySelector('#trayList [data-item]:last-child') || {}).textContent || '' }));
  check('新建物品进入托盘', created.n === tray0 + 1 && /测试抱枕/.test(created.last), JSON.stringify(created));
  await mouse('#trayList [data-item]:last-child [data-item-info]');
  await page.eval(() => { const i = document.querySelector('[data-item-field=\"cat\"]'); i.value = '新品类'; i.dispatchEvent(new Event('change', { bubbles: true })); });
  await new Promise(r => setTimeout(r, 200));
  check('物品类别可编辑', (await page.eval(() => (document.querySelector('[data-item-field=\"cat\"]') || {}).value)) === '新品类');
  await mouse('[data-item-act=\"delete\"]');
  await mouse('#confirmOk');
  await new Promise(r => setTimeout(r, 300));
  check('永久删除物品', (await page.eval(() => document.querySelectorAll('#trayList [data-item]').length)) === tray0);

  await mouse('#trayBatchBtn');
  await mouse('#trayList [data-item]:nth-child(1)');
  await mouse('#trayList [data-item]:nth-child(2)');
  check('托盘批量勾选与操作条', await page.eval(() => !document.querySelector('#trayBatchBar').hidden && document.querySelector('#trayBatchCount').textContent === '2'));
  await mouse('#spaceTree [data-zone="z_t6"]');
  await mouse('#trayBatchPlace');
  await new Promise(r => setTimeout(r, 300));
  const placedBatch = await page.eval(() => ({ tray: document.querySelectorAll('#trayList [data-item]').length, bar: document.querySelector('#trayBatchBar').hidden }));
  check('批量放入当前收纳格', placedBatch.tray === tray0 - 2 && placedBatch.bar, JSON.stringify(placedBatch));
  await mouse('#trayBatchBtn');
  await mouse('#trayList [data-item]:nth-child(1)');
  await mouse('#trayBatchDel');
  await mouse('#confirmOk');
  await new Promise(r => setTimeout(r, 300));
  check('托盘批量删除', (await page.eval(() => document.querySelectorAll('#trayList [data-item]').length)) === tray0 - 3);
  await mouse('#undoBtn');
  await new Promise(r => setTimeout(r, 250));

  /* 16d. 轮廓重绘 */
  await mouse('#backRoomBtn');
  const beforeOutline = await page.eval(async () => { const j = await (await fetch('/api/state')).json(); const r = j.rooms.find(x => x.id === 'bedroom'); return r.outline.w; });
  await mouse('[data-act=\"redraw-room\"]');
  const cw = await page.eval(() => { const r = document.querySelector('#plan').getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; });
  await drag(cw.x + 30, cw.y + 40, cw.x + cw.w * 0.92, cw.y + cw.h * 0.92);
  await new Promise(r => setTimeout(r, 1600));
  const afterOutline = await page.eval(async () => { const j = await (await fetch('/api/state')).json(); const r = j.rooms.find(x => x.id === 'bedroom'); return r.outline.w; });
  check('房间轮廓重绘生效', afterOutline !== beforeOutline && afterOutline > 700, beforeOutline + ' -> ' + afterOutline);
  await mouse('#undoBtn');

  /* 16e. 布局自定义 */
  await mouse('#trayDockBtn');
  const docked = await page.eval(() => document.body.classList.contains('tray-right') && !!document.querySelector('#rightPanel .tray'));
  check('托盘可停靠到右栏', docked);
  await mouse('#trayDockBtn');
  check('托盘回到底部', await page.eval(() => !document.body.classList.contains('tray-right') && !!document.querySelector('main.center-col .tray')));
  await mouse('#trayFoldBtn');
  check('托盘可折叠', await page.eval(() => document.body.classList.contains('tray-collapsed')));
  await mouse('#trayFoldBtn');
  const lw0 = await page.eval(() => document.querySelector('#leftPanel').getBoundingClientRect().width);
  const sp = await page.eval(() => { const r = document.querySelector('#vSplitL').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; });
  await drag(sp.x, sp.y, sp.x + 70, sp.y);
  const lw1 = await page.eval(() => document.querySelector('#leftPanel').getBoundingClientRect().width);
  check('左栏宽度可拖拽调整并记忆', lw1 > lw0 + 40, lw0 + ' -> ' + lw1);
  await page.eval(() => { localStorage.clear(); });

  /* 17. 三档截图与响应式 */
  await mouse('#spaceTree [data-area="a_tatami"]');
  await new Promise(r => setTimeout(r, 300));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/desktop.jpg') });
  await page.setViewport({ width: 768, height: 1024 });
  await new Promise(r => setTimeout(r, 400));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/tablet.jpg') });
  const tab = await page.eval(() => ({ right: getComputedStyle(document.querySelector('#rightPanel')).position, collapsed: document.querySelector('#rightPanel').getBoundingClientRect().left >= window.innerWidth - 5 }));
  check('平板右栏折叠为抽屉', tab.right === 'fixed' && tab.collapsed, JSON.stringify(tab));
  await mouse('#detailBtn');
  check('平板「详情」可展开右栏', await page.eval(() => document.querySelector('#rightPanel').classList.contains('open')));
  await mouse('#drawerScrim');

  await page.setViewport({ width: 390, height: 844, mobile: true });
  await new Promise(r => setTimeout(r, 450));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/mobile.jpg') });
  const mob = await page.eval(() => ({
    nav: getComputedStyle(document.querySelector('.mobile-nav')).display,
    toolH: document.querySelector('#toolbar .tool').getBoundingClientRect().height,
    leftHidden: document.querySelector('#leftPanel').getBoundingClientRect().right <= 2,
    trayFixed: getComputedStyle(document.querySelector('.tray')).position,
    crumb: document.querySelector('#crumb').textContent,
    selBar: getComputedStyle(document.querySelector('#mobileSelBar')).display,
    selBtnH: document.querySelector('#mobileSelBar button').getBoundingClientRect().height
  }));
  check('手机底部导航 / 44px 工具 / 隐藏侧栏 / 固定托盘', mob.nav === 'flex' && mob.toolH >= 44 && mob.leftHidden && mob.trayFixed === 'fixed' && /收纳格/.test(mob.crumb), JSON.stringify(mob));
  check('手机选中快捷条可用', mob.selBar === 'flex' && mob.selBtnH >= 38, JSON.stringify({ display: mob.selBar, h: mob.selBtnH }));
  await mouse('.mobile-nav [data-drawer="left"]');
  const drawer = await page.eval(() => ({ open: document.querySelector('#leftPanel').classList.contains('open'), lvl: document.querySelectorAll('#leftPanel .tree-row.lvl3').length }));
  check('手机「空间」抽屉滑出并显示三级树', drawer.open && drawer.lvl >= 1, JSON.stringify(drawer));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/mobile-drawer.jpg') });
  await mouse('.drawer-close');

  await page.setViewport({ width: 1440, height: 900, mobile: false });
  await new Promise(r => setTimeout(r, 300));
  await mouse('#themeToggle');
  await new Promise(r => setTimeout(r, 300));
  await page.screenshot({ path: resolve(root, '.build/shots-rs/dark.jpg') });

  check('无运行时 WASM/JS 异常', page.consoleErrors.length === 0, page.consoleErrors.join(' | '));
}

console.log('\n==== SMOKE TEST (Rust 全栈) ====');
results.forEach(r => console.log(r[0].padEnd(5), r[1], r[2] ? '· ' + r[2] : ''));
const fails = results.filter(r => r[0] === 'FAIL');
console.log('\n' + (results.length - fails.length) + '/' + results.length + ' passed');
await browser.close();
process.exit(fails.length ? 1 : 0);
