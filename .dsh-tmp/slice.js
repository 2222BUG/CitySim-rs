const fs = require('fs');
const file = process.argv[2];
const start = Number(process.argv[3]);
const len = Number(process.argv[4] || 2000);
const buf = fs.readFileSync(file, 'utf8');
console.log(buf.slice(start, start + len));
