import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
const cdp = resolve('C:/Users/Administrator/.workbuddy/skills/design-taste-frontend/scripts/lib/cdp.mjs');
const { Browser: B } = await import(pathToFileURL(cdp).href);
const browser = await B.launch({ width: 1440, height: 900 });
const page = await browser.newPage({ width: 1440, height: 900 });
await page.goto('http://127.0.0.1:52888/', { settleMs: 800 });
for (let i = 0; i < 40; i++) {
  const n = await page.eval(() => document.querySelectorAll('#spaceTree .tree-row').length).catch(() => 0);
  if (n > 0) break;
  await new Promise(r => setTimeout(r, 400));
}
await new Promise(r => setTimeout(r, 400));
async function drag(x1, y1, x2, y2) {
  await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: x1, y: y1, button: 'left', clickCount: 1, buttons: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: (x1 + x2) / 2, y: (y1 + y2) / 2, button: 'left', buttons: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x2, y: y2, button: 'left', buttons: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x2, y: y2, button: 'left', clickCount: 1, buttons: 0 });
  await new Promise(r2 => setTimeout(r2, 350));
}
async function mouse(selector) {
  const r = await page.eval((s) => {
    const e = document.querySelector(s); if (!e) return null;
    try { if (!e.ownerSVGElement && !e.closest('#plan')) e.scrollIntoView({ block: 'center', inline: 'center' }); } catch (err) {}
    const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  }, selector);
  if (!r) throw new Error('missing ' + selector);
  await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await new Promise(r2 => setTimeout(r2, 250));
}

/* 场景 1：托盘拖高 → 多行网格 */
const hsp = await page.eval(() => { const r = document.querySelector('#hSplit').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; });
await drag(hsp.x, hsp.y, hsp.x, hsp.y - 210);
const trayInfo = await page.eval(() => {
  const cards = document.querySelectorAll('#trayList .tray-card');
  const tops = new Set(Array.from(cards).map(c => Math.round(c.getBoundingClientRect().top)));
  const list = document.querySelector('#trayList').getBoundingClientRect();
  return { rows: tops.size, cards: cards.length, listH: Math.round(list.height), emptyBelow: Math.round(window.innerHeight - list.bottom) };
});
console.log('tray multi-row:', JSON.stringify(trayInfo));
await page.screenshot({ path: resolve('.build/shots-rs/tray-tall.jpg') });

/* 场景 2：左栏拖到最窄 → 按钮不竖排 */
const lsp = await page.eval(() => { const r = document.querySelector('#vSplitL').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; });
await drag(lsp.x, lsp.y, lsp.x - 400, lsp.y); // 拉到下限
const narrow = await page.eval(() => {
  const panel = document.querySelector('#leftPanel').getBoundingClientRect().width;
  const btn = document.querySelector('#addSpaceBtn');
  const bs = btn.getBoundingClientRect();
  const oneLine = bs.height < 50; // 单行高度 ~36
  const batchInfo = document.querySelector('#batchBar').hidden;
  return { panel: Math.round(panel), btnH: Math.round(bs.height), oneLine };
});
console.log('narrow left:', JSON.stringify(narrow));
await page.screenshot({ path: resolve('.build/shots-rs/narrow-left.jpg') });

/* 场景 2b：批量模式在窄栏下 */
await mouse('#batchBtn');
await page.screenshot({ path: resolve('.build/shots-rs/narrow-batch.jpg') });
const batchBtns = await page.eval(() => {
  const del = document.querySelector('#batchDelete').getBoundingClientRect();
  return { delH: Math.round(del.height), delW: Math.round(del.width) };
});
console.log('batch btns:', JSON.stringify(batchBtns));
await mouse('#batchExit');
await page.eval(() => localStorage.clear());
await browser.close();
