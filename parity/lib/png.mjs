// Zero-dependency 8-bit PNG read/write, crop and pixel diff for the parity rig.
// Adapted from electroswag's parity-rig (lib/png.ts).
import { deflateSync, inflateSync } from "node:zlib";

/** @typedef {{ width: number, height: number, data: Uint8Array }} Image  straight RGBA */

export function decodePng(buf) {
  const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  let pos = 8;
  let width = 0;
  let height = 0;
  let type = 0;
  const idat = [];
  while (pos < buf.length) {
    const len = view.getUint32(pos);
    const kind = String.fromCharCode(buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]);
    const body = buf.subarray(pos + 8, pos + 8 + len);
    if (kind === "IHDR") {
      width = view.getUint32(pos + 8);
      height = view.getUint32(pos + 12);
      if (body[8] !== 8 || body[12] !== 0) throw new Error("only 8-bit non-interlaced PNGs");
      type = body[9];
    } else if (kind === "IDAT") idat.push(body);
    else if (kind === "IEND") break;
    pos += 12 + len;
  }
  const channels = type === 6 ? 4 : type === 2 ? 3 : 0;
  if (!channels) throw new Error(`unsupported PNG colour type ${type}`);
  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const out = new Uint8Array(width * height * 4);
  let prev = new Uint8Array(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    const cur = new Uint8Array(stride);
    for (let x = 0; x < stride; x++) {
      const a = x >= channels ? cur[x - channels] : 0;
      const b = prev[x];
      const c = x >= channels ? prev[x - channels] : 0;
      let v = line[x];
      if (filter === 1) v += a;
      else if (filter === 2) v += b;
      else if (filter === 3) v += (a + b) >> 1;
      else if (filter === 4) {
        const p = a + b - c;
        const pa = Math.abs(p - a);
        const pb = Math.abs(p - b);
        const pc = Math.abs(p - c);
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      cur[x] = v & 255;
    }
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 4;
      out[o] = cur[x * channels];
      out[o + 1] = cur[x * channels + 1];
      out[o + 2] = cur[x * channels + 2];
      out[o + 3] = channels === 4 ? cur[x * channels + 3] : 255;
    }
    prev = cur;
  }
  return { width, height, data: out };
}

const CRC = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function chunk(kind, body) {
  const out = new Uint8Array(12 + body.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, body.length);
  for (let i = 0; i < 4; i++) out[4 + i] = kind.charCodeAt(i);
  out.set(body, 8);
  let crc = 0xffffffff;
  for (const b of out.subarray(4, 8 + body.length)) crc = CRC[(crc ^ b) & 255] ^ (crc >>> 8);
  view.setUint32(8 + body.length, (crc ^ 0xffffffff) >>> 0);
  return out;
}

export function encodePng(img) {
  const head = new Uint8Array(13);
  const view = new DataView(head.buffer);
  view.setUint32(0, img.width);
  view.setUint32(4, img.height);
  head.set([8, 6, 0, 0, 0], 8);
  const stride = img.width * 4;
  const raw = new Uint8Array(img.height * (stride + 1));
  for (let y = 0; y < img.height; y++) {
    raw.set(img.data.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(raw, { level: 6 })),
    chunk("IEND", new Uint8Array()),
  ]);
}

/** The `{x, y, width, height}` box of `img` (a Playwright clip), clamped to its bounds. */
export function crop(img, { x, y, width: w, height: h }) {
  const x0 = Math.max(0, Math.min(img.width, Math.round(x)));
  const y0 = Math.max(0, Math.min(img.height, Math.round(y)));
  const width = Math.max(0, Math.min(img.width - x0, Math.round(w)));
  const height = Math.max(0, Math.min(img.height - y0, Math.round(h)));
  const data = new Uint8Array(width * height * 4);
  for (let row = 0; row < height; row++) {
    const from = ((y0 + row) * img.width + x0) * 4;
    data.set(img.data.subarray(from, from + width * 4), row * width * 4);
  }
  return { width, height, data };
}

/**
 * Pixels whose largest channel delta is over `threshold` count as different (so sub-pixel
 * anti-aliasing noise doesn't). The heatmap is magenta for strong differences (> 48), amber
 * for mild ones, over the web image's dimmed luminance. Pixels outside the smaller image count
 * as different.
 */
export function diffImages(web, rune, threshold = 14) {
  const width = Math.max(web.width, rune.width);
  const height = Math.max(web.height, rune.height);
  const out = new Uint8Array(width * height * 4);
  let diff = 0;
  let sum = 0;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 4;
      out[o + 3] = 255;
      if (x >= web.width || y >= web.height || x >= rune.width || y >= rune.height) {
        diff++;
        out.set([255, 64, 192], o);
        continue;
      }
      const a = (y * web.width + x) * 4;
      const b = (y * rune.width + x) * 4;
      const dr = Math.abs(web.data[a] - rune.data[b]);
      const dg = Math.abs(web.data[a + 1] - rune.data[b + 1]);
      const db = Math.abs(web.data[a + 2] - rune.data[b + 2]);
      const max = Math.max(dr, dg, db);
      sum += (dr + dg + db) / 3;
      if (max > threshold) {
        diff++;
        out.set(max > 48 ? [255, 45, 145] : [245, 165, 36], o);
      } else {
        const lum = Math.round(
          (web.data[a] * 0.299 + web.data[a + 1] * 0.587 + web.data[a + 2] * 0.114) * 0.35,
        );
        out.set([lum, lum, lum], o);
      }
    }
  }
  const total = width * height;
  const r2 = (n) => Math.round(n * 100) / 100;
  return {
    stats: {
      width,
      height,
      sizeMismatch: web.width !== rune.width || web.height !== rune.height,
      diffPct: total ? r2((diff / total) * 100) : 0,
      meanChannelDelta: total ? r2(sum / total) : 0,
    },
    image: { width, height, data: out },
  };
}
