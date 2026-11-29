const fs = require('fs');
const path = require('path');
const root = process.argv[2];
const re = new RegExp(process.argv[3]);
const exts = ['.js', '.mjs', '.cjs', '.ts', '.tsx', '.json', '.md', '.d.ts'];
const limit = Number(process.argv[4] || 40);
let printed = 0;
const seen = new Set();
function walk(dir, depth) {
  if (printed >= limit) return;
  let entries = [];
  try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
  for (const e of entries) {
    if (printed >= limit) return;
    if (e.name === 'node_modules' || e.name === '.git') continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) { if (depth < 8) walk(p, depth + 1); continue; }
    if (!/\.(js|mjs|cjs|ts|tsx|json|md)$/.test(e.name)) continue;
    let buf;
    try { buf = fs.readFileSync(p, 'utf8'); } catch { continue; }
    if (buf.length > 8_000_000) continue;
    let m;
    const g = new RegExp(re.source, 'g');
    let count = 0;
    while ((m = g.exec(buf)) !== null && count < 3) {
      count++;
      const start = Math.max(0, m.index - 200);
      const end = Math.min(buf.length, m.index + 300);
      console.log('FILE ' + p + ' @' + m.index);
      console.log(buf.slice(start, end).replace(/\n/g, '\\n'));
      console.log('-----');
      printed++;
      if (printed >= limit) return;
    }
  }
}
walk(root, 0);
console.log('PRINTED ' + printed);
