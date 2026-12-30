// NODE_PATH=/path/to/node_modules node tools/bloub/verify.mjs /tmp/contact.png
// Decode every frame and lay out the four signature avatars in playback order.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const { PNG } = createRequire(import.meta.url)('pngjs');
const assets = new URL('../../assets/bloub/', import.meta.url);
const data = readFileSync(new URL('posters.pack', assets));
const first = 9 + data.readUInt16LE(7);
assert.equal(data.subarray(0, 7).toString(), 'BLOUB\x02\x38');
assert.deepEqual(data.subarray(9, first), readFileSync(new URL('LICENSE', assets)));
const clips = ['idle', 'listen', 'think', 'work', 'speak', 'sleep'].map((state, i) => {
  const pos = first + i * 64;
  const order = Array.from({ length: data[pos + 2] }, (_, j) => data[pos + 6 + j * 3]);
  const count = data[pos + 1];
  assert(order.every(index => index < count) && new Set(order).size === count);
  console.log(state, count, 'samples,', order.length, 'holds');
  return { start: data[pos], count, order };
});
const size = 80;
const hero = ['bloub:flat:cloud', 'bloub:plush:octopus', 'bloub:sticker:ghost', 'bloub:matrix:squircle'];
const sheet = new PNG({ width: size * Math.max(...clips.map(c => c.order.length)), height: size * 24 });
sheet.data.fill(0);
const frames = clips.reduce((n, clip) => n + clip.count, 0);
const record = 36 + 8 * frames;
const index = first + clips.length * 64;
let next = index + 56 * record;
let maxEdge = 0;
const keys = new Set();
for (let i = 0; i < 56; i++) {
  const base = index + i * record;
  const key = data.subarray(base, data.indexOf(0, base)).toString();
  keys.add(key);
  const group = hero.indexOf(key);
  for (const [j, clip] of clips.entries()) {
    const images = [];
    for (let k = 0; k < clip.count; k++) {
      const pos = base + 36 + (clip.start + k) * 8;
      assert.equal(data.readUInt32LE(pos), next);
      const start = next;
      next += data.readUInt32LE(pos + 4);
      const image = PNG.sync.read(data.subarray(start, next), { checkCRC: true });
      assert(image.width === size && image.height === size && image.alpha);
      let solid = 0;
      for (let p = 0; p < size * size; p++) {
        const a = image.data[p * 4 + 3];
        if (p % size === 0 || p % size === size - 1 || p < size || p >= (size - 1) * size) {
          maxEdge = Math.max(a, maxEdge);
        }
        if (a === 255) solid++;
      }
      assert(solid > size * size / 10);
      images.push(image);
    }
    assert(images.some(image => !image.data.equals(images[0].data)), key + ' has a static clip');
    if (group >= 0) clip.order.forEach((k, column) => {
      PNG.bitblt(images[k], sheet, 0, 0, size, size, column * size, (group * 6 + j) * size);
    });
  }
}
assert.equal(next, data.length);
assert(keys.size === 56 && hero.every(key => keys.has(key)));
assert(maxEdge < 8);
console.log(frames * 56, 'frames,', data.length, 'bytes, max edge alpha', maxEdge);
if (process.argv[2]) writeFileSync(process.argv[2], PNG.sync.write(sheet));
