// Manual export only. In a scratch directory install esbuild@0.28.2, playwright@1.66.1
// and pngjs@7, then run npx playwright install chromium --only-shell.
// NODE_PATH=$PWD/node_modules node /path/to/tools/bloub/export.mjs /path/to/bloub
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const { build } = require('esbuild');
const { chromium } = require('playwright');
const { PNG } = require('pngjs');
const source = resolve(process.argv[2]);
const assets = new URL('../../assets/bloub/', import.meta.url);
const git = (...args) => execFileSync('git', ['-C', source, ...args], { encoding: 'utf8' }).trim();
assert.equal(git('rev-parse', 'HEAD'), '362393c2cc26986df8d6af6cafdb7f5720393379');
assert.equal(git('status', '--porcelain', '--', 'packages/core', 'LICENSE'), '');
const license = readFileSync(resolve(source, 'LICENSE'));
assert.deepEqual(license, readFileSync(new URL('LICENSE', assets)));

const shapes = 'circle triangle diamond squircle capsule hexagon pebble cloud droplet ghost spark pentagon octopus flower'.split(' ');
const states = ['idle', 'listen', 'think', 'work', 'speak', 'sleep'];
const materials = ['flat', 'plush', 'sticker', 'matrix'];
// The four portraits in Bloub's README. Other presets use the shape's own swatch.
const hero = {
  'flat:cloud': { expression: 'natural' },
  'plush:octopus': { expression: 'smile' },
  'sticker:ghost': { expression: 'curious', color: 'ink' },
  'matrix:squircle': { color: 'turquoise', view: 'center' },
};
const bundle = await build({
  stdin: {
    contents: 'export {mountAvatar} from "./player/mount.ts"; export {SHAPES, STATES} from "./index.ts";',
    resolveDir: resolve(source, 'packages/core/src'),
  },
  define: { 'import.meta.env': 'undefined' },
  bundle: true, globalName: 'bloub', write: false, platform: 'browser',
});

// BLOUB v1, preset count, MIT text length (LE u16), verbatim MIT text, then one
// 80-byte record per preset: zero-padded key and six absolute (offset, length) u32 pairs.
const count = shapes.length * materials.length;
const header = Buffer.from([66, 76, 79, 85, 66, 1, count, 0, 0]);
header.writeUInt16LE(license.length, 7);
const index = Buffer.alloc(count * 80);
const chunks = [header, license, index];
let offset = header.length + license.length + index.length;
const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ deviceScaleFactor: 1 });
  await page.addScriptTag({ content: bundle.outputFiles[0].text });
  assert.deepEqual(await page.evaluate(() => bloub.SHAPES.map(s => s.id)), shapes);
  assert.deepEqual(await page.evaluate(() => bloub.STATES.map(s => s.id)), states);
  for (const material of materials) {
    const start = offset;
    for (const shape of shapes) {
      const key = material + ':' + shape;
      const base = (materials.indexOf(material) * shapes.length + shapes.indexOf(shape)) * 80;
      assert(index.write('bloub:' + key, base) < 32);
      const urls = await page.evaluate(async ({ material, shape, states, options }) => {
        const avatars = [];
        try {
          return await Promise.all(states.map(state => new Promise((accept, reject) => {
            const canvas = document.body.appendChild(document.createElement('canvas'));
            canvas.style.pointerEvents = 'none';
            const timeout = setTimeout(() => reject(Error('No poster for ' + state)), 30000);
            avatars.push(bloub.mountAvatar(canvas, {
              material, shape, state, ...options, paused: true, follow: false, size: 128,
              onMaterialError: error => reject(error.cause),
              onRenderStatus(status, cause) {
                clearTimeout(timeout);
                if (status !== 'ready') return reject(cause ?? Error(status));
                const url = canvas.toDataURL();
                // Bloub queues material errors before reporting the fallback frame.
                queueMicrotask(() => accept(url));
              },
            }));
          })));
        } finally {
          for (const avatar of avatars) avatar.destroy();
          document.body.replaceChildren();
        }
      }, { material, shape, states, options: hero[key] });
      for (const [i, url] of urls.entries()) {
        const image = PNG.sync.read(Buffer.from(url.split(',')[1], 'base64'));
        assert(image.width === 128 && image.height === 128 && image.alpha);
        let opaque = 0;
        for (let p = 0; p < 128 * 128; p++) {
          const alpha = image.data[p * 4 + 3];
          if (alpha === 255) opaque++;
          if (p % 128 === 0 || p % 128 === 127 || p < 128 || p >= 127 * 128) {
            assert(alpha < 8, key + ' touches edge in ' + states[i]);
          }
        }
        assert(opaque > 1000, key + ' is empty');
        // Preserve flat swatches, signature portraits and every alpha byte exactly.
        // For the other textured finishes round RGB by at most one level per channel.
        if (material !== 'flat' && !hero[key]) {
          for (let p = 0; p < image.data.length; p++) {
            if (p % 4 !== 3) image.data[p] = 3 * Math.round(image.data[p] / 3);
          }
        }
        const png = [-1, 0, 1, 2, 3, 4]
          .map(filterType => PNG.sync.write(image, { deflateLevel: 9, deflateStrategy: 0, filterType }))
          .reduce((a, b) => a.length <= b.length ? a : b);
        const at = base + 32 + i * 8;
        index.writeUInt32LE(offset, at);
        index.writeUInt32LE(png.length, at + 4);
        chunks.push(png);
        offset += png.length;
      }
    }
    console.log(material, offset - start, 'bytes');
  }
} finally {
  await browser.close();
}
assert.equal(chunks.length - 3, 336);
writeFileSync(new URL('posters.pack', assets), Buffer.concat(chunks));
