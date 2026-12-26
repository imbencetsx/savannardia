/** Reads a screenshot (a PNG with 8 bits a channel) and counts where two differ. */
import { inflateSync } from "node:zlib";

export function picture(png) {
  const width = png.readUInt32BE(16);
  const height = png.readUInt32BE(20);
  const channels = { 2: 3, 6: 4 }[png[25]];
  if (png[24] !== 8 || !channels || png[28]) throw new Error("not a plain RGB picture");
  const parts = [];
  for (let at = 8; at < png.length; ) {
    const length = png.readUInt32BE(at);
    if (png.toString("latin1", at + 4, at + 8) === "IDAT") parts.push(png.subarray(at + 8, at + 8 + length));
    at += length + 12;
  }
  const raw = inflateSync(Buffer.concat(parts));
  const stride = width * channels;
  const pixels = Buffer.alloc(stride * height);
  for (let row = 0; row < height; row++) {
    const filter = raw[row * (stride + 1)];
    for (let at = 0; at < stride; at++) {
      const here = row * stride + at;
      const left = at >= channels ? pixels[here - channels] : 0;
      const up = row ? pixels[here - stride] : 0;
      const corner = row && at >= channels ? pixels[here - stride - channels] : 0;
      let guess = [0, left, up, (left + up) >> 1][filter];
      if (filter === 4) {
        const [a, b, c] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)];
        guess = a <= b && a <= c ? left : b <= c ? up : corner;
      }
      pixels[here] = raw[row * (stride + 1) + 1 + at] + guess;
    }
  }
  return { width, height, channels, pixels };
}

export function color({ width, channels, pixels }, x, y) {
  const at = (y * width + x) * channels;
  return [...pixels.subarray(at, at + 3)];
}

/** How many pixels differ by more than a shade, in the rows from `top` to `bottom`. */
export function difference(one, other, { top = 0, bottom = one.height } = {}) {
  if (one.width !== other.width || one.height !== other.height) return one.width * one.height;
  let count = 0;
  for (let pixel = top * one.width; pixel < bottom * one.width; pixel++) {
    const [at, to] = [pixel * one.channels, pixel * other.channels];
    if ([0, 1, 2].some((part) => Math.abs(one.pixels[at + part] - other.pixels[to + part]) > 4)) count++;
  }
  return count;
}
