// Réencode sans perte un PNG RGBA 8 bits (capture de Chromium) au plus compact : palette indexée
// avec transparence quand l'image a au plus 256 couleurs, meilleur filtre et meilleure stratégie
// de compression. Les icônes tray sont intégrées au résident, dont la taille a un budget (#49).
// Usage : node tools/png-pack.js fichier.png…   (ou require('./png-pack').pack(buffer))
const fs = require('fs');
const zlib = require('zlib');

const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function chunks(png) {
  const list = [];
  for (let i = 8; i < png.length; ) {
    const length = png.readUInt32BE(i);
    list.push({ type: png.toString('latin1', i + 4, i + 8), data: png.subarray(i + 8, i + 8 + length) });
    i += 12 + length;
  }
  return list;
}

function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

function predictor(filter, a, b, c) {
  return [0, a, b, (a + b) >> 1, paeth(a, b, c)][filter];
}

/** Lignes de pixels d'un PNG RGBA 8 bits non entrelacé. */
function decode(png) {
  const list = chunks(png);
  const ihdr = list.find((c) => c.type === 'IHDR').data;
  const width = ihdr.readUInt32BE(0);
  const height = ihdr.readUInt32BE(4);
  const raw = zlib.inflateSync(Buffer.concat(list.filter((c) => c.type === 'IDAT').map((c) => c.data)));
  const stride = width * 4;
  const rows = [];
  let prev = Buffer.alloc(stride);
  for (let y = 0, i = 0; y < height; y++, i += stride + 1) {
    const line = Buffer.from(raw.subarray(i + 1, i + 1 + stride));
    for (let x = 0; x < stride; x++) {
      const a = x >= 4 ? line[x - 4] : 0;
      const c = x >= 4 ? prev[x - 4] : 0;
      line[x] = (line[x] + predictor(raw[i], a, prev[x], c)) & 255;
    }
    rows.push(line);
    prev = line;
  }
  return { width, height, rows };
}

function filterRow(line, prev, bpp, filter) {
  const out = Buffer.alloc(line.length + 1);
  out[0] = filter;
  for (let x = 0; x < line.length; x++) {
    const a = x >= bpp ? line[x - bpp] : 0;
    const c = x >= bpp ? prev[x - bpp] : 0;
    out[x + 1] = (line[x] - predictor(filter, a, prev[x], c)) & 255;
  }
  return out;
}

const cost = (row) => row.subarray(1).reduce((sum, v) => sum + (v < 128 ? v : 256 - v), 0);

/** Données filtrées : un même filtre partout (0 à 4), ou le meilleur par ligne. */
function filterings(rows, bpp) {
  const candidates = [];
  for (const choice of [0, 1, 2, 3, 4, 'adaptive']) {
    let prev = Buffer.alloc(rows[0].length);
    const out = rows.map((line) => {
      const filters = choice === 'adaptive' ? [0, 1, 2, 3, 4] : [choice];
      const best = filters
        .map((f) => filterRow(line, prev, bpp, f))
        .reduce((x, y) => (cost(y) < cost(x) ? y : x));
      prev = line;
      return best;
    });
    candidates.push(Buffer.concat(out));
  }
  return candidates;
}

function smallestIdat(rows, bpp) {
  let best = null;
  for (const data of filterings(rows, bpp)) {
    for (const memLevel of [8, 9]) {
      for (const strategy of [zlib.constants.Z_DEFAULT_STRATEGY, zlib.constants.Z_FILTERED, zlib.constants.Z_RLE]) {
        const out = zlib.deflateSync(data, { level: 9, memLevel, strategy });
        if (!best || out.length < best.length) best = out;
      }
    }
  }
  return best;
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, 'latin1');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(zlib.crc32(Buffer.concat([head.subarray(4), data])) >>> 0, 0);
  return Buffer.concat([head, data, crc]);
}

function header(width, height, colorType) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = colorType;
  return chunk('IHDR', ihdr);
}

function indexed({ width, height, rows }, colors) {
  const index = new Map(colors.map((c, i) => [c, i]));
  const indices = rows.map((line) => {
    const out = Buffer.alloc(width);
    for (let x = 0; x < width; x++) out[x] = index.get(line.readUInt32BE(x * 4));
    return out;
  });
  const palette = Buffer.alloc(colors.length * 3);
  colors.forEach((c, i) => palette.writeUIntBE(c >>> 8, i * 3, 3));
  let alpha = Buffer.from(colors.map((c) => c & 255));
  let end = alpha.length;
  while (end > 0 && alpha[end - 1] === 255) end--;
  alpha = alpha.subarray(0, end);
  return Buffer.concat([
    SIGNATURE,
    header(width, height, 3),
    chunk('PLTE', palette),
    ...(alpha.length ? [chunk('tRNS', alpha)] : []),
    chunk('IDAT', smallestIdat(indices, 1)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** PNG le plus compact parmi l'original et ses réencodages sans perte (RGBA 8 bits seulement). */
function pack(png) {
  const ihdr = chunks(png).find((c) => c.type === 'IHDR').data;
  if (ihdr[8] !== 8 || ihdr[9] !== 6 || ihdr[12] !== 0) return png;
  const image = decode(png);
  const counts = new Map();
  for (const line of image.rows) {
    for (let x = 0; x < image.width; x++) {
      const rgba = line.readUInt32BE(x * 4);
      counts.set(rgba, (counts.get(rgba) || 0) + 1);
    }
  }
  const candidates = [
    png,
    Buffer.concat([
      SIGNATURE,
      header(image.width, image.height, 6),
      chunk('IDAT', smallestIdat(image.rows, 4)),
      chunk('IEND', Buffer.alloc(0)),
    ]),
  ];
  if (counts.size <= 256) {
    const colors = [...counts.keys()];
    const alpha = (c) => c & 255;
    const lum = (c) => (c >>> 24) + ((c >>> 16) & 255) + ((c >>> 8) & 255);
    // Opaques en fin de palette : la table de transparence s'arrête avant elles.
    const orders = [
      (x, y) => alpha(x) - alpha(y),
      (x, y) => alpha(x) - alpha(y) || counts.get(y) - counts.get(x),
      (x, y) => (alpha(x) === 255) - (alpha(y) === 255) || lum(x) - lum(y),
    ];
    for (const order of orders) candidates.push(indexed(image, [...colors].sort(order)));
  }
  return candidates.reduce((x, y) => (y.length < x.length ? y : x));
}

module.exports = { pack };

if (require.main === module) {
  let before = 0;
  let after = 0;
  for (const file of process.argv.slice(2)) {
    const png = fs.readFileSync(file);
    const packed = pack(png);
    before += png.length;
    after += packed.length;
    fs.writeFileSync(file, packed);
  }
  console.log(`${before} → ${after} octets`);
}
