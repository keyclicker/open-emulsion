// The darkroom's back room: a Web Worker that owns the wasm engine,
// so that no render ever blocks the page.
//
// Calls are answered one at a time, in the order they arrive:
// `{ id, method, args }` in, `{ id, value }` or `{ id, error }` out.
// An error marked `fatal` is the module's last word: `engine.js`, the
// other side, then replaces this worker.

import init, { Engine } from "./pkg/emulsion_web.js";

/** The wasm module, next to its bindings. */
const WASM = new URL("./pkg/emulsion_web_bg.wasm", import.meta.url);

/** The engine, once `start` has run. */
let engine;

/** What the page may call. */
const methods = {
  /** Load the module and start the engine. */
  async start(forceCpu) {
    const response = await fetch(WASM);
    if (!response.ok) {
      throw new Error(`${WASM.pathname}: HTTP ${response.status}`);
    }

    // As bytes: compiles whatever MIME type the server sends
    await init({ module_or_path: await response.arrayBuffer() });
    engine = await Engine.create(forceCpu);

    return {
      backend: engine.backend(),
      adapter: engine.adapter(),
      gpu: await gpuName(),
      catalog: JSON.parse(engine.catalog()),
    };
  },

  /** A recipe as the TOML the command line reads. */
  toml: (recipe) => engine.recipe_toml(JSON.stringify(recipe)),

  /** A recipe from that TOML, every field written out. */
  fromToml: (text) => JSON.parse(engine.recipe_json(text)),

  /** Develop the built-in test chart from now on. */
  showChart: (width) => scene(engine.show_chart(width)),

  /**
   * Develop an image file from now on, holding at most `budget`
   * pixels of it (0: all). What the engine cannot decode (HEIC,
   * WebP, AVIF), the browser may: `type` is the file's MIME type.
   */
  async showFile(bytes, type, space, budget) {
    try {
      return scene(engine.show_file(new Uint8Array(bytes), space, budget));
    } catch (refusal) {
      if (crashed(refusal)) {
        throw refusal;
      }

      // The engine's reason reads better than the browser's
      const pixels = await browserPixels(bytes, type).catch(() => {
        throw refusal;
      });
      const { width, height, data } = pixels;
      const rgba = new Uint8Array(data.buffer);

      return scene(engine.show_pixels(width, height, rgba, budget));
    }
  },

  /** The scene with no film in between. */
  before: (side) => frame(engine.before(side)),

  /** The scene through a recipe, for the canvas. */
  render: async (recipe, side) =>
    frame(await engine.render(JSON.stringify(recipe), side)),

  /** The scene through a recipe at full size, as a PNG file. */
  exportPng: async (recipe) =>
    frame(await engine.export(JSON.stringify(recipe))),
};

/**
 * What the browser tells of its GPU, e.g. `amd rdna-3`; empty if
 * nothing. For the page's label only: wgpu passes on the adapter's
 * description, which browsers leave blank.
 */
async function gpuName() {
  const adapter = await navigator.gpu?.requestAdapter();
  const { vendor, architecture, description } = adapter?.info ?? {};

  // Safari says "apple" three times over
  const words = [vendor, architecture, description].filter(Boolean);
  return [...new Set(words)].join(" ");
}

/** The most pixels a canvas is asked to hold: every browser can. */
const CANVAS_PIXELS = 4096 * 4096;

/**
 * Decode an image with the browser: 8-bit sRGB pixels, upright. One
 * larger than a canvas may be is scaled to fit by the browser.
 */
async function browserPixels(bytes, type) {
  const bitmap = await createImageBitmap(new Blob([bytes], { type }));
  const fit = Math.sqrt(CANVAS_PIXELS / (bitmap.width * bitmap.height));
  const scale = Math.min(1, fit);

  const width = Math.floor(bitmap.width * scale);
  const height = Math.floor(bitmap.height * scale);
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d", { colorSpace: "srgb" });

  context.drawImage(bitmap, 0, 0, width, height);
  bitmap.close();

  return context.getImageData(0, 0, width, height);
}

/** A wasm `Scene` as a plain object. */
function scene(raw) {
  const plain = {
    width: raw.width,
    height: raw.height,
    fullWidth: raw.full_width,
    fullHeight: raw.full_height,
    space: raw.space,
  };
  raw.free();

  return plain;
}

/**
 * Whether `error` is the wasm module trapping: out of memory, as a
 * rule, or a panic. The module is no use after it.
 */
const crashed = (error) => error instanceof WebAssembly.RuntimeError;

/**
 * A wasm `Frame` as a plain object: `data` is RGBA pixels as an
 * `ArrayBuffer`, or a file as a `Blob`, which the page gets without a
 * copy either way.
 */
function frame(raw) {
  const plain = {
    width: raw.width,
    height: raw.height,
    pixelUm: raw.pixel_um,
    planMs: raw.plan_ms,
    renderMs: raw.render_ms,
    steps: raw.steps,
  };

  // Last: taking the picture spends the frame
  const data = raw.data();
  plain.data = data instanceof Blob ? data : data.buffer;

  return plain;
}

// ---------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------

/** The call being answered, and the ones behind it. */
let queue = Promise.resolve();

/** Answer one call. Buffers travel back without a copy. */
async function answer({ id, method, args }) {
  try {
    const value = await methods[method](...args);
    const buffers = value?.data instanceof ArrayBuffer ? [value.data] : [];

    postMessage({ id, value }, buffers);
  } catch (error) {
    const fatal = crashed(error);
    const message = error?.message ?? String(error);

    postMessage({
      id,
      error: fatal ? `the engine crashed (${message})` : message,
      fatal,
    });
  }
}

onmessage = ({ data }) => {
  queue = queue.then(() => answer(data));
};
