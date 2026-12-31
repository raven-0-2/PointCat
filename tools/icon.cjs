// Generate the small Windows icon locally. Only Node's built-ins are needed.
const fs = require("node:fs");
const path = require("node:path");
const size = 32;
const ico = Buffer.alloc(22 + 40 + size * size * 4 + size * 4);
ico.writeUInt16LE(1, 2);
ico.writeUInt16LE(1, 4);
ico[6] = ico[7] = size;
ico.writeUInt16LE(1, 10);
ico.writeUInt16LE(32, 12);
ico.writeUInt32LE(ico.length - 22, 14);
ico.writeUInt32LE(22, 18);
ico.writeUInt32LE(40, 22);
ico.writeUInt32LE(size, 26);
ico.writeUInt32LE(size * 2, 30);
ico.writeUInt16LE(1, 34);
ico.writeUInt16LE(32, 36);

function head(x, y) {
  return (x / 13) ** 2 + ((y - 18) / 10.5) ** 2 < 1 ||
    (y >= 3 && y < 17 && x <= 10 + y * 0.16 && x >= 12 - y * 0.95);
}
for (let row = 0; row < size; row++) {
  for (let col = 0; col < size; col++) {
    const x = Math.abs(col - 15.5), y = row + 0.5;
    let color = 0;
    for (let a = 0; a < 6.28; a += 0.2) {
      if (head(x + 2 * Math.cos(a), y + 2 * Math.sin(a))) color = 0xffffffff;
    }
    if (head(x, y)) color = 0xff101016;
    if (((x - 5.5) / 3.5) ** 2 + ((y - 17.5) / 4) ** 2 < 1 && Math.abs(x - 5.5) >= 1)
      color = 0xffffd33c;
    if (x < 1.6 && y >= 21 && y < 23) color = 0xfffff9ed;
    ico.writeUInt32LE(color, 62 + 4 * ((31 - row) * 32 + col));
  }
}
const folder = path.join(__dirname, "../src-tauri/icons");
fs.mkdirSync(folder, {recursive: true});
fs.writeFileSync(path.join(folder, "icon.ico"), ico);
