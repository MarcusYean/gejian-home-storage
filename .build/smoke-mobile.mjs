/** 手机端 390x844 端到端回归 */
import { resolve } from 'node:path';
import { mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
const cdp = resolve('C:/Users/Administrator/.workbuddy/skills/design-taste-frontend/scripts/lib/cdp.mjs');
const { Browser: B } = await import(pathToFileURL(cdp).href);
const browser = await B.launch({ width: 390, height: 844, mobile: true });
const page = await browser.newPage({ width: 390, height: 844 });
await page.goto('http://127.0.0.1:52889/', { settleMs: 700 });
const results = [];
const wait = (ms) => new Promise(r => setTimeout(r, ms));
const check = (name, cond, detail) => results.push([cond ? 'PASS' : 'FAIL', name, detail || '']);
function report() {
  console.log(results.map(([s, n, d]) => `${s} | ${n}${d ? ' | ' + d : ''}`).join('\n'));
  console.log(`\n${results.filter(r => r[0] === 'PASS').length}/${results.length} PASS`);
}
process.on('unhandledRejection', (e) => { report(); console.error('ERROR', e && e.message); process.exit(1); });
async function mouse(selector) {
  const r = await page.eval((s) => {
    const e = document.querySelector(s); if (!e) return null;
    try { e.scrollIntoView({ block: 'center', inline: 'center' }); } catch (err) {}
    const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  }, selector);
  if (!r) throw new Error('missing element ' + selector);
  await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await wait(180);
}
async function setVal(sel, val, evt = 'input') {
  await page.eval(([s, v, e]) => { const el = document.querySelector(s); if (!el) return; el.value = v; el.dispatchEvent(new Event(e, { bubbles: true })); }, [sel, val, evt]);
  await wait(120);
}

await wait(500);
const setup = await page.eval(() => !document.querySelector('#authSetup').hidden);
await page.eval((isSetup) => {
  const a = document.querySelector(isSetup ? '#setupUser' : '#loginUser');
  const b = document.querySelector(isSetup ? '#setupPass' : '#loginPass');
  a.value = 'Marcus'; a.dispatchEvent(new Event('input', { bubbles: true }));
  b.value = 'pass1234'; b.dispatchEvent(new Event('input', { bubbles: true }));
  if (isSetup) { const c = document.querySelector('#setupPass2'); c.value = 'pass1234'; c.dispatchEvent(new Event('input', { bubbles: true })); }
}, setup);
await mouse(setup ? '#setupBtn' : '#loginBtn');
await wait(900);

/* 1. 手机布局无横向溢出 */
const ov = await page.eval(() => ({ sw: document.documentElement.scrollWidth, iw: window.innerWidth, nav: document.querySelector('.mobile-nav').offsetHeight }));
check('手机无横向溢出', ov.sw <= ov.iw + 1, JSON.stringify(ov));

/* 2. 物品页卡片视图 */
await mouse('#viewTabs [data-view="items"]');
await wait(250);
const cards = await page.eval(() => ({
  cards: document.querySelectorAll('#itemsCards .icard').length,
  tableHidden: getComputedStyle(document.querySelector('.items-table')).display === 'none',
  cardsShown: getComputedStyle(document.querySelector('#itemsCards')).display !== 'none',
  filtersCollapsed: getComputedStyle(document.querySelector('#itemsFilterWrap')).display === 'none',
  chipRowWidth: document.querySelector('.icard-tags') ? document.querySelector('.icard-tags').getBoundingClientRect().width : 0
}));
check('物品页显示卡片而非挤压表格、筛选默认收起', cards.cards > 5 && cards.tableHidden && cards.cardsShown && cards.filtersCollapsed, JSON.stringify(cards));

/* 3. 筛选展开与生效 */
await mouse('#itemsFilterToggle');
await wait(180);
check('筛选面板可展开', await page.eval(() => getComputedStyle(document.querySelector('#itemsFilterWrap')).display !== 'none'));
await setVal('#itemsCatFilter', '布艺', 'change');
await wait(200);
const filtered = await page.eval(() => document.querySelectorAll('#itemsCards .icard').length);
check('类别筛选作用于卡片列表', filtered > 0 && filtered < cards.cards, String(filtered));
await setVal('#itemsCatFilter', '', 'change');
await mouse('#itemsFilterToggle');

/* 4. 连续添加 + 保存按钮无需滚动 */
await mouse('#itemCreateToggle');
await wait(180);
const saveVisible = await page.eval(() => {
  const r = document.querySelector('#icSave').getBoundingClientRect();
  return r.top >= 0 && r.bottom <= window.innerHeight;
});
check('新建物品保存按钮在首屏可见', saveVisible);
await setVal('#icName', '手机测试羽绒被');
const live = await page.eval(() => Array.from(document.querySelectorAll('#icTags button.on')).map(b => b.dataset.icTag));
check('手机端实时多标签匹配', live.length >= 3, JSON.stringify(live));
await mouse('#icSave');
await wait(250);
const after = await page.eval(() => ({
  open: !document.querySelector('#itemCreateForm').hidden,
  name: document.querySelector('#icName').value,
  found: Array.from(document.querySelectorAll('#itemsCards .icard-name')).some(e => e.textContent === '手机测试羽绒被')
}));
check('手机端保存后清空并可连续添加', after.open && after.name === '' && after.found, JSON.stringify(after));
await mouse('#icCancel');

/* 5. 卡片详情 → 右侧抽屉 */
await mouse('#itemsCards .icard [data-iopen]');
await wait(250);
check('点卡片详情打开右侧属性抽屉', await page.eval(() => document.querySelector('#rightPanel').classList.contains('open') && document.querySelector('#propBody .insp-title')?.textContent === '物品属性'));
await mouse('#rightPanel .drawer-close');
await wait(200);

/* 6. 设置中心 */
await mouse('#mMore');
await wait(180);
await mouse('[data-m="settings"]');
await wait(250);
const set = await page.eval(() => ({
  open: document.querySelector('#settingsModal').classList.contains('show'),
  foot: document.querySelector('.set-foot').getBoundingClientRect().bottom <= window.innerHeight,
  cols: getComputedStyle(document.querySelector('.set-grid')).gridTemplateColumns.split(' ').length
}));
check('设置中心手机端完整可用', set.open && set.foot && set.cols === 2, JSON.stringify(set));
await mouse('[data-sact="close"]');

/* 7. 深色主题下无溢出 */
await mouse('#mTheme');
await wait(250);
const dark = await page.eval(() => ({ theme: document.documentElement.getAttribute('data-theme'), sw: document.documentElement.scrollWidth, iw: window.innerWidth }));
check('深色主题无横向溢出', dark.theme === 'dark' && dark.sw <= dark.iw + 1, JSON.stringify(dark));

report();
await browser.close();
process.exit(results.some(r => r[0] === 'FAIL') ? 1 : 0);
