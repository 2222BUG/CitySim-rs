const fs = require('fs');
const path = require('path');
const target = process.argv[2];
function walk(dir, depth) {
  let out = [];
  let entries = [];
  try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch (e) { return [`ERR ${e.message}`]; }
  for (const e of entries) {
    if (e.name === 'node_modules') continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      out.push('D ' + p);
      if (depth > 0) out = out.concat(walk(p, depth - 1));
    } else {
      let sz = 0; try { sz = fs.statSync(p).size; } catch {}
      out.push('F ' + p + ' ' + sz);
    }
  }
  return out;
}
console.log(walk(target, Number(process.argv[3] || 1)).join('\n'));
