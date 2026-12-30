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
// Sample times in milliseconds, then [exclusive end, sample index] holds.
// The first sample is the clip's poster. Blink peaks and line changes come
// from packages/core/src/states. Reuse poses on the way back to rest.
const clips = {
  idle: {
    samples: [0, 900, 1550, 1860, 5400, 5930],
    holds: [[480,0],[1190,1],[1825,2],[1930,3],[2800,2],[3230,1],[4460,0],[4980,1],
            [5885,4],[6020,5],[6660,4],[7600,0]],
  },
  listen: {
    samples: [2640, 0, 800, 1940],
    holds: [[410,1],[1470,2],[1905,1],[2010,3],[2160,1],[2270,2],[3300,0],[3600,2],
            [3900,1],[4360,2],[4800,1]],
  },
  think: {
    samples: [3192, 0, 1690, 1970, 2200, 2620, 4120, 4340, 4610],
    holds: [[1650,1],[1765,2],[1880,1],[2060,3],[2350,4],[2890,5],[3900,0],[4030,5],
            [4295,6],[4410,7],[4750,8],[5600,1]],
  },
  work: {
    samples: [1008, 0, 400, 655, 900, 1310, 1510, 1790, 2020, 2480, 2710, 2960],
    holds: [[335,1],[465,2],[835,3],[965,4],[1260,0],[1370,5],[1735,6],[1850,7],
            [2280,8],[2650,9],[2780,10],[2925,1],[3025,11],[3200,1]],
  },
  speak: {
    samples: [936, 0, 425, 1770, 2280, 3400],
    holds: [[235,1],[590,2],[1350,0],[1640,2],[2020,3],[2235,1],[2370,4],[2660,1],
            [2990,3],[4120,5],[4560,3],[5200,1]],
  },
  sleep: {
    samples: [880, 0, 1826, 3070],
    holds: [[500,1],[1290,0],[2550,2],[3620,3],[4400,1]],
  },
};
const size = 80;
const states = Object.keys(clips);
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
    contents: `
      export {SHAPES, STATES} from "./index.ts";
      export {resolveOptions} from "./player/options.ts";
      export {createSampler} from "./player/sampler.ts";
      export {connectDevice} from "./webgl/device.ts";
      export {createSelection} from "./player/selection.ts";
    `,
    resolveDir: resolve(source, 'packages/core/src'),
  },
  define: { 'import.meta.env': 'undefined' },
  bundle: true, globalName: 'bloub', write: false, platform: 'browser',
});

// BLOUB v2. After the license, six 64-byte timelines shared by all
// presets. Each record then has a padded key, RGB, one reserved byte
// and absolute (offset, length) u32 pairs. All integers little endian.
const count = shapes.length * materials.length;
const header = Buffer.from([66, 76, 79, 85, 66, 2, count, 0, 0]);
header.writeUInt16LE(license.length, 7);
const timelines = Buffer.alloc(states.length * 64);
let frames = 0;
for (const [i, state] of states.entries()) {
  const { samples, holds } = clips[state];
  const base = i * 64;
  timelines.set([frames, samples.length, holds.length, 0], base);
  frames += samples.length;
  assert(holds.length <= 20 && frames < 256);
  for (const [j, [end, sample]] of holds.entries()) {
    assert(sample < samples.length && end > (holds[j - 1]?.[0] ?? 0));
    timelines.writeUInt16LE(end, base + 4 + j * 3);
    timelines[base + 6 + j * 3] = sample;
  }
}
const record = 36 + frames * 8;
const index = Buffer.alloc(count * record);
const chunks = [header, license, timelines, index];
let offset = chunks.reduce((n, chunk) => n + chunk.length, 0);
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
      const base = (materials.indexOf(material) * shapes.length + shapes.indexOf(shape)) * record;
      assert(index.write('bloub:' + key, base) < 32);
      // Drive the same sampler and WebGL2 material as mountAvatar, with a
      // deterministic clock and no per-mount offset. Rust staggers each bot.
      const { urls, rgb } = await page.evaluate(async ({ material, shape, clips, options, size }) => {
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = size;
        const fail = () => { throw Error('WebGL context lost'); };
        const device = bloub.connectDevice(canvas, { onLost: fail, onRestored: fail });
        const ready = Promise.withResolvers();
        const renderer = bloub.createSelection(device, {
          destroyed: false, refresh: ready.resolve, report: error => { throw error.cause; },
        });
        try {
          renderer.select(material);
          if (!renderer.drawable) await ready.promise;
          const urls = [];
          let rgb;
          for (const [state, { samples, holds }] of Object.entries(clips)) {
            const props = bloub.resolveOptions({ material, shape, state, ...options, size });
            const { scene } = props;
            if (Math.round(scene.state.duration * 1000) !== holds.at(-1)[0] ||
                Math.round(scene.state.posterFor() * 1000) !== samples[0]) throw Error(state);
            rgb = scene.colors.body.map(c => Math.round(c * 255));
            const sampler = bloub.createSampler();
            sampler.sample(props, 0, null);
            const start = urls.length;
            for (const ms of samples.toSorted((a, b) => a - b)) {
              const frame = sampler.sample(props, ms, null);
              // Keep the full plush fibers and their soft ground shadow in
              // view, including the widest attentive lean, at every pose.
              const transform = { ...frame.transform };
              if (material === 'plush') {
                for (const axis of ['x', 'y', 'scaleX', 'scaleY']) transform[axis] *= 0.94;
              }
              if (renderer.draw({ ...frame, transform }, scene, sampler.clock, null) !== 'ready') fail();
              urls[start + samples.indexOf(ms)] = canvas.toDataURL();
            }
          }
          return { urls, rgb };
        } finally {
          device.disconnect();
        }
      }, { material, shape, clips, options: hero[key], size });
      index.set(rgb, base + 32);
      assert.equal(urls.length, frames);
      for (const [i, url] of urls.entries()) {
        const image = PNG.sync.read(Buffer.from(url.split(',')[1], 'base64'));
        assert(image.width === size && image.height === size && image.alpha);
        let opaque = 0;
        for (let p = 0; p < size * size; p++) {
          const alpha = image.data[p * 4 + 3];
          if (alpha === 255) opaque++;
          if (p % size === 0 || p % size === size - 1 || p < size || p >= (size - 1) * size) {
            assert(alpha < 8, key + ' touches edge at frame ' + i);
          }
        }
        assert(opaque > size * size / 10, key + ' is empty');
        // Keep every alpha byte and exact flat colors. Suppress subpixel
        // texture noise before lossless compression of the other finishes.
        if (material !== 'flat') {
          for (let p = 0; p < image.data.length; p++) {
            if (p % 4 !== 3) image.data[p] = 5 * Math.round(image.data[p] / 5);
          }
        }
        const png = [-1, 0, 1, 2, 3, 4]
          .map(filterType => PNG.sync.write(image, { deflateLevel: 9, deflateStrategy: 0, filterType }))
          .reduce((a, b) => a.length <= b.length ? a : b);
        const at = base + 36 + i * 8;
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
assert.equal(chunks.length - 4, count * frames);
console.log(count, 'presets x', frames, 'frames,', offset, 'bytes');
writeFileSync(new URL('posters.pack', assets), Buffer.concat(chunks));
