// App tiles for cards / lists / the quick launcher: the app's coloured tile + its white glyph (tools/brand/logos.js,
// copied into brand.js at build time). Unknown app → a neutral tile with its first letter.
import { BRAND } from './brand.js';

let uid = 0;
const escA = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
export function tile(key, name = '') {
  const b = BRAND[key];
  const id = 't' + (++uid);
  if (!b) {
    const ch = escA((name.replace(/^Prism\s+/i, '')[0] || '?').toUpperCase());
    return `<svg class="tile" viewBox="0 0 100 100"><defs><linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#9aa6c8"/><stop offset="1" stop-color="#5d6890"/></linearGradient></defs><rect x="3" y="3" width="94" height="94" rx="24" fill="url(#${id})"/><text x="50" y="66" text-anchor="middle" font-size="46" font-weight="700" fill="#fff" font-family="IBM Plex Sans Thai, Segoe UI, sans-serif">${ch}</text></svg>`;
  }
  const [deep, mid, light, acc] = b.c;
  return `<svg class="tile" viewBox="0 0 100 100" style="--g-deep:${deep}"><defs>
    <linearGradient id="${id}a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${mid}"/><stop offset="1" stop-color="${deep}"/></linearGradient>
    <radialGradient id="${id}b" cx=".3" cy=".2" r=".9"><stop offset="0" stop-color="#fff" stop-opacity=".38"/><stop offset=".6" stop-color="#fff" stop-opacity="0"/></radialGradient>
    <linearGradient id="${id}c" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${light}" stop-opacity=".55"/><stop offset="1" stop-color="${acc}" stop-opacity=".15"/></linearGradient>
    <filter id="${id}d" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="1.6" stdDeviation="2" flood-color="${deep}" flood-opacity=".7"/></filter></defs>
    <rect x="3" y="3" width="94" height="94" rx="24" fill="url(#${id}a)"/>
    <rect x="15" y="15" width="70" height="70" rx="20" transform="rotate(30 50 50)" fill="url(#${id}c)"/>
    <rect x="3" y="3" width="94" height="94" rx="24" fill="url(#${id}b)"/>
    <g filter="url(#${id}d)" transform="translate(50 50) scale(.82) translate(-50 -50)">${b.glyph}</g></svg>`;
}
export const brandColor = (key) => (BRAND[key] ? BRAND[key].c : ['#5d6890', '#9aa6c8', '#c9d0e6', '#bcd3ff']);
