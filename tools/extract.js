// Lists Thai UI strings that have no English entry in app/renderer/js/lang-en.js.
// T`…${x}…` templates become "…{}…"; static text / title / placeholder in the .html files too.
// Run: node tools/extract.js            (prints missing keys as JSON lines)
const fs = require('fs'), path = require('path');
const R = path.join(__dirname, '..', 'app', 'renderer');
const thai = /[฀-๿]/;
const keys = new Set();
// template literal scanner that understands nested ${ … `…` … }
function templates(src) {
  const out = [];
  for (let i = 0; i < src.length; i++) {
    if (src[i] === 'T' && src[i + 1] === '`' && !/[\w$]/.test(src[i - 1] || '')) {
      let j = i + 2, str = '', depth = 0;
      while (j < src.length) {
        const c = src[j];
        if (depth === 0 && c === String.fromCharCode(92)) { str += src[j + 1]; j += 2; continue; }
        if (depth === 0 && c === '`') break;
        if (depth === 0 && c === '$' && src[j + 1] === '{') { depth = 1; str += '{}'; j += 2; continue; }
        if (depth > 0) {
          if (c === '`') { j++; let d2 = 0; while (j < src.length && !(src[j] === '`' && d2 === 0)) { if (src[j] === '$' && src[j + 1] === '{') d2++; else if (src[j] === '}' && d2 > 0) d2--; j++; } j++; continue; }
          if (c === '{') depth++; else if (c === '}') depth--; j++; continue;
        }
        str += c; j++;
      }
      out.push(str); i = j;
    }
  }
  return out;
}
for (const f of fs.readdirSync(path.join(R, 'js'))) {
  if (!f.endsWith('.js') || f === 'lang-en.js' || f === 'brand.js') continue;
  const s = fs.readFileSync(path.join(R, 'js', f), 'utf8');
  for (const t of templates(s)) if (thai.test(t)) keys.add(t);
}
for (const f of ['index.html', 'quick.html']) {
  const s = fs.readFileSync(path.join(R, f), 'utf8').replace(/<script[\s\S]*?<\/script>/g, '');
  for (const m of s.matchAll(/>([^<>]+)</g)) { const t = m[1].trim(); if (thai.test(t)) keys.add(t); }
  for (const m of s.matchAll(/(?:title|placeholder)="([^"]+)"/g)) if (thai.test(m[1])) keys.add(m[1]);
}
const en = fs.readFileSync(path.join(R, 'js', 'lang-en.js'), 'utf8');
const have = new Set([...en.matchAll(/("(?:[^"\\]|\\.)*")\s*:/g)].map((m) => JSON.parse(m[1])));
const miss = [...keys].filter((k) => !have.has(k));
console.log(`${keys.size} strings, ${miss.length} without English`);
for (const k of miss) console.log(JSON.stringify(k));
