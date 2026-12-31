/** 专项回归：连续添加物品 / 输入清空 / 照片上传 / 名称自动匹配多标签 */
import { resolve } from 'node:path';
import { writeFileSync, existsSync, readdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
const cdp = resolve('C:/Users/Administrator/.workbuddy/skills/design-taste-frontend/scripts/lib/cdp.mjs');
const { Browser: B } = await import(pathToFileURL(cdp).href);

const browser = await B.launch({ width: 1440, height: 900 });
const page = await browser.newPage({ width: 1440, height: 900 });
await page.goto('http://127.0.0.1:52888/', { settleMs: 700 });
const results = [];
const check = (name, cond, detail) => results.push([cond ? 'PASS' : 'FAIL', name, detail || '']);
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
  await wait(200);
}
async function setVal(selector, val, evt = 'input') {
  await page.eval(([s, v, e]) => {
    const el = document.querySelector(s); if (!el) return;
    el.value = v;
    el.dispatchEvent(new Event(e, { bubbles: true }));
  }, [selector, val, evt]);
  await wait(150);
}
async function pressEnter(selector) {
  await page.eval((s) => {
    const el = document.querySelector(s);
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  }, selector);
  await wait(250);
}

/* 1. 初始化管理员 */
await wait(500);
await setVal('#setupUser', 'Marcus');
await setVal('#setupPass', 'pass1234');
await setVal('#setupPass2', 'pass1234');
await mouse('#setupBtn');
await wait(1000);
check('初始化进入主界面', await page.eval(() => document.querySelector('#authScreen').hidden && !document.querySelector('#app').hidden));

/* 2. 物品管理页：输入名称实时多标签 + 保存清空 + 连续添加 */
await mouse('#viewTabs [data-view="items"]');
await wait(250);
const before = await page.eval(() => document.querySelectorAll('#itemsRows tr').length);
await mouse('#itemCreateToggle');
await setVal('#icName', '冬季羽绒被');
const liveTags = await page.eval(() => Array.from(document.querySelectorAll('#icTags button.on')).map(b => b.dataset.icTag));
check('输入名称实时自动匹配多个标签', liveTags.length >= 2, JSON.stringify(liveTags));
await mouse('#icSave');
await wait(300);
const after1 = await page.eval(() => ({
  formOpen: !document.querySelector('#itemCreateForm').hidden,
  name: document.querySelector('#icName').value,
  cat: document.querySelector('#icCat').value,
  note: document.querySelector('#icNote').value,
  focused: document.activeElement && document.activeElement.id,
  rows: document.querySelectorAll('#itemsRows tr').length,
  photoTagChips: Array.from(document.querySelectorAll('#icTags button.on')).length,
  found: Array.from(document.querySelectorAll('#itemsRows tr')).some(r => r.textContent.includes('冬季羽绒被'))
}));
check('保存后输入清空、表单保持展开且聚焦名称、可连续添加', after1.formOpen && after1.name === '' && after1.cat === '' && after1.note === '' && after1.focused === 'icName' && after1.rows === before + 1 && after1.photoTagChips === 0 && after1.found, JSON.stringify(after1));

await setVal('#icName', '不锈钢保温杯');
const tags2 = await page.eval(() => Array.from(document.querySelectorAll('#icTags button.on')).map(b => b.dataset.icTag));
check('第二件物品自动匹配多标签', tags2.length >= 3, JSON.stringify(tags2));
await pressEnter('#icName');
await wait(300);
const after2 = await page.eval(() => ({
  name: document.querySelector('#icName').value,
  rows: document.querySelectorAll('#itemsRows tr').length,
  found: Array.from(document.querySelectorAll('#itemsRows tr')).some(r => r.textContent.includes('不锈钢保温杯'))
}));
check('回车连续保存第二件且清空', after2.name === '' && after2.rows === before + 2 && after2.found, JSON.stringify(after2));

/* 3. 照片上传：选中物品 → 检查器上传 → 服务器落盘 + 页面显示 */
const row = await page.eval(() => {
  const r = Array.from(document.querySelectorAll('#itemsRows tr')).find(x => x.textContent.includes('不锈钢保温杯'));
  const b = r.querySelector('[data-iopen]');
  return b ? b.dataset.iopen : null;
});
await mouse(`[data-iopen="${row}"]`);
await wait(250);
check('选中物品后右侧检查器显示上传按钮', await page.eval(() => !document.querySelector('#propBody').hidden && !!document.querySelector('#propBody [data-iact="photo-upload"]')));

const png = resolve('.build/testdata-fix/test-photo.png');
writeFileSync(png, Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64'));
const doc0 = await page.send('DOM.getDocument', { depth: -1 });
const q = await page.send('DOM.querySelector', { nodeId: doc0.root.nodeId, selector: '#photoInput' });
await page.send('DOM.setFileInputFiles', { nodeId: q.nodeId, files: [png] });
await wait(1400);
const photoState = await page.eval(async () => {
  const img = document.querySelector('#propBody .item-photo img');
  let fetchInfo = null;
  if (img) {
    try {
      const r = await fetch(img.getAttribute('src'));
      const b = await r.blob();
      fetchInfo = { status: r.status, type: r.headers.get('content-type'), size: b.size };
    } catch (e) { fetchInfo = { error: String(e) }; }
  }
  return {
    hasImg: !!img,
    src: img ? img.getAttribute('src') : '',
    complete: img ? img.complete : false,
    naturalWidth: img ? img.naturalWidth : 0,
    fetchInfo,
    removeBtn: !!document.querySelector('#propBody [data-iact="photo-remove"]'),
    toast: document.querySelector('#toast') ? document.querySelector('#toast').textContent : ''
  };
});
const photosDir = resolve('.build/testdata-fix');
const uDirs = existsSync(photosDir) ? readdirSync(photosDir).filter(x => x.startsWith('u_')) : [];
const photoFiles = uDirs.length ? readdirSync(resolve(photosDir, uDirs[0], 'photos')) : [];
check('照片上传成功并显示于检查器且落盘', photoState.hasImg && photoState.naturalWidth > 0 && photoState.removeBtn && photoFiles.includes(row + '.jpg'), JSON.stringify({ ...photoState, photoFiles }));

/* 4. 托盘连续添加 */
await mouse('#viewTabs [data-view="canvas"]');
await wait(250);
await mouse('#trayAddBtn');
const trayBefore = await page.eval(() => document.querySelectorAll('#trayList [data-item]').length);
await setVal('#trayNewName', '折叠露营椅');
await pressEnter('#trayNewName');
await wait(300);
const trayAfter = await page.eval(() => ({
  open: !document.querySelector('#trayCreateForm').hidden,
  name: document.querySelector('#trayNewName').value,
  count: document.querySelectorAll('#trayList [data-item]').length
}));
check('托盘回车连续添加且清空', trayAfter.open && trayAfter.name === '' && trayAfter.count === trayBefore + 1, JSON.stringify({ trayBefore, ...trayAfter }));

console.log(results.map(([s, n, d]) => `${s} | ${n}${d ? ' | ' + d : ''}`).join('\n'));
console.log(`\n${results.filter(r => r[0] === 'PASS').length}/${results.length} PASS`);
await browser.close();
process.exit(results.some(r => r[0] === 'FAIL') ? 1 : 0);
