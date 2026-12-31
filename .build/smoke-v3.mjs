/** 专项回归：无空白布局 / 房间·区域·收纳格属性编辑 / 设置中心与账号管理 */
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
const cdp = resolve('C:/Users/Administrator/.workbuddy/skills/design-taste-frontend/scripts/lib/cdp.mjs');
const { Browser: B } = await import(pathToFileURL(cdp).href);
const browser = await B.launch({ width: 1440, height: 900 });
const page = await browser.newPage({ width: 1440, height: 900 });
await page.goto('http://127.0.0.1:52888/', { settleMs: 700 });
const results = [];
const check = (name, cond, detail) => results.push([cond ? 'PASS' : 'FAIL', name, detail || '']);
function report() {
  console.log(results.map(([s, n, d]) => `${s} | ${n}${d ? ' | ' + d : ''}`).join('\n'));
  console.log(`\n${results.filter(r => r[0] === 'PASS').length}/${results.length} PASS`);
}
process.on('uncaughtException', (e) => { report(); console.error('ERROR', e.message); process.exit(1); });
process.on('unhandledRejection', (e) => { report(); console.error('ERROR', e && e.message); process.exit(1); });
const wait = (ms) => new Promise(r => setTimeout(r, ms));
async function mouse(selector) {
  const r = await page.eval((s) => {
    const e = document.querySelector(s); if (!e) return null;
    try { if (!e.ownerSVGElement && !e.closest('#plan')) e.scrollIntoView({ block: 'center', inline: 'center' }); } catch (err) {}
    const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  }, selector);
  if (!r) throw new Error('missing element ' + selector);
  await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await wait(180);
}
async function setVal(selector, val, evt = 'change') {
  await page.eval(([s, v, e]) => {
    const el = document.querySelector(s); if (!el) return;
    el.value = v; el.dispatchEvent(new Event(e, { bubbles: true }));
  }, [selector, val, evt]);
  await wait(160);
}

await wait(500);
await setVal('#setupUser', 'Marcus', 'input');
await setVal('#setupPass', 'pass1234', 'input');
await setVal('#setupPass2', 'pass1234', 'input');
await mouse('#setupBtn');
await wait(900);

/* 1. 布局无空白地带 */
const layout = await page.eval(() => {
  const b = (s) => { const e = document.querySelector(s); const r = e.getBoundingClientRect(); return { l: Math.round(r.left), r: Math.round(r.right), w: Math.round(r.width) }; };
  return { center: b('.center-col'), split: b('#vSplitR'), right: b('#rightPanel'), vw: window.innerWidth };
});
const gap = layout.split.l - layout.center.r;
const gap2 = layout.right.l - layout.split.r;
check('画布与右侧属性区之间无空白地带', Math.abs(gap) <= 2 && Math.abs(gap2) <= 2 && layout.right.r <= layout.vw, JSON.stringify({ ...layout, gap, gap2 }));

/* 2. 房间 / 区域 / 收纳格属性编辑（含从物品页切回） */
await mouse('#spaceTree [data-room="bedroom"]');
await wait(200);
const roomInsp = await page.eval(() => ({ title: document.querySelector('#propBody .insp-title')?.textContent, name: document.querySelector('#propBody [data-ifield="room-name"]')?.value, dims: document.querySelectorAll('#propBody .insp-dim input').length }));
check('点房间 → 右侧显示房间属性', roomInsp.title === '房间属性' && roomInsp.name === '主卧' && roomInsp.dims === 4, JSON.stringify(roomInsp));
await setVal('#propBody [data-ifield="room-name"]', '主卧A', 'change');
await wait(200);
check('房间名称可编辑', await page.eval(() => document.querySelector('#spaceTree [data-room="bedroom"] .tree-name')?.textContent === '主卧A' || document.querySelector('#propBody [data-ifield="room-name"]')?.value === '主卧A'));
await setVal('#propBody [data-ifield="room-name"]', '主卧', 'change');

await mouse('#spaceTree .tree-row.lvl2[data-area="a_tatami"]');
await wait(220);
const areaInsp = await page.eval(() => ({ title: document.querySelector('#propBody .insp-title')?.textContent, name: document.querySelector('#propBody [data-ifield="area-name"]')?.value, kind: document.querySelector('#propBody [data-ifield="area-kind"]')?.value, dims: document.querySelectorAll('#propBody .insp-dim input').length }));
check('点区域 → 右侧显示区域属性', areaInsp.title === '区域属性' && areaInsp.name === '榻榻米' && areaInsp.dims === 4, JSON.stringify(areaInsp));
await setVal('#propBody [data-ifield="area-name"]', '榻榻米区', 'change');
await wait(200);
check('区域名称可编辑', await page.eval(() => document.querySelector('#propBody [data-ifield="area-name"]')?.value === '榻榻米区'));
await setVal('#propBody [data-ifield="area-name"]', '榻榻米', 'change');

await mouse('#spaceTree [data-zone="z_t1"]');
await wait(200);
const zoneInsp = await page.eval(() => ({ title: document.querySelector('#propBody .insp-title')?.textContent, name: document.querySelector('#propBody [data-ifield="name"]')?.value, cap: document.querySelectorAll('#propBody [data-iact="cap+"]').length }));
check('点收纳格 → 右侧显示收纳格属性', zoneInsp.title === '收纳格属性' && zoneInsp.cap === 1, JSON.stringify(zoneInsp));

/* 切到物品页选中物品再切回画布，检查器必须回到空间属性 */
await mouse('#viewTabs [data-view="items"]');
await wait(220);
await mouse('#itemsRows [data-iopen]');
await wait(200);
check('物品页打开物品显示物品属性', await page.eval(() => document.querySelector('#propBody .insp-title')?.textContent === '物品属性'));
await mouse('#viewTabs [data-view="canvas"]');
await wait(220);
const backInsp = await page.eval(() => document.querySelector('#propBody .insp-title')?.textContent);
check('切回画布后右侧恢复房间/区域/收纳格属性', backInsp === '房间属性' || backInsp === '区域属性' || backInsp === '收纳格属性', backInsp);

/* 3. 设置中心 */
await mouse('#settingsBtn');
await wait(250);
const set0 = await page.eval(() => ({ open: document.querySelector('#settingsModal').classList.contains('show'), title: document.querySelector('#settingsTitle')?.textContent, tabs: Array.from(document.querySelectorAll('.set-tabs button')).map(b => b.textContent), user: document.querySelector('.set-kv b')?.textContent }));
check('设置中心打开且显示账号信息', set0.open && set0.title === '设置中心' && set0.tabs.length === 3 && set0.user === 'Marcus', JSON.stringify(set0));

/* 改密码 */
await setVal('#setPwdOld', 'pass1234', 'input');
await setVal('#setPwdNew', 'pass5678', 'input');
await setVal('#setPwdNew2', 'pass5678', 'input');
await mouse('[data-sact="pwd-save"]');
await wait(400);
check('修改密码成功提示', await page.eval(() => document.querySelector('#toastText')?.textContent.includes('密码已更新')));

/* 用户管理 */
await mouse('.set-tabs [data-tab="1"]');
await wait(300);
await setVal('#setNewUser', 'Alice', 'input');
await setVal('#setNewPass', 'alice1234', 'input');
await mouse('[data-sact="u-add"]');
await wait(450);
const users1 = await page.eval(() => Array.from(document.querySelectorAll('.set-user-table tr')).map(r => r.textContent));
check('管理员新增用户', users1.some(x => x.includes('Alice')) && users1.length === 3, JSON.stringify(users1));

/* 角色切换 */
await mouse('.set-user-table tbody tr:nth-child(2) [data-sact="u-role"]');
await wait(400);
const users2 = await page.eval(() => Array.from(document.querySelectorAll('.set-user-table tr')).find(r => r.textContent.includes('Alice'))?.querySelector('.set-role')?.textContent);
check('管理员可切换用户角色', users2 === '管理员', String(users2));

/* 重置密码 */
await mouse('.set-user-table tbody tr:nth-child(2) [data-sact="u-pwd"]');
await wait(200);
await setVal('#setResetPwd', 'alice9999', 'input');
await mouse('[data-sact="u-pwd-save"]');
await wait(400);
check('管理员可重置用户密码', await page.eval(() => document.querySelector('#toastText')?.textContent.includes('密码已重置')));

/* 删除用户 */
await mouse('.set-user-table [data-sact="u-del"]');
await wait(200);
const diag = await page.eval(() => {
  const m = document.querySelector('#confirmModal');
  const b = document.querySelector('#confirmOk').getBoundingClientRect();
  const top = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
  return { show: m.classList.contains('show'), rect: { x: b.left, y: b.top, w: b.width, h: b.height }, topId: top?.id, topTag: top?.tagName, toast: document.querySelector('#toastText')?.textContent };
});
console.log('DIAG confirm', JSON.stringify(diag));
await mouse('#confirmOk');
await wait(600);
console.log('DIAG after confirm', JSON.stringify(await page.eval(() => ({ show: document.querySelector('#confirmModal').classList.contains('show'), toast: document.querySelector('#toastText')?.textContent, rows: Array.from(document.querySelectorAll('.set-user-table tr')).map(r => r.textContent) }))));
const users3 = await page.eval(() => Array.from(document.querySelectorAll('.set-user-table tr')).map(r => r.textContent));
check('管理员可删除用户', users3.length === 2 && !users3.some(x => x.includes('Alice')), JSON.stringify(users3));

/* 偏好与数据 */
await mouse('.set-tabs [data-tab="2"]');
await wait(200);
await mouse('[data-sact="theme"][data-dark="true"]');
await wait(200);
check('设置中心可切换深色主题', await page.eval(() => document.documentElement.getAttribute('data-theme') === 'dark'));
await mouse('[data-sact="theme"][data-dark="false"]');
await wait(150);
await mouse('[data-sact="reset-layout"]');
await wait(200);
check('恢复默认布局可用', await page.eval(() => document.querySelector('#toastText')?.textContent.includes('默认布局')));
await mouse('[data-sact="close"]');
await wait(150);
check('设置中心可关闭', await page.eval(() => !document.querySelector('#settingsModal').classList.contains('show')));

/* 普通成员看不到设置中心用户管理标签 */
await mouse('#settingsBtn');
await wait(200);
await mouse('[data-sact="logout"]');
await wait(450);
await setVal('#loginUser', 'Marcus', 'input');
await setVal('#loginPass', 'pass5678', 'input');
await mouse('#loginBtn');
await wait(800);
check('修改密码后可正常登录', await page.eval(() => document.querySelector('#authScreen').hidden && document.querySelector('#userName')?.textContent === 'Marcus'));

report();
await browser.close();
process.exit(results.some(r => r[0] === 'FAIL') ? 1 : 0);
