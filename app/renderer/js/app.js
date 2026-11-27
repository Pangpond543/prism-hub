// Prism Hub — main window: every Prism app as a card (open / update / install / repair / uninstall), updates +
// release history, disk use, usage statistics, health check, start-with-Windows, settings backup, Hub settings.
// Rust does the work (main.rs); this page only shows it and asks.
import { api, native, T, lang, theme, setTheme, savedTheme, setLook, savedLook, remember, recall, toast, htmlBox, confirmBox, ctxMenu, hideCtx, esc, $, bus } from './core.js';
import { icon, hydrateIcons } from './icons.js';
import { translateDom, tr } from './i18n.js';
import { startBackground } from './bg.js';
import { renderMd } from './md.js';
import { tile, brandColor } from './logo.js';

addEventListener('error', (e) => api.invoke('app:log', 'JS error: ' + e.message + ' @' + (e.filename || '').split('/').pop() + ':' + e.lineno));
addEventListener('unhandledrejection', (e) => api.invoke('app:log', 'JS rejection: ' + (e.reason && (e.reason.stack || e.reason.message) || e.reason)));

/* ------------------------------------------------------------------ state */
const S = {
  apps: [], rel: {}, jobs: {}, disk: {}, usage: null, health: null, settings: {}, hubStartup: {}, guideBase: '',
  view: 'apps', filter: recall('hub.filter', 'all'), sort: recall('hub.sort', 'suite'), query: '', sel: null, focus: 0,
  checking: false, checkedAt: 0, statRange: +recall('hub.range', '7') || 7, histKey: recall('hub.hist', ''), notesOpen: {},
};
const byKey = (k) => S.apps.find((a) => a.key === k);
const name = (a) => a.name;
const desc = (a) => (lang === 'en' ? a.en : a.th) || '';
const installed = (a) => !!a.install;
const isDev = (a) => a.install && a.install.kind === 'dev';
const relOf = (a) => S.rel[a.key] || null;
const hasUpd = (a) => { const r = relOf(a); return !!(r && r.hasUpdate && !isDev(a)); };
const latestVer = (a) => { const r = relOf(a); return r && r.ok && r.latest ? r.latest.version : ''; };

/* ------------------------------------------------------------------ helpers */
const fmtBytes = (b) => { if (!b) return '0 B'; const u = ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0; while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; } return `${b.toFixed(b >= 100 || i === 0 ? 0 : 1)} ${u[i]}`; };
const fmtMin = (secs) => { const m = Math.round((secs || 0) / 60); if (m < 60) return T`${m} นาที`; const h = Math.floor(m / 60), r = m % 60; return r ? T`${h} ชม. ${r} นาที` : T`${h} ชม.`; };
const ago = (ms) => {
  if (!ms) return '';
  const s = Math.max(0, (Date.now() - ms) / 1000);
  if (s < 60) return T`เมื่อสักครู่`;
  if (s < 3600) return T`${Math.floor(s / 60)} นาทีที่แล้ว`;
  if (s < 86400) return T`${Math.floor(s / 3600)} ชั่วโมงที่แล้ว`;
  return T`${Math.floor(s / 86400)} วันที่แล้ว`;
};
const fmtDate = (iso) => { if (!iso) return ''; try { return new Date(iso).toLocaleDateString(lang === 'en' ? 'en-GB' : 'th-TH', { day: 'numeric', month: 'short', year: 'numeric' }); } catch { return iso.slice(0, 10); } };
const kindLabel = (k) => ({ setup: T`ติดตั้งด้วย Setup`, portable: T`แบบพกพา (Portable)`, dev: T`สำเนาพัฒนา (build เอง)` }[k] || k);
const kindShort = (k) => ({ setup: 'Setup', portable: 'Portable', dev: T`พัฒนา` }[k] || k);
const debounce = (fn, ms) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };

// release notes are written "### ภาษาไทย … ### English …": show the part in the current language
function notesFor(body) {
  const s = String(body || '').replace(/\r\n?/g, '\n');
  const th = s.match(/^###\s*ภาษาไทย\s*$/m), en = s.match(/^###\s*English\s*$/m);
  if (!th || !en) return s.replace(/^##\s+Prism[^\n]*\n/m, '').trim();
  const [a, b] = th.index < en.index ? [th, en] : [en, th];
  const first = s.slice(a.index + a[0].length, b.index), second = s.slice(b.index + b[0].length);
  const pick = (lang === 'en') === (a === en) ? first : second;
  return pick.replace(/\n-{3,}\s*$/m, '').replace(/^\s*-{3,}\s*$/gm, '').trim();
}

const WHY = () => ({
  norepo: T`แอปนี้ยังไม่ได้ขึ้น GitHub — ติดตั้ง / อัปเดตจาก Hub ไม่ได้`,
  notfound: T`ไม่พบหน้า GitHub ของแอปนี้`,
  network: T`เชื่อมต่อ GitHub ไม่ได้ — ตรวจอินเทอร์เน็ตแล้วลองใหม่`,
  ratelimit: T`GitHub ให้ถามได้ชั่วโมงละ 60 ครั้ง — ลองใหม่ในอีกสักพัก`,
  noversion: T`ยังไม่มีเวอร์ชันที่ปล่อยบน GitHub`,
  noasset: T`เวอร์ชันนี้ไม่มีไฟล์สำหรับติดตั้งอัตโนมัติ — เปิดหน้า GitHub เพื่อโหลดเอง`,
  notprism: T`ไฟล์ที่ดาวน์โหลดมาไม่ใช่โปรแกรมที่ถูกต้อง — ไม่ได้ติดตั้ง`,
  extract: T`แตกไฟล์ไม่สำเร็จ`, layout: T`คัดลอกไฟล์ลงโฟลเดอร์โปรแกรมไม่สำเร็จ`, setup: T`ตัวติดตั้งทำงานไม่สำเร็จ`,
  close: T`ปิดแอปไม่สำเร็จ — ปิดเองแล้วลองใหม่`, cancel: T`ยกเลิกแล้ว`, running: T`แอปเปิดอยู่`,
  dev: T`นี่คือสำเนาที่ build เองจากโค้ด — Hub ไม่เขียนทับ (อัปเดตด้วยการ build ใหม่ หรือจากในแอป)`,
  missing: T`ยังไม่ได้ติดตั้งแอปนี้`, installed: T`ติดตั้งอยู่แล้ว`, busy: T`กำลังทำงานกับแอปนี้อยู่`,
  uptodate: T`เป็นเวอร์ชันล่าสุดอยู่แล้ว`, folder: T`แอปอยู่ในโฟลเดอร์ที่มีไฟล์อื่นปน — เปิดโฟลเดอร์แล้วลบเองเพื่อความปลอดภัย`,
  recycle: T`ย้ายไปถังขยะไม่สำเร็จ`, uninstall: T`ตัวถอนการติดตั้งทำงานไม่สำเร็จ`, nouninstaller: T`ไม่พบตัวถอนการติดตั้ง`,
  start: T`เปิดแอปไม่สำเร็จ`, nodata: T`แอปนี้ยังไม่มีข้อมูลในเครื่อง`, noguide: T`ยังไม่มีหน้าคู่มือของแอปนี้`,
  wrongexe: T`ไฟล์ที่เลือกไม่ใช่โปรแกรมของแอปนี้`, notbackup: T`ไฟล์นี้ไม่ใช่ไฟล์สำรองของ Prism`, zip: T`สร้างไฟล์ .zip ไม่สำเร็จ`,
  safety: T`สำรองการตั้งค่าปัจจุบันก่อนกู้คืนไม่สำเร็จ — ไม่ได้กู้คืน`, write: T`เขียนไฟล์ไม่ได้`,
  disk: T`ที่ในดิสก์ไม่พอ — ลบไฟล์ที่ไม่ใช้ (ดูได้ใน Prism Size) แล้วลองใหม่`, crash: T`เกิดข้อผิดพลาดระหว่างทำงาน — ลองใหม่ หรือเลือก "ซ่อม"`,
});
const why = (r) => WHY()[r && r.reason] || T`เกิดข้อผิดพลาด`;

/* ------------------------------------------------------------ about/update */
const AUTHOR = 'Thanakorn Damrikitjaroen', MODEL = 'Claude Opus 5.5';
const PURPOSE = 'Prism Hub is the home of every Prism app: open them, see what is new, update, install, repair or remove them, check that your PC is ready, back up their settings, and see how you use them. It works on your PC and only asks GitHub for new versions.';
async function showInfo() {
  const info = await api.invoke('about:info');
  const link = info.repo ? `https://github.com/${info.repo}` : '';
  htmlBox(`
    <div class="about">
      <div class="prism-logo big"><i></i><i></i><i></i><b class="lg"><svg viewBox="18 18 64 64" aria-hidden="true"><rect x="25" y="25" width="21" height="21" rx="6.5" fill="#fff"/><rect x="54" y="25" width="21" height="21" rx="6.5" fill="#fff"/><rect x="25" y="54" width="21" height="21" rx="6.5" fill="#fff"/><circle cx="64.5" cy="64.5" r="11" fill="#fff"/></svg></b></div>
      <h3>Prism Hub <small>v${esc(info.version)}</small></h3>
      <p class="about-purpose">${esc(PURPOSE)}</p>
      <dl class="kv">
        <dt>${T`เวอร์ชัน`}</dt><dd>${esc(info.version)} · Tauri ${esc(info.tauri || '')} · ${T`${info.apps || 0} แอปในรายการ`}</dd>
        <dt>${T`ผู้พัฒนา`}</dt><dd>${AUTHOR}</dd>
        <dt>${T`โมเดล AI ที่สร้าง`}</dt><dd>${MODEL}</dd>
        <dt>GitHub</dt><dd>${link ? `<a href="#" id="about-repo">${esc(link)}</a>` : T`<span class="muted">ยังไม่ได้ตั้งค่าลิงก์</span>`}</dd>
      </dl>
      <div class="about-update" id="about-update"><span class="muted">${link ? T`กดเพื่อตรวจว่ามีเวอร์ชันใหม่บน GitHub หรือไม่` : T`ใส่ชื่อ repository ในไฟล์ prism.config.json (เช่น "owner/prism") เพื่อเปิดใช้การอัปเดต`}</span></div>
      <div class="modal-btns"><button class="pill-btn" data-x>${T`ปิด`}</button><button class="pill-btn primary" id="about-check">${icon('refresh')}<span>${T`ตรวจหาอัปเดต`}</span></button></div>
    </div>`, (m, close) => {
    hydrateLogo(m);
    const box = m.querySelector('#about-update'), btn = m.querySelector('#about-check');
    const say = (html) => { box.innerHTML = html; };
    const whyU = (r) => ({
      norepo: T`ยังไม่ได้ตั้งค่าลิงก์ GitHub — ใส่ชื่อ repository ในไฟล์ prism.config.json`,
      notfound: T`ไม่พบ repository นี้บน GitHub`, noversion: T`repository นี้ยังไม่มีเลขเวอร์ชัน`,
      network: T`เชื่อมต่อ GitHub ไม่ได้ — ตรวจอินเทอร์เน็ตแล้วลองใหม่`, uptodate: T`เป็นเวอร์ชันล่าสุดอยู่แล้ว`,
      extract: T`แตกไฟล์อัปเดตไม่สำเร็จ`, layout: T`ไฟล์อัปเดตมีโครงสร้างไม่ถูกต้อง`, notprism: T`ไฟล์ที่ดาวน์โหลดมาไม่ใช่โปรแกรม Prism`,
      build: T`คอมไพล์เวอร์ชันใหม่ไม่สำเร็จ — ต้องติดตั้ง Rust (cargo) ในเครื่องนี้`,
      noasset: T`เวอร์ชันใหม่ยังไม่มีไฟล์สำหรับอัปเดตอัตโนมัติ — กดลิงก์ GitHub ด้านบนเพื่อดาวน์โหลดเอง`,
    }[r.reason] || T`เกิดข้อผิดพลาดระหว่างอัปเดต`);
    m.querySelector('[data-x]').onclick = () => close(null);
    if (link) m.querySelector('#about-repo').onclick = (e) => { e.preventDefault(); api.invoke('about:openRepo'); };
    const off = api.on('update:step', ({ step }) => {
      const label = { download: T`กำลังดาวน์โหลด`, extract: T`กำลังแตกไฟล์`, copy: T`กำลังติดตั้ง`, build: T`กำลังคอมไพล์โปรแกรม (Rust)` }[step] || step;
      say(`<span>${label}…</span><div class="progress indet"><i></i></div>`);
    });
    const apply = async () => {
      btn.disabled = true;
      say(T`<span>กำลังดาวน์โหลด…</span><div class="progress indet"><i></i></div>`);
      const r = await api.invoke('update:apply');
      if (!r.ok) { say(`<span class="bad">${esc(whyU(r))}</span>`); btn.disabled = false; return; }
      say(`<span class="good">${T`ติดตั้งเวอร์ชัน ${esc(r.version)} แล้ว — เริ่มโปรแกรมใหม่เพื่อใช้งาน`}</span>`);
      btn.innerHTML = T`<span>เริ่มโปรแกรมใหม่</span>`; btn.disabled = false;
      btn.onclick = () => { off(); api.invoke('app:relaunch'); };
    };
    btn.onclick = async () => {
      btn.disabled = true;
      say(T`<span>กำลังตรวจสอบ…</span><div class="progress indet"><i></i></div>`);
      const r = await api.invoke('update:check');
      btn.disabled = false;
      if (!r.ok) { say(`<span class="bad">${esc(whyU(r))}</span>`); return; }
      if (!r.hasUpdate) { say(`<span class="good">${T`เป็นเวอร์ชันล่าสุดอยู่แล้ว (v${esc(r.current)})`}</span>`); return; }
      say(`<span class="good">${T`มีเวอร์ชันใหม่ v${esc(r.latest)} (ตอนนี้ใช้ v${esc(r.current)})`}</span>`);
      btn.innerHTML = `${icon('download')}<span>${T`อัปเดตเลย`}</span>`;
      btn.onclick = apply;
    };
  });
}
// the Prism mark (squares) gets Prism Hub's glyph — same markup as the title bar
function hydrateLogo(root) {
  const g = document.querySelector('#titlebar .prism-logo b.lg');
  root.querySelectorAll('.prism-logo').forEach((l) => { if (!l.querySelector('b.lg') && g) l.appendChild(g.cloneNode(true)); });
}

/* ------------------------------------------------------------------ data */
async function loadState() {
  const st = await api.invoke('hub:state');
  if (!st || !Array.isArray(st.apps)) return;
  S.apps = st.apps; S.hotkeyOk = st.hotkeyOk; S.guideBase = st.guideBase || ''; S.hubStartup = st.hubStartup || {};
  for (const k of st.busy || []) if (!S.jobs[k]) S.jobs[k] = { step: 'busy', f: -1 };
  renderAll();
}
const refreshState = debounce(loadState, 250);
async function loadRel(force) {
  const list = S.apps.filter((a) => a.repo);
  await Promise.all(list.map(async (a) => { S.rel[a.key] = await api.invoke('hub:rel', { key: a.key, force: !!force }); }));
  S.checkedAt = Date.now();
  renderAll();
}
function checkNow() {
  if (S.checking) return;
  S.checking = true; renderUpdHead();
  api.invoke('hub:check_all', { force: true });
}

/* ------------------------------------------------------------------ apps view */
function sorted(list) {
  const used = usagePerApp(30);
  const last = lastUsed();
  const by = {
    suite: () => 0,
    name: (a, b) => name(a).localeCompare(name(b)),
    used: (a, b) => (used[b.key] || 0) - (used[a.key] || 0),
    recent: (a, b) => (last[b.key] || '').localeCompare(last[a.key] || ''),
  }[S.sort] || (() => 0);
  return [...list].sort((a, b) => (installed(b) - installed(a)) || by(a, b));
}
function matches(a, q) {
  if (!q) return true;
  const hay = `${a.name} ${a.th} ${a.en} ${a.kw}`.toLowerCase();
  return q.toLowerCase().split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
}
const FILTERS = {
  all: () => true, installed: (a) => installed(a), update: (a) => hasUpd(a), open: (a) => a.running, missing: (a) => !installed(a),
};
function visibleApps() { return sorted(S.apps.filter((a) => FILTERS[S.filter](a) && matches(a, S.query))); }

function statusBits(a) {
  const bits = [];
  const j = S.jobs[a.key];
  if (a.running) bits.push(`<span class="st run"><i></i>${T`เปิดอยู่`}</span>`);
  if (installed(a)) bits.push(`<span class="st ver">v${esc(a.install.version || '?')}</span><span class="st kind k-${a.install.kind}">${esc(kindShort(a.install.kind))}</span>`);
  else bits.push(`<span class="st none">${T`ยังไม่ได้ติดตั้ง`}</span>`);
  if (hasUpd(a)) bits.push(`<span class="st upd">${icon('up')}v${esc(latestVer(a))}</span>`);
  else if (installed(a) && a.repo && latestVer(a) && !isDev(a)) bits.push(`<span class="st ok">${icon('check')}${T`ล่าสุด`}</span>`);
  if (!a.repo) bits.push(`<span class="st local" title="${esc(T`ยังไม่ได้ขึ้น GitHub — มีเฉพาะในเครื่องนี้`)}">${T`เฉพาะเครื่องนี้`}</span>`);
  if (j) bits.length = Math.min(bits.length, 2);
  return bits.join('');
}
function jobBar(a) {
  const j = S.jobs[a.key];
  if (!j) return '';
  const label = { check: T`กำลังถาม GitHub`, download: T`กำลังดาวน์โหลด`, close: T`กำลังปิดแอป`, install: T`กำลังติดตั้ง`, extract: T`กำลังแตกไฟล์`, copy: T`กำลังวางไฟล์`, shortcut: T`กำลังสร้าง shortcut`, uninstall: T`กำลังถอนการติดตั้ง`, busy: T`กำลังทำงาน` }[j.step] || j.step;
  const pct = j.f >= 0 ? Math.round(j.f * 100) : -1;
  return `<div class="job"><div class="job-top"><span>${esc(label)}${pct >= 0 ? ` ${pct}%` : '…'}</span>${j.step === 'download' ? `<button class="mini" data-act="cancel" title="${esc(T`ยกเลิก`)}">${icon('x')}</button>` : ''}</div><div class="progress${pct < 0 ? ' indet' : ''}"><i style="width:${Math.max(0, pct)}%"></i></div></div>`;
}
function primaryBtn(a) {
  if (S.jobs[a.key]) return '';
  if (installed(a)) return `<button class="pill-btn primary" data-act="open">${icon('play')}<span>${a.running ? T`สลับไป` : T`เปิด`}</span></button>`;
  if (a.repo) return `<button class="pill-btn primary" data-act="install">${icon('download')}<span>${T`ติดตั้ง`}</span></button>`;
  return `<button class="pill-btn" disabled title="${esc(T`แอปนี้ยังไม่ได้ขึ้น GitHub`)}">${icon('lock')}<span>${T`ยังไม่เปิดให้โหลด`}</span></button>`;
}
function todayMin(a) {
  if (!S.usage) return '';
  const d = S.usage.data.days[S.usage.today] || {};
  const s = d[a.key] ? d[a.key].a : 0;
  return s >= 60 ? `<span class="use">${icon('clock')}${T`วันนี้ ${fmtMin(s)}`}</span>` : '';
}
function cardHtml(a, i) {
  return `<article class="app-card glass${a.running ? ' running' : ''}${installed(a) ? '' : ' missing'}${hasUpd(a) ? ' has-upd' : ''}${S.sel === a.key ? ' sel' : ''}" data-key="${esc(a.key)}" style="--i:${i};--c1:${brandColor(a.key)[1]};--c3:${brandColor(a.key)[3]}" tabindex="-1">
    <div class="ac-top"><div class="ac-logo">${tile(a.key, a.name)}${a.running ? '<i class="ac-dot"></i>' : ''}</div>
      <div class="ac-name"><b>${esc(name(a))}</b><span>${esc(desc(a))}</span></div>
      <button class="icon-btn ac-more" data-act="more" title="${esc(T`เพิ่มเติม`)}">${icon('chev')}</button></div>
    <div class="ac-status">${statusBits(a)}${todayMin(a)}</div>
    ${jobBar(a)}
    <div class="ac-btns">${primaryBtn(a)}${hasUpd(a) && !S.jobs[a.key] ? `<button class="pill-btn upd-btn" data-act="update">${icon('download')}<span>${T`อัปเดต`}</span></button>` : ''}
      <span class="ac-fill"></span>
      ${a.guide ? `<button class="icon-btn" data-act="guide" title="${esc(T`คู่มือบนเว็บ`)}">${icon('book')}</button>` : ''}
      <button class="icon-btn" data-act="details" title="${esc(T`รายละเอียด (Space)`)}">${icon('info')}</button></div>
  </article>`;
}
function renderApps() {
  const list = visibleApps();
  const grid = $('app-grid');
  const n = S.apps.filter(installed).length, open = S.apps.filter((a) => a.running).length, ups = S.apps.filter(hasUpd).length;
  $('apps-sub').textContent = S.apps.length ? T`${S.apps.length} แอป · ติดตั้งแล้ว ${n} · เปิดอยู่ ${open}${ups ? T` · มีอัปเดต ${ups}` : ''}` : T`กำลังค้นหาแอปในเครื่อง…`;
  document.querySelectorAll('#app-filters .chip').forEach((c) => {
    c.classList.toggle('on', c.dataset.f === S.filter);
    const cnt = S.apps.filter(FILTERS[c.dataset.f]).length;
    c.querySelector('b').textContent = cnt || '';
  });
  if (!list.length) {
    grid.innerHTML = `<div class="empty"><div class="big-ico">${icon(S.query ? 'search' : 'apps')}</div><b>${S.query ? T`ไม่พบแอปที่ตรงกับ “${esc(S.query)}”` : S.filter === 'update' ? T`ทุกแอปเป็นเวอร์ชันล่าสุดแล้ว` : T`ไม่มีแอปในกลุ่มนี้`}</b>${S.query || S.filter !== 'all' ? `<button class="pill-btn" id="clear-filter">${T`แสดงทั้งหมด`}</button>` : ''}</div>`;
    const c = $('clear-filter'); if (c) c.onclick = () => { S.query = ''; $('app-search').value = ''; setFilter('all'); };
    return;
  }
  // keep the scroll position and only swap cards that changed (no flicker when a progress bar moves)
  const html = list.map(cardHtml);
  const keys = list.map((a) => a.key).join(',');
  if (grid.dataset.keys === keys && grid.children.length === list.length) {
    list.forEach((a, i) => { const el = grid.children[i]; const h = html[i]; if (el._h !== h) { const t = document.createElement('div'); t.innerHTML = h; const n2 = t.firstElementChild; n2._h = h; n2.classList.add('no-rise'); el.replaceWith(n2); } });
  } else {
    grid.innerHTML = html.join('');
    [...grid.children].forEach((el, i) => { el._h = html[i]; });
    grid.dataset.keys = keys;
  }
  S.focus = Math.min(S.focus, list.length - 1);
}
function setFilter(f) { S.filter = f; remember('hub.filter', f); renderApps(); }

function appMenu(a, x, y) {
  const items = [];
  if (installed(a)) {
    items.push({ icon: 'play', label: a.running ? T`สลับไปที่ ${a.name}` : T`เปิด ${a.name}`, run: () => launch(a.key) });
    for (const ac of a.actions || []) items.push({ icon: ac.pick ? 'open' : 'bolt', label: lang === 'en' ? ac.en : ac.th, run: () => launch(a.key, ac) });
    if (a.running) items.push({ icon: 'stop', label: T`ปิดแอป`, run: () => closeApp(a) });
    items.push('-');
    if (hasUpd(a)) items.push({ icon: 'download', label: T`อัปเดตเป็น v${latestVer(a)}`, run: () => runJob(a.key, 'update') });
    if (!isDev(a) && a.repo) items.push({ icon: 'wand', label: T`ซ่อม (ดาวน์โหลดใหม่ทับ)`, run: () => runJob(a.key, 'repair') });
    items.push({ icon: 'reveal', label: T`เปิดโฟลเดอร์โปรแกรม`, run: () => openWhat('folder', a.key) });
    items.push({ icon: 'folder', label: T`เปิดโฟลเดอร์ข้อมูล`, run: () => openWhat('data', a.key) });
    items.push({ icon: 'desktop', label: a.shortcut ? T`สร้าง shortcut บน Desktop ใหม่` : T`สร้าง shortcut บน Desktop`, run: () => fixOne(`shortcut:${a.key}`) });
    items.push({ icon: 'power', label: a.startupState && a.startupState.on ? T`เลิกเปิดพร้อม Windows` : T`เปิดพร้อม Windows`, run: () => setStartup(a.key, !(a.startupState && a.startupState.on)) });
  } else if (a.repo) items.push({ icon: 'download', label: T`ติดตั้ง ${a.name}`, run: () => runJob(a.key, 'install') });
  items.push('-');
  if (a.guide) items.push({ icon: 'book', label: T`คู่มือบนเว็บ`, run: () => openWhat('guide', a.key) });
  if (a.repo) items.push({ icon: 'github', label: T`หน้า GitHub`, run: () => openWhat('github', a.key) });
  if (a.repo) items.push({ icon: 'history', label: T`มีอะไรใหม่ / ประวัติเวอร์ชัน`, run: () => { S.histKey = a.key; showView('updates'); renderHistory(); setTimeout(() => $('hist').scrollIntoView({ behavior: 'smooth' }), 200); } });
  items.push({ icon: 'locate', label: T`เลือกตำแหน่งโปรแกรมเอง…`, run: () => pickExe(a) });
  if (installed(a) && !isDev(a)) { items.push('-'); items.push({ icon: 'uninstall', label: T`ถอนการติดตั้ง…`, danger: true, run: () => runJob(a.key, 'uninstall') }); }
  ctxMenu(x, y, items, a.name);
}

/* ------------------------------------------------------------------ actions */
async function launch(key, action) {
  const a = byKey(key); if (!a) return;
  if (!installed(a)) { if (a.repo) runJob(key, 'install'); return; }
  const r = await api.invoke('hub:launch', { key, args: (action && action.args) || [], pick: (action && action.pick) || '' });
  if (r.ok) { toast(r.focused ? T`สลับไปที่ ${a.name}` : T`กำลังเปิด ${a.name}…`); bump(key); }
  else if (r.reason !== 'cancel') toast(`${a.name}: ${why(r)}`, { kind: 'err' });
}
function bump(key) { try { const m = JSON.parse(recall('hub.last', '{}')); m[key] = new Date().toISOString(); remember('hub.last', JSON.stringify(m)); } catch { /* */ } }
const lastUsed = () => { try { return JSON.parse(recall('hub.last', '{}')); } catch { return {}; } };
async function closeApp(a) {
  if (!await confirmBox(T`ปิด ${a.name}?`, T`งานที่ยังไม่ได้บันทึกในแอปอาจหายได้`, T`ปิดแอป`, true)) return;
  const r = await api.invoke('hub:close_app', { key: a.key });
  toast(r.ok ? T`ปิด ${a.name} แล้ว` : T`ปิด ${a.name} ไม่สำเร็จ`, r.ok ? {} : { kind: 'err' });
  refreshState();
}
async function openWhat(what, key, extra = {}) {
  const r = await api.invoke('hub:open', { what, key, ...extra });
  if (!r.ok) toast(why(r), { kind: 'err' });
}
async function pickExe(a) {
  const r = await api.invoke('hub:pick_exe', { key: a.key });
  if (r.ok) { toast(T`ใช้ ${a.name} จากที่ที่เลือกแล้ว`); refreshState(); }
  else if (r.reason === 'wrongexe') toast(T`ต้องเลือกไฟล์ชื่อ ${r.want}`, { kind: 'err' });
}
async function setStartup(key, on) {
  const r = await api.invoke('hub:startup', { key, on });
  if (!r.ok) { toast(why(r), { kind: 'err' }); return; }
  const a = byKey(key);
  if (key === 'hub') S.hubStartup = r.state; else if (a) a.startupState = r.state;
  toast(on ? T`${key === 'hub' ? 'Prism Hub' : a.name} จะเปิดพร้อม Windows` : T`${key === 'hub' ? 'Prism Hub' : a.name} จะไม่เปิดพร้อม Windows แล้ว`);
  renderAll();
}
async function fixOne(id) {
  const [kind, key] = id.split(':');
  if (kind === 'repair') return runJob(key, 'repair');
  if (kind === 'hotkey') return showView('settings');
  if (kind === 'size') { const s = byKey('size'); if (s && installed(s)) launch('size'); else toast(T`ลองลบไฟล์ที่ไม่ใช้ หรือล้างแคชในหน้า “พื้นที่ดิสก์”`); return; }
  const r = await api.invoke('hub:fix', { id });
  toast(r.ok ? (r.opened ? T`เปิดหน้าดาวน์โหลดแล้ว` : T`แก้ไขแล้ว`) : why(r), r.ok ? {} : { kind: 'err' });
  refreshState();
  if (S.view === 'care') loadHealth();
}

// install / update / repair / uninstall — Rust does it; we ask first where needed and show progress
async function runJob(key, op, opts = {}) {
  const a = byKey(key); if (!a) return false;
  if (S.jobs[key]) return false;
  if (isDev(a) && op !== 'install') { toast(why({ reason: 'dev' }), { kind: 'err' }); return false; }
  let data = false;
  if (op === 'uninstall') {
    const ok = await htmlBox(`<h3>${T`ถอนการติดตั้ง ${esc(a.name)}?`}</h3><p>${a.install.kind === 'setup' ? T`ใช้ตัวถอนการติดตั้งของแอปเอง` : T`ย้ายโฟลเดอร์โปรแกรมไปที่ถังขยะ (กู้คืนได้)`}</p>
      <label class="check-line"><input type="checkbox" id="un-data"><span>${T`ลบการตั้งค่าและข้อมูลของแอปด้วย (ไปที่ถังขยะ)`}</span></label>
      <div class="modal-btns"><button class="pill-btn" data-x>${T`ยกเลิก`}</button><button class="pill-btn warn" data-ok>${T`ถอนการติดตั้ง`}</button></div>`,
    (m, close) => { m.querySelector('[data-x]').onclick = () => close(false); m.querySelector('[data-ok]').onclick = () => { data = m.querySelector('#un-data').checked; close(true); }; });
    if (!ok) return false;
  }
  let r = await api.invoke('hub:job', { key, op, close: !!opts.close, data });
  if (!r.ok && r.reason === 'running') {
    const verb0 = { update: T`อัปเดต`, repair: T`ซ่อม`, uninstall: T`ถอนการติดตั้ง` }[op] || op;
    const verb = lang === 'en' ? verb0.toLowerCase() : verb0;
    if (!opts.close && !await confirmBox(T`${a.name} เปิดอยู่`, T`ต้องปิดแอปก่อน${verb} — งานที่ยังไม่บันทึกในแอปอาจหาย`, T`ปิดแล้ว${verb}`)) return false;
    r = await api.invoke('hub:job', { key, op, close: true, data });
  }
  if (!r.ok) { toast(`${a.name}: ${why(r)}`, { kind: 'err' }); return false; }
  S.jobs[key] = { op, step: 'check', f: -1 };
  renderAll();
  return new Promise((res) => { (S.waiters[key] = S.waiters[key] || []).push(res); });
}
S.waiters = {};
function onJob(e) {
  const a = byKey(e.key);
  if (!e.done) { S.jobs[e.key] = { op: e.op, step: e.step, f: e.f }; renderApps(); if (S.sel === e.key) renderInsp(); renderUpdates(); return; }
  delete S.jobs[e.key];
  const nm = a ? a.name : e.key;
  if (e.ok) {
    const msg = { install: T`ติดตั้ง ${nm} v${e.version} แล้ว`, update: T`อัปเดต ${nm} เป็น v${e.version} แล้ว`, repair: T`ซ่อม ${nm} แล้ว (v${e.version})`, uninstall: T`ถอนการติดตั้ง ${nm} แล้ว` }[e.op];
    toast(msg, e.op === 'install' ? { label: T`เปิดเลย`, action: () => launch(e.key) } : {});
  } else if (e.reason !== 'cancel') toast(`${nm}: ${why(e)}`, { kind: 'err' });
  else toast(T`ยกเลิกแล้ว`);
  (S.waiters[e.key] || []).splice(0).forEach((f) => f(!!e.ok));
  loadState().then(() => { if (a && a.repo) api.invoke('hub:rel', { key: e.key }).then((r) => { S.rel[e.key] = r; renderAll(); }); });
}
async function updateAll() {
  const list = S.apps.filter((a) => hasUpd(a) && !S.jobs[a.key]);
  if (!list.length) { toast(T`ทุกแอปเป็นเวอร์ชันล่าสุดแล้ว`); return; }
  const open = list.filter((a) => a.running);
  if (open.length && !await confirmBox(T`ต้องปิดแอปที่เปิดอยู่`, T`${open.map((a) => a.name).join(', ')} เปิดอยู่ — จะปิดให้ระหว่างอัปเดต งานที่ยังไม่บันทึกอาจหาย`, T`ปิดแล้วอัปเดตทั้งหมด`)) return;
  let ok = 0;
  for (const a of list) { if (await runJob(a.key, 'update', { close: true })) ok++; } // one at a time: installers must not overlap
  toast(T`อัปเดตเสร็จ ${ok} จาก ${list.length} แอป`);
}

/* ------------------------------------------------------------------ inspector */
function openInsp(key) { S.sel = key; document.body.classList.add('has-insp'); renderInsp(); renderApps(); loadDisk([key]); }
function closeInsp() { S.sel = null; document.body.classList.remove('has-insp'); renderApps(); }
function renderInsp() {
  const a = byKey(S.sel); if (!a) { closeInsp(); return; }
  const r = relOf(a), d = S.disk[a.key], i = a.install, st = a.startupState || {};
  const used7 = usagePerApp(7)[a.key] || 0;
  const latest = r && r.ok && r.latest;
  const notes = latest ? notesFor(latest.body) : '';
  $('insp-body').innerHTML = `
    <div class="insp-hero"><div class="insp-tile">${tile(a.key, a.name)}</div><div><div class="insp-name">${esc(a.name)}</div><div class="insp-kind">${esc(desc(a))}</div></div></div>
    ${jobBar(a)}
    <div class="insp-actions">
      ${installed(a) ? `<button class="pill-btn primary" data-i="open">${icon('play')}<span>${a.running ? T`สลับไป` : T`เปิด`}</span></button>` : a.repo ? `<button class="pill-btn primary" data-i="install">${icon('download')}<span>${T`ติดตั้ง`}</span></button>` : ''}
      ${hasUpd(a) ? `<button class="pill-btn upd-btn" data-i="update">${icon('download')}<span>${T`อัปเดต v${esc(latestVer(a))}`}</span></button>` : ''}
      ${installed(a) ? `<button class="pill-btn" data-i="folder">${icon('reveal')}<span>${T`โฟลเดอร์`}</span></button>` : ''}
      ${a.guide ? `<button class="pill-btn" data-i="guide">${icon('book')}<span>${T`คู่มือ`}</span></button>` : ''}
      <button class="pill-btn" data-i="more">${icon('chev')}<span>${T`เพิ่มเติม`}</span></button>
    </div>
    <dl class="kv">
      <dt>${T`ในเครื่อง`}</dt><dd>${i ? `v${esc(i.version || '?')}` : T`ยังไม่ได้ติดตั้ง`}</dd>
      <dt>${T`ล่าสุดบน GitHub`}</dt><dd>${!a.repo ? T`ยังไม่ขึ้น GitHub` : latest ? `v${esc(latest.version)} · ${esc(fmtDate(latest.date))}` : r && !r.ok ? esc(why(r)) : '…'}</dd>
      ${i ? `<dt>${T`ชนิด`}</dt><dd>${esc(kindLabel(i.kind))}</dd>` : ''}
      ${i ? `<dt>${T`สถานะ`}</dt><dd>${a.running ? T`เปิดอยู่` : T`ปิดอยู่`}</dd>` : ''}
      ${i ? `<dt>${T`เปิดพร้อม Windows`}</dt><dd><label class="sw"><input type="checkbox" data-i="startup" ${st.on ? 'checked' : ''}><i></i></label></dd>` : ''}
      ${d && d.installed ? `<dt>${T`พื้นที่`}</dt><dd>${fmtBytes(d.total)}${d.models ? T` (โมเดล ${fmtBytes(d.models)})` : ''}</dd>` : ''}
      ${used7 ? `<dt>${T`ใช้ 7 วันล่าสุด`}</dt><dd>${fmtMin(used7)}</dd>` : ''}
    </dl>
    ${i ? `<div class="insp-path" title="${esc(T`ไฟล์ที่ Hub เปิด`)}">${esc(i.exe)}</div>` : ''}
    ${(a.others || []).length ? `<div class="insp-sub">${T`พบที่อื่นอีก ${a.others.length} ที่`}</div>${a.others.map((o) => `<div class="insp-path other">${esc(kindShort(o.kind))} · v${esc(o.version)}<br>${esc(o.exe)}</div>`).join('')}` : ''}
    ${a.shortcut === null && i ? `<div class="note warn">${icon('warn')}<span>${T`ยังไม่มี shortcut บน Desktop`}</span><button class="mini-btn" data-i="shortcut">${T`สร้าง`}</button></div>` : ''}
    ${notes ? `<div class="insp-sub">${T`มีอะไรใหม่ใน v${esc(latest.version)}`}</div><div class="notes md">${renderMd(notes)}</div>` : ''}`;
  hydrateIcons($('insp-body'));
  $('insp-body').querySelectorAll('[data-i]').forEach((b) => {
    const act = b.dataset.i;
    if (act === 'startup') { b.onchange = () => setStartup(a.key, b.checked); return; }
    b.onclick = (e) => {
      if (act === 'open') launch(a.key);
      else if (act === 'install' || act === 'update') runJob(a.key, act);
      else if (act === 'folder') openWhat('folder', a.key);
      else if (act === 'guide') openWhat('guide', a.key);
      else if (act === 'shortcut') fixOne(`shortcut:${a.key}`);
      else if (act === 'more') { const r2 = b.getBoundingClientRect(); appMenu(a, r2.left, r2.bottom + 6); e.stopPropagation(); }
    };
  });
  const cb = $('insp-body').querySelector('[data-act=cancel]'); if (cb) cb.onclick = () => api.invoke('hub:cancel', { key: a.key });
}

/* ------------------------------------------------------------------ updates view */
function renderUpdHead() {
  const ups = S.apps.filter(hasUpd).length;
  const withRepo = S.apps.filter((a) => a.repo).length;
  const stale = S.apps.some((a) => S.rel[a.key] && S.rel[a.key].stale);
  $('upd-sub').textContent = S.checking ? T`กำลังถาม GitHub…` : S.checkedAt ? `${ups ? T`มีอัปเดต ${ups} แอป` : T`ทุกแอปเป็นเวอร์ชันล่าสุด`} · ${T`ตรวจเมื่อ ${ago(S.checkedAt)}`}${stale ? T` · ออฟไลน์ — แสดงข้อมูลที่จำไว้` : ''} · ${T`${withRepo} แอปอยู่บน GitHub`}` : T`ถามเวอร์ชันล่าสุดจาก GitHub`;
  $('btn-update-all').disabled = !ups;
  $('btn-update-all').querySelector('span:last-child').textContent = ups ? T`อัปเดตทั้งหมด (${ups})` : T`อัปเดตทั้งหมด`;
  $('btn-check').disabled = S.checking;
  $('btn-check').classList.toggle('spin', S.checking);
  const b = $('dock-upd'); b.textContent = ups || ''; b.classList.toggle('on', !!ups);
}
function renderUpdates() {
  renderUpdHead();
  const rows = [...S.apps].sort((a, b) => (hasUpd(b) - hasUpd(a)) || (!!b.repo - !!a.repo) || (installed(b) - installed(a)));
  $('upd-list').innerHTML = rows.map((a) => {
    const r = relOf(a), j = S.jobs[a.key];
    const latest = r && r.ok && r.latest;
    let state, btn = '';
    if (!a.repo) state = `<span class="muted">${T`ยังไม่ขึ้น GitHub — อัปเดตจาก Hub ไม่ได้`}</span>`;
    else if (!r) state = `<span class="muted">…</span>`;
    else if (!r.ok) state = `<span class="bad">${esc(why(r))}</span>`;
    else if (!installed(a)) { state = `<span class="muted">${T`ยังไม่ได้ติดตั้ง · ล่าสุด v${esc(latest.version)}`}</span>`; btn = `<button class="pill-btn small" data-u="install">${icon('download')}<span>${T`ติดตั้ง`}</span></button>`; }
    else if (isDev(a)) state = `<span class="muted">${T`v${esc(a.install.version)} (build เอง) · บน GitHub v${esc(latest.version)}`}</span>`;
    else if (hasUpd(a)) { state = `<span class="upd-ver">v${esc(a.install.version)} → <b>v${esc(latest.version)}</b></span><span class="muted"> · ${esc(fmtDate(latest.date))}</span>`; btn = `<button class="pill-btn small primary" data-u="update">${icon('download')}<span>${T`อัปเดต`}</span></button>`; }
    else state = `<span class="good">${icon('check')}${T`ล่าสุดแล้ว (v${esc(a.install.version)})`}</span>`;
    const notesBtn = latest ? `<button class="icon-btn" data-u="notes" title="${esc(T`มีอะไรใหม่`)}">${icon(S.notesOpen[a.key] ? 'up' : 'chev')}</button>` : '';
    const open = S.notesOpen[a.key] && latest;
    return `<div class="row upd-row${hasUpd(a) ? ' hot' : ''}" data-key="${esc(a.key)}"><div class="row-tile">${tile(a.key, a.name)}</div><div class="name"><b>${esc(a.name)}</b><div class="sub">${state}${r && r.stale ? `<span class="muted"> · ${T`ข้อมูลที่จำไว้`}</span>` : ''}</div></div>${j ? `<div class="upd-job">${jobBar(a)}</div>` : `<div class="acts on">${btn}${notesBtn}</div>`}</div>${open ? `<div class="notes md upd-notes">${renderMd(notesFor(latest.body))}</div>` : ''}`;
  }).join('');
  $('upd-list').querySelectorAll('.upd-row').forEach((row) => {
    const k = row.dataset.key;
    row.querySelectorAll('[data-u]').forEach((b) => { b.onclick = () => { const u = b.dataset.u; if (u === 'notes') { S.notesOpen[k] = !S.notesOpen[k]; renderUpdates(); } else runJob(k, u); }; });
    const cb = row.querySelector('[data-act=cancel]'); if (cb) cb.onclick = () => api.invoke('hub:cancel', { key: k });
  });
  renderHistory();
}
function renderHistory() {
  const list = S.apps.filter((a) => a.repo);
  if (!list.find((a) => a.key === S.histKey)) S.histKey = list[0] ? list[0].key : '';
  $('hist-apps').innerHTML = list.map((a) => `<button class="chip${a.key === S.histKey ? ' on' : ''}" data-k="${esc(a.key)}"><span class="chip-tile">${tile(a.key, a.name)}</span><span>${esc(a.name)}</span></button>`).join('');
  $('hist-apps').querySelectorAll('.chip').forEach((c) => { c.onclick = () => { S.histKey = c.dataset.k; remember('hub.hist', S.histKey); renderHistory(); }; });
  const a = byKey(S.histKey), r = a && relOf(a);
  if (!a) { $('hist').innerHTML = `<p class="muted">${T`ยังไม่มีแอปที่อยู่บน GitHub`}</p>`; return; }
  if (!r || !r.ok) { $('hist').innerHTML = `<p class="muted">${r ? esc(why(r)) : '…'}</p>`; return; }
  const cur = a.install ? a.install.version : '';
  $('hist').innerHTML = (r.releases || []).map((x, i) => `
    <div class="hist-item glass${x.version === cur ? ' current' : ''}" style="--i:${i}">
      <div class="hist-head"><b>v${esc(x.version)}</b>${x.version === cur ? `<span class="badge ok">${T`ในเครื่องคุณ`}</span>` : ''}${i === 0 ? `<span class="badge cool">${T`ล่าสุด`}</span>` : ''}${x.pre ? `<span class="badge hot">${T`ทดสอบ`}</span>` : ''}
        <span class="muted">${esc(fmtDate(x.date))}</span><span class="ac-fill"></span>
        <span class="muted small">${T`ดาวน์โหลด ${(x.assets || []).reduce((s, y) => s + (y.downloads || 0), 0)} ครั้ง`}</span>
        <button class="icon-btn" data-tag="${esc(x.tag)}" title="${esc(T`เปิดบน GitHub`)}">${icon('github')}</button></div>
      <div class="notes md">${renderMd(notesFor(x.body)) || `<p class="muted">${T`ไม่มีบันทึก`}</p>`}</div>
    </div>`).join('') || `<p class="muted">${T`ยังไม่มีเวอร์ชันที่ปล่อย`}</p>`;
  $('hist').querySelectorAll('[data-tag]').forEach((b) => { b.onclick = () => openWhat('release', a.key, { tag: b.dataset.tag }); });
}

/* ------------------------------------------------------------------ disk view */
let diskBusy = false;
async function loadDisk(keys) {
  const list = keys || S.apps.filter(installed).map((a) => a.key);
  if (!keys) { if (diskBusy) return; diskBusy = true; }
  await Promise.all(list.map(async (k) => { S.disk[k] = await api.invoke('hub:disk', { key: k }); if (S.view === 'disk') renderDisk(); }));
  if (!keys) diskBusy = false;
  if (S.view === 'disk') renderDisk();
  if (S.sel && list.includes(S.sel)) renderInsp();
}
function renderDisk() {
  const list = S.apps.filter(installed).map((a) => ({ a, d: S.disk[a.key] })).filter((x) => x.d && x.d.installed);
  // Player + Studio share one program folder: count each folder once
  const seen = new Set();
  const sum = (f) => list.reduce((s, x) => { if (f !== 'data' && f !== 'cache') { const id = f + '|' + (x.d.programDir || x.a.key).toLowerCase(); if (seen.has(id)) return f === 'total' ? s + x.d.data : s; seen.add(id); } return s + (x.d[f] || 0); }, 0);
  const total = sum('total'), models = sum('models'), cache = sum('cache');
  const drive = list.find((x) => x.d.driveTotal);
  const free = drive ? drive.d.driveFree : 0, dtot = drive ? drive.d.driveTotal : 0;
  $('disk-cards').innerHTML = [
    [T`Prism ใช้ทั้งหมด`, fmtBytes(total), T`${list.length} แอป`],
    [T`โมเดล AI`, fmtBytes(models), T`ไฟล์ใหญ่ที่สุดของแอปที่ใช้ AI`],
    [T`แคชที่ล้างได้`, fmtBytes(cache), T`แอปสร้างใหม่ได้เอง`],
    [T`ไดรฟ์ว่าง`, dtot ? fmtBytes(free) : '—', dtot ? T`จาก ${fmtBytes(dtot)}` : ''],
  ].map(([h, v, s], i) => `<div class="card glass appear" style="--i:${i}"><h3>${esc(h)}</h3><div class="stat-big">${esc(v)}</div><div class="stat-sub">${esc(s)}</div></div>`).join('');
  $('disk-legend').innerHTML = `<span><i class="sw-prog"></i>${T`ตัวโปรแกรม`}</span><span><i class="sw-model"></i>${T`โมเดล AI`}</span><span><i class="sw-data"></i>${T`ข้อมูล / การตั้งค่า`}</span><span><i class="sw-cache"></i>${T`แคช (ล้างได้)`}</span>`;
  const max = Math.max(1, ...list.map((x) => x.d.total));
  const rows = [...list].sort((x, y) => y.d.total - x.d.total);
  $('disk-list').innerHTML = rows.length ? rows.map(({ a, d }) => {
    const prog = Math.max(0, d.program - d.models), data = Math.max(0, d.data - d.cache);
    const w = (b) => (b / max * 100).toFixed(2) + '%';
    return `<div class="row disk-row" data-key="${esc(a.key)}"><div class="row-tile">${tile(a.key, a.name)}</div>
      <div class="name"><b>${esc(a.name)}</b><div class="stack"><i class="sw-prog" style="width:${w(prog)}"></i><i class="sw-model" style="width:${w(d.models)}"></i><i class="sw-data" style="width:${w(data)}"></i><i class="sw-cache" style="width:${w(d.cache)}"></i></div>
      <div class="sub">${T`โปรแกรม ${fmtBytes(prog)}`}${d.models ? T` · โมเดล ${fmtBytes(d.models)}` : ''} · ${T`ข้อมูล ${fmtBytes(data)}`}${d.cache ? T` · แคช ${fmtBytes(d.cache)}` : ''}${isDev(a) ? T` · นับเฉพาะโฟลเดอร์ที่โปรแกรมทำงาน` : ''}</div></div>
      <div class="val">${fmtBytes(d.total)}</div>
      <div class="acts on">${d.cache > 1e6 ? `<button class="pill-btn small" data-d="cache">${icon('trash')}<span>${T`ล้างแคช`}</span></button>` : ''}<button class="icon-btn" data-d="folder" title="${esc(T`เปิดโฟลเดอร์โปรแกรม`)}">${icon('reveal')}</button><button class="icon-btn" data-d="data" title="${esc(T`เปิดโฟลเดอร์ข้อมูล`)}">${icon('folder')}</button></div></div>`;
  }).join('') : `<div class="empty"><div class="big-ico">${icon('drive')}</div><b>${diskBusy ? T`กำลังวัดขนาด…` : T`ยังไม่มีแอปที่ติดตั้ง`}</b></div>`;
  $('disk-list').querySelectorAll('.disk-row').forEach((row) => {
    const a = byKey(row.dataset.key);
    row.querySelectorAll('[data-d]').forEach((b) => { b.onclick = async () => {
      const d = b.dataset.d;
      if (d !== 'cache') return openWhat(d, a.key);
      if (a.running) { toast(T`ปิด ${a.name} ก่อนล้างแคช`, { kind: 'err' }); return; }
      const r = await api.invoke('hub:clear_cache', { key: a.key });
      toast(r.ok ? T`ย้ายแคช ${fmtBytes(r.bytes)} ของ ${a.name} ไปถังขยะแล้ว` : why(r), r.ok ? {} : { kind: 'err' });
      loadDisk([a.key]);
    }; });
  });
}

/* ------------------------------------------------------------------ stats view */
const dayKey = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
function usagePerApp(days) {
  const out = {};
  if (!S.usage) return out;
  const now = new Date();
  for (let i = 0; i < days; i++) {
    const d = new Date(now); d.setDate(now.getDate() - i);
    const e = S.usage.data.days[dayKey(d)] || {};
    for (const [k, v] of Object.entries(e)) out[k] = (out[k] || 0) + (v.a || 0);
  }
  return out;
}
const dayTotal = (key) => { const e = (S.usage && S.usage.data.days[key]) || {}; return Object.values(e).reduce((s, v) => s + (v.a || 0), 0); };
async function loadUsage() { S.usage = await api.invoke('hub:usage'); if (S.view === 'stats') renderStats(); renderApps(); }
function renderStats() {
  if (!S.usage) { loadUsage(); return; }
  const N = S.statRange;
  document.querySelectorAll('#stat-range .tab').forEach((t) => t.classList.toggle('active', +t.dataset.r === N));
  const per = usagePerApp(N);
  const launches = {};
  const now = new Date();
  for (let i = 0; i < N; i++) { const d = new Date(now); d.setDate(now.getDate() - i); for (const [k, v] of Object.entries(S.usage.data.days[dayKey(d)] || {})) launches[k] = (launches[k] || 0) + (v.n || 0); }
  const total = Object.values(per).reduce((s, v) => s + v, 0);
  const top = Object.entries(per).filter(([, v]) => v >= 60).sort((a, b) => b[1] - a[1])[0];
  let streak = 0; for (let i = 0; i < 400; i++) { const d = new Date(now); d.setDate(now.getDate() - i); if (dayTotal(dayKey(d)) >= 60) streak++; else if (i > 0) break; }
  const topApp = top && byKey(top[0]);
  $('stat-cards').innerHTML = [
    [T`วันนี้`, fmtMin(dayTotal(S.usage.today)), T`เวลาที่ใช้แอป Prism`],
    [T`${N} วันล่าสุด`, fmtMin(total), T`เฉลี่ยวันละ ${fmtMin(total / N)}`],
    [T`ใช้มากที่สุด`, topApp ? topApp.name.replace('Prism ', '') : '—', topApp ? fmtMin(top[1]) : T`ยังไม่มีข้อมูล`],
    [T`ใช้ต่อเนื่อง`, T`${streak} วัน`, T`วันที่ใช้อย่างน้อย 1 นาทีติดกัน`],
  ].map(([h, v, s], i) => `<div class="card glass appear" style="--i:${i}"><h3>${esc(h)}</h3><div class="stat-big">${esc(v)}</div><div class="stat-sub">${esc(s)}</div></div>`).join('');
  // heatmap: 53 weeks × 7 days, like GitHub
  const end = new Date(now); const start = new Date(now); start.setDate(now.getDate() - 7 * 52 - now.getDay());
  const cells = []; let maxD = 0, sumY = 0, activeDays = 0;
  for (let d = new Date(start); d <= end; d.setDate(d.getDate() + 1)) { const k = dayKey(d); const t = dayTotal(k); maxD = Math.max(maxD, t); sumY += t; if (t >= 60) activeDays++; cells.push([k, t, d.getDay()]); }
  const lvl = (t) => (t < 60 ? 0 : t < maxD * 0.25 ? 1 : t < maxD * 0.5 ? 2 : t < maxD * 0.75 ? 3 : 4);
  $('heat').innerHTML = cells.map(([k, t, dow], i) => `<i class="l${lvl(t)}" style="${i === 0 ? `grid-row-start:${dow + 1}` : ''}" title="${esc(fmtDate(k))} · ${esc(fmtMin(t))}"></i>`).join('');
  $('heat-sum').textContent = T`ปีนี้ใช้ ${activeDays} วัน · รวม ${fmtMin(sumY)}`;
  $('heat-legend').innerHTML = `<span>${T`น้อย`}</span>${[0, 1, 2, 3, 4].map((l) => `<i class="l${l}"></i>`).join('')}<span>${T`มาก`}</span>`;
  // per app
  const rows = S.apps.filter((a) => per[a.key] || launches[a.key]).sort((a, b) => (per[b.key] || 0) - (per[a.key] || 0));
  const mx = Math.max(1, ...rows.map((a) => per[a.key] || 0));
  $('stat-apps').innerHTML = rows.length ? rows.map((a) => `<div class="row"><div class="bar" style="width:${((per[a.key] || 0) / mx * 100).toFixed(1)}%;--c:${brandColor(a.key)[2]}"></div><div class="row-tile">${tile(a.key, a.name)}</div><div class="name"><b>${esc(a.name)}</b><div class="sub">${T`เปิด ${launches[a.key] || 0} ครั้ง`}</div></div><div class="val">${esc(fmtMin(per[a.key] || 0))}</div></div>`).join('')
    : `<div class="empty small"><div class="big-ico">${icon('chart')}</div><b>${T`ยังไม่มีข้อมูลในช่วงนี้`}</b><span class="muted">${T`Prism Hub นับเวลาตอนที่มันเปิดอยู่ (หรืออยู่ที่ถาด) — เปิด Hub พร้อม Windows เพื่อให้นับครบ`}</span></div>`;
  // weekday pattern
  const wd = [0, 0, 0, 0, 0, 0, 0], wc = [0, 0, 0, 0, 0, 0, 0];
  for (let i = 0; i < N; i++) { const d = new Date(now); d.setDate(now.getDate() - i); wd[d.getDay()] += dayTotal(dayKey(d)); wc[d.getDay()]++; }
  const avg = wd.map((s, i) => s / Math.max(1, wc[i]));
  const mw = Math.max(1, ...avg);
  const names = lang === 'en' ? ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'] : ['อา', 'จ', 'อ', 'พ', 'พฤ', 'ศ', 'ส'];
  $('stat-week').innerHTML = [1, 2, 3, 4, 5, 6, 0].map((i) => `<div class="wk"><i style="height:${Math.max(3, avg[i] / mw * 100).toFixed(1)}%" title="${esc(fmtMin(avg[i]))}"></i><span>${names[i]}</span></div>`).join('');
  const best = avg.indexOf(Math.max(...avg));
  $('stat-note').textContent = total ? T`ใช้มากที่สุดวัน${names[best]} (เฉลี่ย ${fmtMin(avg[best])})` : '';
}

/* ------------------------------------------------------------------ care view */
async function loadHealth() {
  $('health').innerHTML = `<div class="row"><div class="name">${T`กำลังตรวจ…`}</div><div class="progress indet" style="width:160px"><i></i></div></div>`;
  S.health = await api.invoke('hub:health');
  renderCare();
}
function renderCare() {
  const h = S.health;
  const badge = $('dock-care');
  if (h) {
    badge.textContent = h.bad || ''; badge.classList.toggle('on', !!h.bad);
    $('health-sum').textContent = h.bad ? T`ต้องแก้ ${h.bad} · ควรดู ${h.warn}` : h.warn ? T`ควรดู ${h.warn} เรื่อง` : T`ทุกอย่างพร้อม`;
    const order = { bad: 0, warn: 1, ok: 2 };
    const items = [...h.items].sort((a, b) => order[a.level] - order[b.level]);
    $('health').innerHTML = items.map((x, i) => {
      const a = x.app && byKey(x.app);
      return `<div class="row hl-${x.level}" data-i="${i}"><span class="hl-dot">${icon(x.level === 'ok' ? 'check' : 'warn')}</span>${a ? `<div class="row-tile sm">${tile(a.key, a.name)}</div>` : ''}<div class="name">${esc(lang === 'en' ? x.en : x.th)}</div>${x.fix ? `<div class="acts on"><button class="pill-btn small" data-fix="${esc(x.fix)}">${icon('wand')}<span>${esc(fixLabel(x.fix))}</span></button></div>` : ''}</div>`;
    }).join('');
    $('health').querySelectorAll('[data-fix]').forEach((b) => { b.onclick = () => fixOne(b.dataset.fix); });
    $('btn-fixall').disabled = !items.some((x) => x.fix && x.level !== 'ok' && /^(shortcut|startup):/.test(x.fix));
  }
  // startup
  const rows = S.apps.filter(installed);
  const hs = S.hubStartup || {};
  $('startup').innerHTML = `<div class="row"><div class="row-tile sm">${tile('hub', 'Prism Hub')}</div><div class="name"><b>Prism Hub</b><div class="sub">${T`อยู่ที่ถาด แจ้งเตือนอัปเดต และนับสถิติ`}</div></div><label class="sw"><input type="checkbox" data-st="hub" ${hs.on ? 'checked' : ''}><i></i></label></div>` +
    rows.map((a) => { const st = a.startupState || {}; return `<div class="row"><div class="row-tile sm">${tile(a.key, a.name)}</div><div class="name"><b>${esc(a.name)}</b><div class="sub">${st.on && st.targetOk === false ? `<span class="bad">${T`ชี้ไปที่ไฟล์ที่ไม่มีแล้ว`}</span>` : st.disabledInTaskManager ? T`ถูกปิดไว้ใน Task Manager` : a.startup ? T`เปิดแบบเบื้องหลัง (${esc(a.startup.args)})` : T`เปิดหน้าต่างปกติ`}</div></div><label class="sw"><input type="checkbox" data-st="${esc(a.key)}" ${st.on ? 'checked' : ''}><i></i></label></div>`; }).join('');
  $('startup').querySelectorAll('[data-st]').forEach((c) => { c.onchange = () => setStartup(c.dataset.st, c.checked); });
  // backup app list
  const keep = new Set(JSON.parse(recall('hub.bkSel', 'null') || 'null') || [...rows.map((a) => a.key), 'hub']);
  $('bk-apps').innerHTML = [...rows, { key: 'hub', name: 'Prism Hub' }].map((a) => `<label class="bk-app"><input type="checkbox" value="${esc(a.key)}" ${keep.has(a.key) ? 'checked' : ''}><span class="chip-tile">${tile(a.key, a.name)}</span><span>${esc(a.name.replace('Prism ', ''))}</span></label>`).join('');
  $('bk-apps').querySelectorAll('input').forEach((c) => { c.onchange = () => remember('hub.bkSel', JSON.stringify([...$('bk-apps').querySelectorAll('input:checked')].map((x) => x.value))); });
}
const fixLabel = (id) => ({ webview2: T`ดาวน์โหลด`, shortcut: T`สร้าง shortcut`, startup: T`แก้`, repair: T`ซ่อม`, size: T`หาที่ว่าง`, hotkey: T`เปลี่ยนปุ่ม` }[id.split(':')[0]] || T`แก้`).replace(/^./, (c) => c.toUpperCase());
async function fixAll() {
  const ids = (S.health ? S.health.items : []).filter((x) => x.fix && x.level !== 'ok' && /^(shortcut|startup):/.test(x.fix)).map((x) => x.fix);
  for (const id of ids) await api.invoke('hub:fix', { id });
  toast(T`แก้ไขแล้ว ${ids.length} รายการ`);
  await loadState(); loadHealth();
}
async function doBackup() {
  const keys = [...$('bk-apps').querySelectorAll('input:checked')].map((x) => x.value);
  if (!keys.length) { toast(T`เลือกอย่างน้อย 1 แอป`, { kind: 'err' }); return; }
  $('bk-out').innerHTML = `<div class="progress indet"><i></i></div>`;
  const r = await api.invoke('hub:backup', { keys });
  if (!r.ok) { $('bk-out').innerHTML = r.reason === 'cancel' ? '' : `<span class="bad">${esc(why(r))}</span>`; return; }
  const n = Object.keys(r.manifest.apps || {}).length;
  $('bk-out').innerHTML = `<span class="good">${icon('check')}${T`สำรอง ${n} แอปแล้ว (${fmtBytes(r.size)})`}</span><div class="insp-path">${esc(r.path)}</div>`;
  toast(T`สำรองการตั้งค่าแล้ว`);
}
async function doRestore(path) {
  const info = await api.invoke('hub:backup_open', { path: path || '' });
  if (!info.ok) { if (info.reason !== 'cancel') toast(why(info), { kind: 'err' }); return; }
  const m = info.manifest, keys = Object.keys(m.apps || {});
  const pick = await htmlBox(`<h3>${T`กู้คืนการตั้งค่า`}</h3><p>${T`ไฟล์สำรองเมื่อ ${esc(m.made)} — เลือกแอปที่จะกู้คืน การตั้งค่าตอนนี้จะถูกสำรองไว้ก่อนอัตโนมัติ`}</p>
    <div class="bk-apps">${keys.map((k) => { const x = m.apps[k]; return `<label class="bk-app"><input type="checkbox" value="${esc(k)}" checked><span class="chip-tile">${tile(k, x.name)}</span><span>${esc(x.name)} <small class="muted">v${esc(x.version || '?')} · ${fmtBytes(x.bytes)}</small></span></label>`; }).join('')}</div>
    <div class="modal-btns"><button class="pill-btn" data-x>${T`ยกเลิก`}</button><button class="pill-btn primary" data-ok>${T`กู้คืน`}</button></div>`,
  (mm, close) => { mm.querySelector('[data-x]').onclick = () => close(null); mm.querySelector('[data-ok]').onclick = () => close([...mm.querySelectorAll('input:checked')].map((c) => c.value)); });
  if (!pick || !pick.length) return;
  let r = await api.invoke('hub:restore', { path: info.path, keys: pick });
  if (!r.ok && r.reason === 'running') {
    const names = r.apps.map((k) => byKey(k).name).join(', ');
    if (!await confirmBox(T`ต้องปิดแอปก่อน`, T`${names} เปิดอยู่ — ปิดแล้วกู้คืน?`, T`ปิดแล้วกู้คืน`)) return;
    for (const k of r.apps) await api.invoke('hub:close_app', { key: k });
    r = await api.invoke('hub:restore', { path: info.path, keys: pick });
  }
  if (!r.ok) { toast(why(r), { kind: 'err' }); return; }
  toast(T`กู้คืนแล้ว ${r.restored.length} แอป — เปิดแอปใหม่เพื่อใช้การตั้งค่า`);
  if (r.restored.includes('hub')) { S.settings = await api.invoke('hub:settings'); renderSettings(); }
}

/* ------------------------------------------------------------------ settings view */
const HOTKEYS = ['ctrl+alt+p', 'ctrl+alt+space', 'ctrl+alt+h', 'alt+shift+p', 'ctrl+shift+space', ''];
const hkLabel = (s) => (s ? s.split('+').map((k) => k.length === 1 ? k.toUpperCase() : k[0].toUpperCase() + k.slice(1)).join('+') : T`ไม่ใช้ปุ่มลัด`);
function renderSettings() {
  const s = S.settings;
  const sw = (k, title, sub) => `<div class="row set-row"><div class="name"><b>${title}</b><div class="sub">${sub}</div></div><label class="sw"><input type="checkbox" data-s="${k}" ${s[k] ? 'checked' : ''}><i></i></label></div>`;
  $('settings').innerHTML = `
    <div class="card glass"><h3><span data-icon="apps"></span>${T`การทำงาน`}</h3><div class="rows">
      ${sw('closeToTray', T`ปุ่ม ✕ ซ่อนไว้ที่ถาด`, T`Hub ยังทำงานต่อข้างนาฬิกา (แจ้งเตือน + ค้นหาด่วน) — คลิกขวาที่ไอคอนเพื่อออก`)}
      <div class="row set-row"><div class="name"><b>${T`ปุ่มลัดค้นหาด่วน`}</b><div class="sub">${S.hotkeyOk === false && s.hotkey ? `<span class="bad">${T`ปุ่มนี้ถูกโปรแกรมอื่นใช้อยู่ — เลือกปุ่มอื่น`}</span>` : T`กดได้จากทุกโปรแกรม เพื่อเปิดแอปหรือสั่งงาน`}</div></div><label class="field sel"><select data-s="hotkey">${HOTKEYS.map((h) => `<option value="${h}" ${s.hotkey === h ? 'selected' : ''}>${esc(hkLabel(h))}</option>`).join('')}</select></label></div>
      <div class="row set-row"><div class="name"><b>Prism Hub ${T`เปิดพร้อม Windows`}</b><div class="sub">${T`เริ่มแบบเงียบที่ถาด เพื่อแจ้งเตือนและนับสถิติ`}</div></div><label class="sw"><input type="checkbox" data-st="hub" ${S.hubStartup && S.hubStartup.on ? 'checked' : ''}><i></i></label></div>
    </div></div>
    <div class="card glass"><h3><span data-icon="download"></span>${T`อัปเดต`}</h3><div class="rows">
      ${sw('notify', T`แจ้งเตือนเมื่อมีเวอร์ชันใหม่`, T`แจ้งครั้งเดียวต่อเวอร์ชัน ผ่านการแจ้งเตือนของ Windows`)}
      <div class="row set-row"><div class="name"><b>${T`ตรวจหาอัปเดตทุก`}</b><div class="sub">${T`ถามเงียบๆ เบื้องหลัง`}</div></div><label class="field sel"><select data-s="checkHours">${[1, 3, 6, 12, 24].map((h) => `<option value="${h}" ${+s.checkHours === h ? 'selected' : ''}>${T`${h} ชั่วโมง`}</option>`).join('')}</select></label></div>
    </div></div>
    <div class="card glass"><h3><span data-icon="chart"></span>${T`ข้อมูล`}</h3><div class="rows">
      ${sw('trackUsage', T`นับสถิติการใช้แอป`, T`เก็บไว้ในเครื่องนี้เท่านั้น ไม่ส่งไปไหน`)}
      ${sw('showDev', T`แสดงสำเนาที่ build เองจากโค้ด`, T`แอปในโฟลเดอร์ Prism ที่คอมไพล์เองในเครื่องนี้`)}
      <div class="row set-row"><div class="name"><b>${T`ล้างสถิติทั้งหมด`}</b><div class="sub">${T`เริ่มนับใหม่ตั้งแต่ตอนนี้`}</div></div><button class="pill-btn small warn" id="usage-clear">${icon('trash')}<span>${T`ล้าง`}</span></button></div>
    </div></div>
    <div class="card glass"><h3><span data-icon="info"></span>${T`อื่นๆ`}</h3><div class="rows">
      <div class="row set-row clickable" id="open-site"><div class="name"><b>${T`เว็บไซต์ Prism`}</b><div class="sub">${T`คู่มือแบบชี้แล้วเรียนรู้ของทุกแอป`}</div></div>${icon('globe')}</div>
      <div class="row set-row clickable" id="open-log"><div class="name"><b>${T`ไฟล์บันทึกการทำงาน`}</b><div class="sub">${T`ส่งให้คนช่วยดูเวลามีปัญหา`}</div></div>${icon('doc')}</div>
      <div class="row set-row clickable" id="open-bk"><div class="name"><b>${T`ไฟล์สำรองอัตโนมัติ`}</b><div class="sub">${T`ที่ Hub เก็บไว้ก่อนกู้คืนทุกครั้ง`}</div></div>${icon('folder')}</div>
    </div></div>`;
  hydrateIcons($('settings'));
  $('settings').querySelectorAll('[data-s]').forEach((el) => {
    el.onchange = async () => {
      const k = el.dataset.s;
      const v = el.type === 'checkbox' ? el.checked : (k === 'checkHours' ? +el.value : el.value);
      const r = await api.invoke('hub:settings_set', { [k]: v });
      S.settings = r.settings; S.hotkeyOk = r.hotkeyOk;
      if (k === 'hotkey') { syncHotkeyLabel(); toast(r.hotkeyOk || !v ? T`ใช้ปุ่มลัด ${hkLabel(v)} แล้ว` : T`ปุ่ม ${hkLabel(v)} ถูกโปรแกรมอื่นใช้อยู่`, r.hotkeyOk || !v ? {} : { kind: 'err' }); renderSettings(); renderKeys(); }
      if (k === 'showDev') loadState();
    };
  });
  $('settings').querySelectorAll('[data-st]').forEach((c) => { c.onchange = () => setStartup('hub', c.checked); });
  $('usage-clear').onclick = async () => { if (await confirmBox(T`ล้างสถิติทั้งหมด?`, T`ลบประวัติการใช้แอปที่เก็บไว้ในเครื่องนี้ ย้อนกลับไม่ได้`, T`ล้าง`, true)) { await api.invoke('hub:usage_clear'); await loadUsage(); toast(T`ล้างสถิติแล้ว`); } };
  $('open-site').onclick = () => openWhat('site');
  $('open-log').onclick = () => openWhat('log');
  $('open-bk').onclick = () => openWhat('backups');
}
function syncHotkeyLabel() { const h = S.settings.hotkey; $('quick-kbd').textContent = h ? hkLabel(h) : ''; $('quick-kbd').classList.toggle('hidden', !h); }

/* ------------------------------------------------------------------ shortcuts */
function keyList() {
  return [
    [T`ทั่วไป`, [[hkLabel(S.settings.hotkey || ''), T`ค้นหาด่วน (จากทุกโปรแกรม)`], ['Ctrl+K', T`ค้นหาด่วน`], ['1 – 6', T`สลับหน้า`], ['F1', T`คีย์ลัด`], ['Ctrl+R', T`ค้นหาแอปในเครื่องใหม่`], ['Esc', T`ปิดรายละเอียด / ล้างคำค้น`]]],
    [T`แอป`, [['Ctrl+F', T`ค้นหาแอป`], ['← → ↑ ↓', T`เลือกการ์ด`], ['Enter', T`เปิดแอป`], ['Space', T`รายละเอียด`], ['U', T`อัปเดตแอปที่เลือก`], [T`คลิกขวา`, T`เมนูของแอป`]]],
    [T`อัปเดต`, [['F5', T`ตรวจหาอัปเดตตอนนี้`], ['Ctrl+Shift+U', T`อัปเดตทั้งหมด`]]],
    [T`ถาด`, [[T`คลิก`, T`เปิด Prism Hub`], [T`คลิกขวา`, T`เปิดแอป / ตรวจอัปเดต / ออก`]]],
  ];
}
function renderKeys() {
  $('keys').innerHTML = keyList().map(([h, rows]) => `<div class="card glass"><h3>${esc(h)}</h3><div class="rows">${rows.map(([k, d]) => `<div class="row key-row"><div class="name">${esc(d)}</div><div class="val">${k.split(' / ').map((g) => g.split('+').map((x) => `<kbd>${esc(x)}</kbd>`).join('')).join(' ')}</div></div>`).join('')}</div></div>`).join('');
}

/* ------------------------------------------------------------------ views */
const VIEWS = ['apps', 'updates', 'disk', 'stats', 'care', 'settings', 'keys'];
function showView(v) {
  if (!VIEWS.includes(v)) return;
  S.view = v; remember('prism.view', v);
  document.querySelectorAll('.view').forEach((el) => el.classList.toggle('active', el.id === 'view-' + v));
  document.querySelectorAll('.dock-btn[data-view]').forEach((b) => b.classList.toggle('active', b.dataset.view === v));
  if (v !== 'apps' && S.sel) closeInsp();
  if (v === 'disk') { renderDisk(); loadDisk(); }
  if (v === 'stats') { renderStats(); loadUsage(); }
  if (v === 'care') { renderCare(); loadHealth(); }
  if (v === 'updates') renderUpdates();
  if (v === 'settings') renderSettings();
  if (v === 'keys') renderKeys();
}
function renderAll() {
  renderApps(); renderUpdHead();
  if (S.view === 'updates') renderUpdates();
  if (S.view === 'care') renderCare();
  if (S.sel) renderInsp();
  const ups = S.apps.filter(hasUpd).length;
  $('tb-status').innerHTML = S.checking ? `<span class="spin-dot"></span>${T`กำลังตรวจอัปเดต…`}` : ups ? `<button class="tb-upd" id="tb-upd">${icon('download')}${T`มีอัปเดต ${ups} แอป`}</button>` : S.checkedAt ? `<span class="muted">${T`ทุกแอปล่าสุด · ${ago(S.checkedAt)}`}</span>` : '';
  const tu = $('tb-upd'); if (tu) tu.onclick = () => showView('updates');
}

/* ------------------------------------------------------------------ keys */
function cardsInGrid() { return [...$('app-grid').querySelectorAll('.app-card')]; }
function focusCard(i) {
  const cs = cardsInGrid(); if (!cs.length) return;
  S.focus = Math.max(0, Math.min(cs.length - 1, i));
  cs.forEach((c, j) => c.classList.toggle('kfocus', j === S.focus));
  cs[S.focus].scrollIntoView({ block: 'nearest', behavior: 'smooth' });
}
function onKey(e) {
  const typing = e.target.closest && e.target.closest('input, select, textarea');
  if (!$('modal').classList.contains('hidden')) return;
  if (e.key === 'F1') { e.preventDefault(); showView('keys'); return; }
  if (e.key === 'F5') { e.preventDefault(); checkNow(); if (S.view !== 'updates') showView('updates'); return; }
  if (e.ctrlKey && e.key.toLowerCase() === 'k') { e.preventDefault(); api.invoke('quick:open'); return; }
  if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); showView('apps'); $('app-search').focus(); $('app-search').select(); return; }
  if (e.ctrlKey && e.key.toLowerCase() === 'r') { e.preventDefault(); loadState(); toast(T`ค้นหาแอปในเครื่องใหม่แล้ว`); return; }
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'u') { e.preventDefault(); updateAll(); return; }
  if (e.key === 'Escape') {
    if (!$('ctx').classList.contains('hidden')) { hideCtx(); return; }
    if (typing && e.target.id === 'app-search') { if (S.query) { S.query = ''; e.target.value = ''; renderApps(); } else e.target.blur(); return; }
    if (S.sel) { closeInsp(); return; }
    return;
  }
  if (typing) { if (e.target.id === 'app-search' && (e.key === 'ArrowDown' || e.key === 'Enter')) { e.preventDefault(); e.target.blur(); focusCard(0); if (e.key === 'Enter') { const a = visibleApps()[0]; if (a) launch(a.key); } } return; }
  if (e.ctrlKey || e.altKey || e.metaKey) return;
  if (/^[1-6]$/.test(e.key)) { showView(VIEWS[+e.key - 1]); return; }
  if (S.view !== 'apps') return;
  const cs = cardsInGrid(); if (!cs.length) return;
  const cols = Math.max(1, Math.round($('app-grid').clientWidth / (cs[0].offsetWidth + 16)));
  const list = visibleApps(), cur = list[S.focus];
  if (e.key === 'ArrowRight') { e.preventDefault(); focusCard(S.focus + 1); }
  else if (e.key === 'ArrowLeft') { e.preventDefault(); focusCard(S.focus - 1); }
  else if (e.key === 'ArrowDown') { e.preventDefault(); focusCard(S.focus + cols); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); focusCard(S.focus - cols); }
  else if (e.key === 'Enter' && cur) { e.preventDefault(); launch(cur.key); }
  else if (e.key === ' ' && cur) { e.preventDefault(); if (S.sel === cur.key) closeInsp(); else openInsp(cur.key); }
  else if (e.key.toLowerCase() === 'u' && cur && hasUpd(cur)) runJob(cur.key, 'update');
}

/* -------------------------------------------------------------------- boot */
async function boot() {
  api.invoke('app:lang', lang);
  translateDom(document.body);
  hydrateIcons();
  hydrateLogo(document);
  setLook(savedLook());
  setTheme(savedTheme());
  startBackground($('bg'));
  $('win-min').onclick = () => api.invoke('win:min');
  $('win-max').onclick = () => api.invoke('win:max');
  $('win-close').onclick = () => { if (native) api.invoke('win:close'); else window.close(); };
  $('btn-info').onclick = showInfo;
  $('btn-quick').onclick = () => api.invoke('quick:open');
  const themeIcon = () => { $('btn-theme').firstElementChild.innerHTML = icon(theme.dark ? 'day' : 'moon'); };
  {
    const pop = $('theme-pop'), tbtn = $('btn-theme'), isOpen = () => !pop.classList.contains('hidden');
    const sync = () => {
      pop.querySelectorAll('[data-mode]').forEach((b) => b.classList.toggle('on', (b.dataset.mode === 'dark') === theme.dark));
      pop.querySelectorAll('[data-look]').forEach((b) => b.classList.toggle('on', (b.dataset.look === 'classic') === theme.classic));
    };
    const place = () => { const r = tbtn.getBoundingClientRect(), w = pop.offsetWidth; pop.style.left = Math.max(8, Math.min(r.right - w + 8, innerWidth - w - 8)) + 'px'; pop.style.top = r.bottom + 12 + 'px'; };
    const close = () => { pop.classList.add('hidden'); tbtn.classList.remove('open'); };
    tbtn.onclick = () => { if (isOpen()) { close(); return; } hideCtx(); sync(); pop.classList.remove('hidden'); tbtn.classList.add('open'); place(); };
    pop.querySelectorAll('[data-mode]').forEach((b) => { b.onclick = () => { setTheme(b.dataset.mode === 'dark'); themeIcon(); sync(); }; });
    pop.querySelectorAll('[data-look]').forEach((b) => { b.onclick = () => { setLook(b.dataset.look === 'classic'); sync(); }; });
    addEventListener('pointerdown', (e) => { if (isOpen() && !pop.contains(e.target) && !tbtn.contains(e.target)) close(); }, true);
    addEventListener('keydown', (e) => { if (e.key === 'Escape' && isOpen()) { e.stopPropagation(); close(); } }, true);
    addEventListener('resize', () => { if (isOpen()) place(); });
  }
  themeIcon();
  const ls = $('lang-switch');
  ls.dataset.lang = lang;
  ls.querySelectorAll('button').forEach((b) => {
    b.classList.toggle('on', b.dataset.lang === lang);
    b.onclick = () => {
      if (b.dataset.lang === lang) return;
      ls.dataset.lang = b.dataset.lang;
      remember('prism.lang', b.dataset.lang);
      setTimeout(() => { if (new URLSearchParams(location.search).has('lang')) location.search = ''; else location.reload(); }, 260);
    };
  });
  addEventListener('pointermove', (e) => {
    const g = e.target.closest && e.target.closest('.glass'); if (!g) return;
    const r = g.getBoundingClientRect();
    g.style.setProperty('--mx', e.clientX - r.left + 'px'); g.style.setProperty('--my', e.clientY - r.top + 'px');
  });
  addEventListener('pointerdown', (e) => { if (!e.target.closest('#ctx')) hideCtx(); }, true);
  addEventListener('contextmenu', (e) => {
    const card = e.target.closest && e.target.closest('.app-card, .upd-row, .disk-row');
    if (card) { e.preventDefault(); const a = byKey(card.dataset.key); if (a) appMenu(a, e.clientX, e.clientY); return; }
    if (!e.target.closest('input, textarea, .notes, .insp-path')) e.preventDefault();
  });
  addEventListener('keydown', onKey);

  // dock + controls
  document.querySelectorAll('.dock-btn[data-view]').forEach((b) => { b.onclick = () => showView(b.dataset.view); });
  $('app-search').oninput = debounce(() => { S.query = $('app-search').value.trim(); renderApps(); }, 90);
  $('app-sort').value = S.sort;
  $('app-sort').onchange = () => { S.sort = $('app-sort').value; remember('hub.sort', S.sort); renderApps(); };
  document.querySelectorAll('#app-filters .chip').forEach((c) => { c.onclick = () => setFilter(c.dataset.f); });
  $('app-grid').addEventListener('click', (e) => {
    const card = e.target.closest('.app-card'); if (!card) return;
    const a = byKey(card.dataset.key); if (!a) return;
    S.focus = cardsInGrid().indexOf(card);
    const b = e.target.closest('[data-act]');
    if (!b) { if (S.sel === a.key) closeInsp(); else openInsp(a.key); return; }
    const act = b.dataset.act;
    if (act === 'open') launch(a.key);
    else if (act === 'install' || act === 'update') runJob(a.key, act);
    else if (act === 'guide') openWhat('guide', a.key);
    else if (act === 'details') { if (S.sel === a.key) closeInsp(); else openInsp(a.key); }
    else if (act === 'cancel') api.invoke('hub:cancel', { key: a.key });
    else if (act === 'more') { const r = b.getBoundingClientRect(); appMenu(a, r.left - 160, r.bottom + 6); }
  });
  $('app-grid').addEventListener('dblclick', (e) => { const card = e.target.closest('.app-card'); if (card && !e.target.closest('button')) launch(card.dataset.key); });
  $('insp-close').onclick = closeInsp;
  $('btn-check').onclick = checkNow;
  $('btn-update-all').onclick = updateAll;
  $('btn-disk').onclick = () => { S.disk = {}; renderDisk(); loadDisk(); };
  document.querySelectorAll('#stat-range .tab').forEach((t) => { t.onclick = () => { S.statRange = +t.dataset.r; remember('hub.range', String(S.statRange)); renderStats(); }; });
  $('btn-health').onclick = loadHealth;
  $('btn-fixall').onclick = fixAll;
  $('btn-backup').onclick = doBackup;
  $('btn-restore').onclick = () => doRestore();
  $('btn-bkdir').onclick = () => openWhat('backups');

  // live events from Rust
  api.on('hub:rel', (r) => { if (r && r.key) { S.rel[r.key] = r; renderAll(); } });
  api.on('hub:checked', () => { S.checking = false; S.checkedAt = Date.now(); renderAll(); });
  api.on('hub:job', onJob);
  api.on('hub:running', (open) => {
    const set = new Set(open || []); let changed = false;
    for (const a of S.apps) { const r = set.has(a.key); if (a.running !== r) { a.running = r; changed = true; } }
    if (changed) { renderApps(); if (S.sel) renderInsp(); }
  });
  api.on('hub:nav', (n) => { if (n.view) showView(n.view); if (n.key) { showView('apps'); openInsp(n.key); } });
  api.on('hub:hotkey', (h) => { S.hotkeyOk = h.ok; });
  // coming back to the window: look again (apps may have been installed / removed meanwhile)
  let lastFocus = 0;
  addEventListener('focus', () => { if (Date.now() - lastFocus > 5000) { lastFocus = Date.now(); loadState(); } });
  setInterval(() => { if (!document.hidden) renderUpdHead(); }, 30000);

  S.settings = (await api.invoke('hub:settings')) || {};
  syncHotkeyLabel();
  await loadState();
  try { const v = localStorage.getItem('prism.view'); if (v && VIEWS.includes(v)) showView(v); } catch { /* */ }
  api.invoke('app:ready');
  loadRel(false);       // cache first (instant), Rust also checks GitHub 4 s after start
  loadUsage();
  setTimeout(async () => { S.health = await api.invoke('hub:health'); renderCare(); }, 2500);

  // self-test hook: PRISM_ACT=en,dark,view:updates,insp:code,menu:code,quick,info,check,disk,stats,care,job:install:rec,wait:<ms>,quit …
  const acts = String((await api.invoke('about:info')).test || (!native && new URLSearchParams(location.search).get('act')) || '').split(',').filter(Boolean);
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const press = (el) => { el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); el.dispatchEvent(new PointerEvent('pointerup', { bubbles: true })); el.click(); };
  for (const a of acts) {
    const [cmd, ...rest] = a.split(':'); const arg = rest.join(':');
    api.invoke('app:log', 'test act ' + a);
    if (cmd === 'en' || cmd === 'th') { if (lang !== cmd) { remember('prism.lang', cmd); location.reload(); return; } }
    else if (cmd === 'dark' || cmd === 'light') { setTheme(cmd === 'dark'); themeIcon(); }
    else if (cmd === 'themepop' || cmd === 'classic' || cmd === 'glass') { if (cmd === 'themepop') press($('btn-theme')); else setLook(cmd === 'classic'); }
    else if (cmd === 'info') showInfo();
    else if (cmd === 'updfake') window.__prismUpdFake = true;
    else if (cmd === 'view') showView(arg);
    else if (cmd === 'insp') { showView('apps'); openInsp(arg); }
    else if (cmd === 'menu') { const c = document.querySelector(`.app-card[data-key="${arg}"]`); if (c) { const r = c.getBoundingClientRect(); appMenu(byKey(arg), r.left + 60, r.top + 40); } }
    else if (cmd === 'filter') setFilter(arg);
    else if (cmd === 'search') { $('app-search').value = decodeURIComponent(arg); S.query = decodeURIComponent(arg); renderApps(); }
    else if (cmd === 'quick') api.invoke('quick:open');
    else if (cmd === 'check') { checkNow(); }
    else if (cmd === 'notes') { S.notesOpen[arg] = true; showView('updates'); }
    else if (cmd === 'hist') { S.histKey = arg; showView('updates'); }
    else if (cmd === 'job') { const [op, key, data] = arg.split(':'); if (op === 'uninstall') api.invoke('hub:job', { key, op, close: true, data: data === 'data' }); else runJob(key, op, { close: true }); } // uninstall skips the confirm box
    else if (cmd === 'backup') { const [k, p] = arg.split('@'); const r = await api.invoke('hub:backup', { keys: k.split('+'), path: p ? decodeURIComponent(p) : undefined }); api.invoke('app:log', 'test backup ' + JSON.stringify(r).slice(0, 300)); }
    else if (cmd === 'restore') { const [k, p] = arg.split('@'); const r = await api.invoke('hub:restore', { keys: k.split('+'), path: decodeURIComponent(p) }); api.invoke('app:log', 'test restore ' + JSON.stringify(r).slice(0, 300)); }
    else if (cmd === 'focus') focusCard(+arg || 0);
    else if (cmd === 'scroll') { const v = document.querySelector('.view.active'); if (v) v.scrollTop = +arg || 99999; }
    else if (cmd === 'wait') await wait(+arg || 500);
    else if (cmd === 'quit') api.invoke('app:quit');
  }
}
boot();

/* >>> prism-update-nudge (tools/brand/apply-web.js) */
{
  // Checks GitHub quietly a few seconds after start (and every 6 h). New version → dot on Info + a chip that slides out
  // once per version; clicking either opens Info already showing "Update now".
  const btn = document.getElementById('btn-info'), SEEN = 'prism.updSeen';
  let found = null;
  const chipOut = (r) => {
    let seen = null; try { seen = localStorage.getItem(SEEN); } catch {}
    if (seen === r.latest || document.querySelector('.upd-chip')) return;
    const chip = document.createElement('button');
    chip.className = 'upd-chip';
    chip.innerHTML = `<i></i><span>${T`มีเวอร์ชันใหม่ v${esc(r.latest)}`}</span><u>${T`(ตอนนี้ v${esc(r.current)})`}</u><b>${T`อัปเดต`}</b>`;
    document.body.appendChild(chip);
    const place = () => { const b = btn.getBoundingClientRect(); chip.style.top = `${b.bottom + 10}px`; chip.style.right = `${Math.max(8, innerWidth - b.right - 6)}px`; };
    place(); addEventListener('resize', place);
    requestAnimationFrame(() => requestAnimationFrame(() => chip.classList.add('show')));
    const hide = () => { chip.classList.remove('show'); removeEventListener('resize', place); setTimeout(() => chip.remove(), 450); };
    chip.onclick = () => { hide(); btn.click(); };
    setTimeout(hide, 10000);
  };
  const check = async () => {
    let r; try { r = window.__prismUpdFake ? { ok: true, hasUpdate: true, latest: '9.9.9', current: '1.0.0' } : await api.invoke('update:check'); } catch { return; } // __prismUpdFake = test hook (PRISM_ACT updfake)
    if (!r || !r.ok || !r.hasUpdate) return;
    const fresh = !found || found.latest !== r.latest;
    found = r;
    btn.classList.add('has-update');
    if (fresh) btn.classList.remove('seen');
    btn.title = T`มีเวอร์ชันใหม่ v${r.latest} — กดเพื่ออัปเดต`;
    chipOut(r);
  };
  setTimeout(check, 4000);
  setInterval(check, 6 * 3600e3);
  btn.addEventListener('click', () => {
    if (!found) return;
    try { localStorage.setItem(SEEN, found.latest); } catch {}
    btn.classList.add('seen');
    document.querySelector('.upd-chip')?.classList.remove('show');
    const t0 = performance.now();
    const go = () => { const c = document.getElementById('about-check'); if (c && !c.disabled && c.isConnected) c.click(); else if (performance.now() - t0 < 2500) requestAnimationFrame(go); };
    requestAnimationFrame(go);
  });
}
/* <<< prism-update-nudge */
