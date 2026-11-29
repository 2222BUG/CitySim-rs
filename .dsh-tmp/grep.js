const fs = require('fs');
const file = process.argv[2];
const re = new RegExp(process.argv[3], 'i');
const ctx = Number(process.argv[4] || 2);
const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/);
const hits = [];
for (let i = 0; i < lines.length; i++) {
  if (re.test(lines[i])) hits.push(i);
}
for (const i of hits.slice(0, 60)) {
  const from = Math.max(0, i - ctx);
  const to = Math.min(lines.length - 1, i + ctx);
  for (let j = from; j <= to; j++) console.log(String(j + 1).padStart(5) + ': ' + lines[j].slice(0, 400));
  console.log('-----');
}
console.log('TOTAL HITS ' + hits.length + ' / LINES ' + lines.length);
