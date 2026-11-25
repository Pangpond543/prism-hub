// Quick launcher (Ctrl+Alt+P from anywhere): type part of an app's name or what you want to do — open an app,
// one of its actions (record the screen, open a video…), its guide, or a Prism Hub page. Enter runs it.
import { api, T, lang, esc, setTheme, savedTheme, setLook, savedLook, recall, remember } from './core.js';
import { icon, hydrateIcons } from './icons.js';
import { translateDom } from './i18n.js';
import { tile } from './logo.js';

const $ = (id) => document.getElementById(id);
let apps = [], rel = {}, items = [], sel = 0;
const freq = () => { try { return JSON.parse(recall('hub.qfreq', '{}')); } catch { return {}; } };
const bumpFreq = (id) => { const f = freq(); f[id] = (f[id] || 0) + 1; remember('hub.qfreq', JSON.stringify(f)); };

function catalog() {
  const L = (a, b) => (lang === 'en' ? b : a);
  const out = [];
  for (const a of apps) {
    const inst = !!a.install, upd = rel[a.key] && rel[a.key].hasUpdate && a.install && a.install.kind !== 'dev';
    const base = `${a.name} ${a.name.replace('Prism ', '')} ${a.th} ${a.en} ${a.kw}`;
    if (inst) out.push({ id: `open:${a.key}`, app: a, title: a.running ? T`สลับไปที่ ${a.name}` : T`เปิด ${a.name}`, sub: L(a.th, a.en), text: base, tag: a.running ? T`เปิดอยู่` : upd ? T`มีอัปเดต` : '', tagUpd: upd && !a.running, run: () => launch(a.key) });
    else if (a.repo) out.push({ id: `install:${a.key}`, app: a, title: T`ติดตั้ง ${a.name}`, sub: L(a.th, a.en), text: base + ' install ติดตั้ง', run: () => show({ key: a.key }) });
    if (inst) for (const ac of a.actions || []) out.push({ id: `act:${a.key}:${ac.id}`, app: a, title: L(ac.th, ac.en), sub: a.name, text: `${L(ac.th, ac.en)} ${ac.th} ${ac.en} ${ac.kw || ''} ${a.name} ${a.kw}`, run: () => launch(a.key, ac) });
    if (upd) out.push({ id: `upd:${a.key}`, app: a, title: T`อัปเดต ${a.name} เป็น v${rel[a.key].latest.version}`, sub: T`เปิดใน Prism Hub`, text: `${a.name} update อัปเดต`, run: () => show({ key: a.key }) });
    if (a.guide) out.push({ id: `guide:${a.key}`, app: a, title: T`คู่มือ ${a.name}`, sub: T`เปิดหน้าเว็บคู่มือ`, text: `${a.name} ${a.name.replace('Prism ', '')} guide help คู่มือ วิธีใช้`, minor: true, run: () => api.invoke('hub:open', { what: 'guide', key: a.key }) });
    if (inst) out.push({ id: `folder:${a.key}`, app: a, title: T`เปิดโฟลเดอร์ ${a.name}`, sub: T`ที่อยู่ของโปรแกรม`, text: `${a.name} ${a.name.replace('Prism ', '')} folder โฟลเดอร์`, minor: true, run: () => api.invoke('hub:open', { what: 'folder', key: a.key }) });
  }
  const cmd = (id, ic, title, sub, text, run) => out.push({ id, ic, title, sub, text: `${title} ${text}`, cmdItem: true, run });
  cmd('hub', 'apps', T`เปิด Prism Hub`, T`ดูแอปทั้งหมด`, 'hub home main', () => show({ view: 'apps' }));
  cmd('check', 'refresh', T`ตรวจหาอัปเดต`, T`ถาม GitHub ว่ามีเวอร์ชันใหม่ไหม`, 'update check อัปเดต ตรวจ', () => { api.invoke('hub:check_all', { force: true }); show({ view: 'updates' }); });
  cmd('disk', 'drive', T`ดูพื้นที่ดิสก์ของแอป`, T`ล้างแคชได้`, 'disk space storage พื้นที่ ดิสก์ แคช cache', () => show({ view: 'disk' }));
  cmd('stats', 'chart', T`ดูสถิติการใช้`, T`ใช้แอปไหนไปเท่าไร`, 'stats usage time สถิติ เวลา', () => show({ view: 'stats' }));
  cmd('care', 'shield', T`ตรวจสุขภาพเครื่อง`, T`ซ่อม shortcut · เปิดพร้อม Windows`, 'health fix repair startup ตรวจ ซ่อม สุขภาพ', () => show({ view: 'care' }));
  cmd('backup', 'box', T`สำรอง / กู้คืนการตั้งค่า`, T`ไฟล์ .zip เดียว`, 'backup restore สำรอง กู้คืน', () => show({ view: 'care' }));
  cmd('settings', 'sliders', T`ตั้งค่า Prism Hub`, T`ปุ่มลัด · แจ้งเตือน`, 'settings hotkey ตั้งค่า', () => show({ view: 'settings' }));
  cmd('site', 'globe', T`เว็บไซต์ Prism`, T`คู่มือทุกแอป`, 'website web site เว็บ', () => api.invoke('hub:open', { what: 'site' }));
  return out;
}

const norm = (s) => String(s).toLowerCase();
function score(it, q) {
  if (!q) return 0;
  const words = norm(q).split(/\s+/).filter(Boolean);
  const title = norm(it.title), text = norm(it.text);
  let s = 0;
  for (const w of words) {
    if (title.startsWith(w)) s += 30;
    else if (title.split(/\s+/).some((x) => x.startsWith(w))) s += 22;
    else if (title.includes(w)) s += 14;
    else if (text.includes(w)) s += 8;
    else return -1;
  }
  return s - (it.minor ? 6 : 0) + Math.min(10, (freq()[it.id] || 0) * 2);
}
function mark(s, q) {
  let h = esc(s);
  for (const w of norm(q).split(/\s+/).filter((x) => x.length > 0)) {
    const i = h.toLowerCase().indexOf(esc(w).toLowerCase());
    if (i >= 0) { h = `${h.slice(0, i)}<mark>${h.slice(i, i + esc(w).length)}</mark>${h.slice(i + esc(w).length)}`; break; }
  }
  return h;
}

function render() {
  const q = $('q-in').value.trim();
  const all = catalog();
  let list;
  if (!q) {
    // nothing typed: open apps first, then the most used, then the rest of the installed apps, then commands
    const f = freq();
    const opens = all.filter((x) => x.id.startsWith('open:') || x.id.startsWith('upd:'));
    opens.sort((a, b) => (b.app.running - a.app.running) || ((f[b.id] || 0) - (f[a.id] || 0)));
    list = [...opens, ...all.filter((x) => x.cmdItem && ['check', 'hub'].includes(x.id))];
  } else {
    list = all.map((x) => [x, score(x, q)]).filter(([, s]) => s >= 0).sort((a, b) => b[1] - a[1]).map(([x]) => x);
  }
  items = list.slice(0, 40);
  sel = Math.min(sel, Math.max(0, items.length - 1));
  $('q-list').innerHTML = items.length ? items.map((it, i) => `
    <button class="q-item${i === sel ? ' on' : ''}" data-i="${i}">
      <span class="q-tile${it.cmdItem ? ' cmd' : ''}">${it.cmdItem ? icon(it.ic) : tile(it.app.key, it.app.name)}</span>
      <span class="q-txt"><b>${mark(it.title, q)}</b><span>${esc(it.sub || '')}</span></span>
      ${it.tag ? `<span class="q-tag${it.tagUpd ? ' upd' : ''}">${esc(it.tag)}</span>` : ''}
      <span class="q-num">${i < 9 ? `Ctrl+${i + 1}` : ''}</span>
    </button>`).join('') : `<div class="q-empty">${T`ไม่พบ “${esc(q)}” — ลองพิมพ์ชื่อแอป เช่น “อัดจอ” หรือ “code”`}</div>`;
  const on = $('q-list').querySelector('.q-item.on'); if (on) on.scrollIntoView({ block: 'nearest' });
}
function move(d) { if (!items.length) return; sel = (sel + d + items.length) % items.length; render(); }
async function run(i) {
  const it = items[i]; if (!it) return;
  bumpFreq(it.id);
  await api.invoke('quick:hide');
  it.run();
}
async function launch(key, ac) {
  const r = await api.invoke('hub:launch', { key, args: (ac && ac.args) || [], pick: (ac && ac.pick) || '' });
  if (!r.ok && r.reason !== 'cancel') show({ key });
}
const show = (x) => api.invoke('hub:show', x);

async function refresh() {
  const st = await api.invoke('hub:state');
  apps = (st && st.apps) || [];
  render();
  // update info from the cache only (no network here)
  await Promise.all(apps.filter((a) => a.repo).map(async (a) => { rel[a.key] = await api.invoke('hub:rel', { key: a.key }); }));
  render();
}
function open() {
  setTheme(savedTheme()); setLook(savedLook()); // follow the main window's choice
  $('q-in').value = ''; sel = 0;
  render();
  $('q').classList.remove('show');
  requestAnimationFrame(() => requestAnimationFrame(() => $('q').classList.add('show')));
  setTimeout(() => $('q-in').focus(), 30);
  refresh();
}

translateDom(document.body);
hydrateIcons();
$('q-in').addEventListener('input', () => { sel = 0; render(); });
addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { e.preventDefault(); if ($('q-in').value) { $('q-in').value = ''; render(); } else api.invoke('quick:hide'); }
  else if (e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey)) { e.preventDefault(); move(1); }
  else if (e.key === 'ArrowUp' || (e.key === 'Tab' && e.shiftKey)) { e.preventDefault(); move(-1); }
  else if (e.key === 'Enter') { e.preventDefault(); run(sel); }
  else if (e.ctrlKey && /^[1-9]$/.test(e.key)) { e.preventDefault(); run(+e.key - 1); }
});
$('q-list').addEventListener('pointermove', (e) => { const b = e.target.closest('.q-item'); if (b && +b.dataset.i !== sel) { sel = +b.dataset.i; $('q-list').querySelectorAll('.q-item').forEach((x, i) => x.classList.toggle('on', i === sel)); } });
$('q-list').addEventListener('click', (e) => { const b = e.target.closest('.q-item'); if (b) run(+b.dataset.i); });
// clicking anywhere else on the screen closes it
addEventListener('blur', () => { setTimeout(() => { if (!document.hasFocus()) api.invoke('quick:hide'); }, 120); });
api.on('quick:show', open);
api.invoke('app:ready');
open();
