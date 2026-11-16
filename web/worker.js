// The darkroom's back room: a Web Worker that owns the wasm engine,
// so that no render ever blocks the page.
//
// Calls are answered one at a time, in the order they arrive:
// `{ id, method, args }` in, `{ id, value }` or `{ id, error }` out.
// `engine.js` is the other side.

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

  /** A preset's recipe. */
  preset: (id) => JSON.parse(engine.preset(id)),

  /** A recipe as the TOML the command line reads. */
  toml: (recipe) => engine.recipe_toml(JSON.stringify(recipe)),

  /** A recipe from that TOML, every field written out. */
  fromToml: (text) => JSON.parse(engine.recipe_json(text)),

  /** Develop the built-in test chart from now on. */
  showChart: (width) => scene(engine.show_chart(width)),

  /** Develop an image file from now on. */
  showFile: (bytes, space) =>
    scene(engine.show_file(new Uint8Array(bytes), space)),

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

  return [vendor, architecture, description].filter(Boolean).join(" ");
}

/** A wasm `Scene` as a plain object. */
function scene(raw) {
  const plain = { width: raw.width, height: raw.height, space: raw.space };
  raw.free();

  return plain;
}

/** A wasm `Frame` as a plain object; `data` is an `ArrayBuffer`. */
function frame(raw) {
  return {
    width: raw.width,
    height: raw.height,
    pixelUm: raw.pixel_um,
    planMs: raw.plan_ms,
    renderMs: raw.render_ms,
    steps: raw.steps,
    // Last: taking the bytes spends the frame
    data: raw.data().buffer,
  };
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
    postMessage({ id, error: error?.message ?? String(error) });
  }
}

onmessage = ({ data }) => {
  queue = queue.then(() => answer(data));
};
