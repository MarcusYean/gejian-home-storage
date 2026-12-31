/** v2 端到端冒烟：登录 / 双视图 / 属性检查器 / 数值尺寸 / 编辑开关 / 物品页 / 标签库 / 多用户隔离 */
import { resolve } from 'node:path';
import { mkdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
const cdp = resolve('C:/Users/Administrator/.workbuddy/skills/design-taste-frontend/scripts/lib/cdp.mjs');
const { Browser: B } = await import(pathToFileURL(cdp).href);
mkdirSync(resolve('.build/shots-v2'), { recursive: true });
const browser = await B.launch({ width: 1440, height: 900 });
const page = await browser.newPage({ width: 1440, height: 900 });
await page.goto('http://127.0.0.1:52888/', { settleMs: 700 });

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
  await new Promise(r2 => setTimeout(r2, 220));
}
async function setVal(selector, val, evt = 'change') {
  await page.eval(([s, v, e]) => {
    const el = document.querySelector(s); if (!el) return;
    el.value = v;
    el.dispatchEvent(new Event(e, { bubbles: true }));
  }, [selector, val, evt]);
  await new Promise(r => setTimeout(r, 180));
}
async function wait(ms) { await new Promise(r => setTimeout(r, ms)); }

/* 1. 首次初始化 */
await wait(600);
check('首次打开显示创建管理员页', await page.eval(() => !document.querySelector('#authScreen').hidden && !document.querySelector('#authSetup').hidden));
await setVal('#setupUser', 'Marcus', 'input');
await setVal('#setupPass', 'pass1234', 'input');
await setVal('#setupPass2', 'pass1234', 'input');
await mouse('#setupBtn');
await wait(800);
const logged = await page.eval(() => ({ authHidden: document.querySelector('#authScreen').hidden, appHidden: document.querySelector('#app').hidden, user: document.querySelector('#userName').textContent, zones: document.querySelectorAll('#scene [data-zone]').length }));
check('初始化账号后进入主界面并加载示例数据', logged.authHidden && !logged.appHidden && logged.user === 'Marcus' && logged.zones === 6, JSON.stringify(logged));
await wait(1000);

/* 2. 统一属性检查器 + 数值尺寸 */
const insp0 = await page.eval(() => ({ body: document.querySelector('#propBody').innerHTML.slice(0, 80), hasDims: document.querySelectorAll('#propBody .insp-dim input').length, hidden: document.querySelector('#propBody').hidden }));
check('选中收纳格 → 右侧属性检查器含尺寸数值输入', !insp0.hidden && insp0.hasDims === 4, JSON.stringify(insp0));
const w0 = await page.eval(() => document.querySelector('#propBody [data-ifield="zone-w"]').value);
await setVal('#propBody [data-ifield="zone-w"]', String(Number(w0) + 20));
await wait(300);
const w1 = await page.eval(() => document.querySelector('#propBody [data-ifield="zone-w"]').value);
check('输入尺寸可修改收纳格宽度', w1 !== w0, w0 + ' -> ' + w1);
await setVal('[data-ifield="zone-w"]', w0);
await wait(250);

/* 2b. 画布核心交互回归：横切 + 零重叠 + 撤销 */
await mouse('#toolbar [data-tool="hcut"]');
await mouse('#scene [data-zone="z_t1"] .zone-shape');
await wait(250);
const cut = await page.eval(() => {
  const rs = Array.from(document.querySelectorAll('#scene [data-zone] .zone-shape')).map(e => ({ x: +e.getAttribute('x'), y: +e.getAttribute('y'), w: +e.getAttribute('width'), h: +e.getAttribute('height') }));
  let bad = 0;
  for (let i = 0; i < rs.length; i++) for (let j = i + 1; j < rs.length; j++) {
    const a = rs[i], b = rs[j];
    if (a.x < b.x + b.w - 0.6 && a.x + a.w > b.x + 0.6 && a.y < b.y + b.h - 0.6 && a.y + a.h > b.y + 0.6) bad++;
  }
  return { n: rs.length, bad };
});
check('画布横切仍可用且零重叠', cut.n === 7 && cut.bad === 0, JSON.stringify(cut));
await mouse('#undoBtn');
await mouse('#toolbar [data-tool="select"]');
await wait(200);

/* 3. 新建编辑开关（房间/区域保存后隐藏） */
check('新建表单默认隐藏', await page.eval(() => document.querySelector('#createForm').hidden));
await mouse('#createToggle');
check('点新建开关展开表单', await page.eval(() => !document.querySelector('#createForm').hidden));
await setVal('#newKind', 'room');
await setVal('#newName', '测试房间', 'input');
await mouse('#createSave');
await wait(350);
const createdRoom = await page.eval(() => ({
  hidden: document.querySelector('#createForm').hidden,
  rooms: document.querySelectorAll('#spaceTree .tree-group').length,
  names: Array.from(document.querySelectorAll('#spaceTree .tree-name')).map(e => e.textContent)
}));
check('新建房间保存后表单自动收起且房间出现', createdRoom.hidden && createdRoom.rooms === 7 && createdRoom.names.includes('测试房间'), JSON.stringify(createdRoom));

/* 4. 物品管理独立页面 */
await mouse('#viewTabs [data-view="items"]');
await wait(300);
const itemsView = await page.eval(() => ({
  canvasHidden: document.querySelector('#canvasView').hidden,
  itemsHidden: document.querySelector('#itemsView').hidden,
  rows: document.querySelectorAll('#itemsRows tr').length,
  summary: document.querySelector('#itemsSummary').textContent
}));
check('切换到独立物品管理页', itemsView.canvasHidden && !itemsView.itemsHidden && itemsView.rows > 50, JSON.stringify(itemsView));

/* 4b. 新建物品编辑开关 + 自动标签 */
await mouse('#itemCreateToggle');
check('物品新建表单展开', await page.eval(() => !document.querySelector('#itemCreateForm').hidden));
await setVal('#icName', '冬季羽绒被', 'input');
await mouse('#icAutoTag');
const autoTags = await page.eval(() => Array.from(document.querySelectorAll('#icTags button.on')).map(b => b.dataset.icTag));
check('物品标签自动识别', autoTags.length > 0, JSON.stringify(autoTags));
await mouse('#icSave');
await wait(300);
const createdItem = await page.eval(() => ({
  open: !document.querySelector('#itemCreateForm').hidden,
  cleared: document.querySelector('#icName').value === '',
  found: Array.from(document.querySelectorAll('#itemsRows tr')).some(r => r.textContent.includes('冬季羽绒被'))
}));
check('新建物品保存后清空并保持展开以便连续录入', createdItem.open && createdItem.cleared && createdItem.found, JSON.stringify(createdItem));

/* 4c. 筛选 / 标签库 / 批量 */
await setVal('#itemsSearch', '冬季羽绒被', 'input');
check('物品页搜索生效', await page.eval(() => document.querySelectorAll('#itemsRows tr').length === 1));
await setVal('#itemsSearch', '', 'input');
await mouse('#tagMgrToggle');
check('标签库面板可展开', await page.eval(() => !document.querySelector('#tagManager').hidden && document.querySelectorAll('#tagManagerList .tag-chip-del').length > 0));
await setVal('#tagNewInput', '自定义标签', 'input');
await mouse('#tagNewBtn');
await wait(250);
check('标签库可新增标签', await page.eval(() => Array.from(document.querySelectorAll('#tagManagerList .tag-chip-del')).some(e => e.textContent.includes('自定义标签'))));
await mouse('#tagMgrToggle');

await mouse('#itemsCheckAll');
check('物品页全选显示批量条', await page.eval(() => !document.querySelector('#itemsBatchBar').hidden && Number(document.querySelector('#itemsBatchCount').textContent) > 50));
await mouse('#itemsBatchExit');

/* 4d. 物品行 → 右侧统一属性检查器 */
await mouse('#itemsRows [data-iopen]');
const itemInsp = await page.eval(() => ({
  body: document.querySelector('#propBody').textContent.slice(0, 60),
  tags: document.querySelectorAll('#propBody [data-itag]').length,
  name: document.querySelector('#propBody [data-ifield="item-name"]') && document.querySelector('#propBody [data-ifield="item-name"]').value
}));
check('物品页选中行在右侧检查器显示物品属性与标签', itemInsp.tags > 0 && !!itemInsp.name, JSON.stringify(itemInsp));

/* 5. 多用户隔离与用户管理 */
await mouse('#userBtn');
await mouse('#userMenu [data-uact="users"]');
await wait(400);
await setVal('#uNewName', 'Alice', 'input');
await setVal('#uNewPass', 'alice123', 'input');
await mouse('#userMenu [data-uact="u-add"]');
await wait(500);
const users = await page.eval(() => document.querySelector('#userMenu').textContent);
check('管理员可添加用户', /Alice/.test(users), users.slice(0, 120));

await mouse('#userBtn'); // 关闭菜单
await mouse('#userBtn');
await mouse('#userMenu [data-uact="logout"]');
await wait(500);
check('退出登录返回登录页', await page.eval(() => !document.querySelector('#authScreen').hidden && !document.querySelector('#authLogin').hidden));
await setVal('#loginUser', 'Alice', 'input');
await setVal('#loginPass', 'alice123', 'input');
await mouse('#loginBtn');
await wait(900);
const alice = await page.eval(async () => {
  const j = await (await fetch('/api/state')).json();
  return { user: document.querySelector('#userName').textContent, rooms: (j.rooms || []).length, items: (j.items || []).length, hasTest: Array.from(document.querySelectorAll('#spaceTree .tree-name')).some(e => e.textContent === '测试房间') };
});
check('新用户登录后数据完全隔离（各自独立示例，不看到 Marcus 的数据）', alice.user === 'Alice' && alice.rooms === 6 && alice.items === 94 && !alice.hasTest, JSON.stringify(alice));
await wait(1000);
const aliceSeed = await page.eval(async () => { const j = await (await fetch('/api/state')).json(); return (j.rooms || []).length; });
check('新用户首次进入获得自己的独立示例数据', aliceSeed === 6, 'rooms=' + aliceSeed);

// 切回 Marcus 验证数据仍在
await mouse('#userBtn');
await mouse('#userMenu [data-uact="logout"]');
await wait(400);
await setVal('#loginUser', 'Marcus', 'input');
await setVal('#loginPass', 'pass1234', 'input');
await mouse('#loginBtn');
await wait(900);
const back = await page.eval(async () => {
  const j = await (await fetch('/api/state')).json();
  return { rooms: (j.rooms || []).length, hasTestRoom: (j.rooms || []).some(r => r.name === '测试房间'), hasTestItem: (j.items || []).some(i => i.name === '冬季羽绒被') };
});
check('切回 Marcus 数据完整保留', back.rooms === 7 && back.hasTestRoom && back.hasTestItem, JSON.stringify(back));

/* 6. 三端截图（画布视图） */
await mouse('#viewTabs [data-view="canvas"]');
await wait(350);
await page.screenshot({ path: resolve('.build/shots-v2/desktop.jpg') });
await mouse('#viewTabs [data-view="items"]');
await wait(300);
await page.screenshot({ path: resolve('.build/shots-v2/items.jpg') });
await page.setViewport({ width: 390, height: 844, mobile: true });
await wait(400);
await page.screenshot({ path: resolve('.build/shots-v2/mobile.jpg') });

check('无运行时异常', page.consoleErrors.length === 0, page.consoleErrors.join(' | '));

console.log('\n==== SMOKE TEST v2 ====');
results.forEach(r => console.log(r[0].padEnd(5), r[1], r[2] ? '· ' + r[2] : ''));
const fails = results.filter(r => r[0] === 'FAIL');
console.log('\n' + (results.length - fails.length) + '/' + results.length + ' passed');
await browser.close();
process.exit(fails.length ? 1 : 0);
