// open-emulsion in the browser: pick a look, tweak it, drop an image,
// see the film render.
//
// The pipeline is the Rust engine compiled to wasm (`worker.js`).
// This file is the page around it: which scene, which recipe, and
// when to develop again.

import { Controls } from "./controls.js";
import { EngineClient } from "./engine.js";
import { Viewer } from "./viewer.js";

/** The look the page opens with. */
const FIRST_LOOK = "vision3_500t_2383";

/** Width of the built-in test chart, pixels: 6 megapixels at 3:2. */
const CHART_WIDTH = 3000;

/** Longer side of a preview by default, per backend, pixels. */
const PREVIEW = { gpu: 1500, cpu: 750 };

/** The preview sizes on offer; 0 is the image's full size. */
const PREVIEW_SIDES = [750, 1000, 1500, 2000, 3000, 0];

/** How long the controls must rest before a render starts, ms. */
const SETTLE_MS = 90;

/** The element with this id. */
const $ = (id) => document.getElementById(id);

/** A count of milliseconds, in words. */
const ms = (value) =>
  value < 1000 ? `${value.toFixed(0)} ms` : `${(value / 1000).toFixed(2)} s`;

/** Hand `blob` to the user as a file called `name`. */
function save(blob, name) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();

  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}

/** The page: one scene, one recipe, and the engine between them. */
class Darkroom {
  /** The wasm engine, in its worker. */
  engine = new EngineClient();

  /** The picture on screen. */
  viewer = new Viewer($("viewport"));

  /** Stocks, looks, formats, defaults: sent by the engine. */
  catalog;

  /** `gpu` or `cpu`. */
  backend;

  /** The recipe's controls. */
  controls;

  /** The recipe being developed, and the preset it started from. */
  recipe;
  look;

  /** The image: `{ name, width, height, space, file }`. */
  scene;

  /** What the last full-size render took: a frame without data. */
  lastExport;

  /** A render is running; the recipe changed under it. */
  #developing = false;
  #stale = false;

  /** The timer that waits for the controls to rest. */
  #timer;

  // -------------------------------------------------------------------
  // Start
  // -------------------------------------------------------------------

  /** Start the engine, fill the page, develop the first picture. */
  async start() {
    const options = new URLSearchParams(location.search);

    const started = await this.engine.call("start", options.has("cpu"));
    this.catalog = started.catalog;
    this.backend = started.backend;
    this.#announce(started);

    this.controls = new Controls(
      $("controls"),
      $("explain"),
      this.catalog,
      (path) => this.#edited(path),
    );
    this.#fillLooks();
    this.#fillMenus(Number(options.get("side") ?? PREVIEW[this.backend]));
    this.#wire();

    await this.sample();
    await this.choose(options.get("look") ?? FIRST_LOOK);
  }

  /** Say what renders. */
  #announce({ backend, adapter, gpu: name }) {
    const gpu = backend === "gpu";

    $("backend").textContent = gpu
      ? `WebGPU · ${name || adapter}`
      : "CPU (wasm)";
    $("backend").title = gpu
      ? "The wgpu pipeline, on this browser's WebGPU"
      : `The CPU reference, on one thread. No GPU: ${adapter}`;
    $("backend").dataset.backend = backend;
  }

  /** List the presets. */
  #fillLooks() {
    for (const { id, name, description } of this.catalog.presets) {
      const item = document.createElement("li");
      const button = document.createElement("button");
      const title = document.createElement("strong");
      const about = document.createElement("span");

      title.textContent = name;
      about.textContent = description;
      button.type = "button";
      button.dataset.look = id;
      button.append(title, about);
      button.addEventListener("click", () => this.choose(id));

      item.append(button);
      $("looks").append(item);
    }
  }

  /** Fill the input-space and preview-size menus. */
  #fillMenus(side) {
    const option = (value, textContent) =>
      Object.assign(document.createElement("option"), { value, textContent });
    const group = (label, spaces) => {
      const node = document.createElement("optgroup");
      node.label = label;
      node.append(...spaces.map(({ name }) => option(name, name)));

      return node;
    };

    const { spaces } = this.catalog;
    $("space").append(
      option("", "Input: auto"),
      group("Scene-linear", spaces.filter((space) => space.linear)),
      group("With a tone curve", spaces.filter((space) => !space.linear)),
    );

    const sides = [...new Set([...PREVIEW_SIDES, side])].sort((a, b) => {
      // Full size last
      return (a || Infinity) - (b || Infinity);
    });
    $("side").append(
      ...sides.map((px) => option(px, px ? `${px} px` : "full size")),
    );
    $("side").value = side;
  }

  /** Connect the page's buttons, menus, keys and drops. */
  #wire() {
    $("open").addEventListener("click", () => $("file").click());
    $("file").addEventListener("change", async () => {
      await this.open($("file").files[0]);

      // Picking the same file again must count as a change
      $("file").value = "";
    });
    $("sample").addEventListener("click", () => this.sample());

    $("space").addEventListener("change", () => this.#reload());
    $("side").addEventListener("change", () => {
      this.#guarded(() => this.#resized());
    });

    $("zoom").addEventListener("click", () => this.#toggle("actual", "zoom"));
    $("compare").addEventListener("click", () => {
      this.#toggle("comparing", "compare");
    });
    $("download").addEventListener("click", () => this.download());

    $("copy-recipe").addEventListener("click", () => {
      navigator.clipboard.writeText($("recipe").textContent);
    });
    $("save-recipe").addEventListener("click", () => {
      const text = new Blob([$("recipe").textContent], { type: "text/plain" });
      save(text, `${this.look ?? "look"}.toml`);
    });

    // Keys, unless something is being typed
    document.addEventListener("keydown", (event) => {
      const typing = event.target.matches("input, select, textarea");
      if (typing || event.ctrlKey || event.metaKey || event.altKey) {
        return;
      }

      const button = { c: "compare", z: "zoom" }[event.key.toLowerCase()];
      if (button) {
        $(button).click();
      }
    });

    // Drops anywhere on the page
    const stage = $("stage");
    document.addEventListener("dragover", (event) => {
      event.preventDefault();
      stage.classList.add("dropping");
    });
    document.addEventListener("dragleave", (event) => {
      if (!event.relatedTarget) {
        stage.classList.remove("dropping");
      }
    });
    document.addEventListener("drop", (event) => {
      event.preventDefault();
      stage.classList.remove("dropping");

      const [file] = event.dataTransfer.files;
      if (file) {
        this.open(file);
      }
    });
  }

  /** Flip a switch of the viewer and the button that shows it. */
  #toggle(property, button) {
    this.viewer[property] = !this.viewer[property];
    $(button).classList.toggle("on", this.viewer[property]);
  }

  // -------------------------------------------------------------------
  // The recipe
  // -------------------------------------------------------------------

  /** Start over from a preset. */
  async choose(id) {
    await this.#guarded(async () => {
      this.recipe = await this.engine.call("preset", id);
      this.look = id;
      this.#adopt();
    });
  }

  /** Show a recipe that came whole: a preset, a file. */
  #adopt() {
    for (const button of $("looks").querySelectorAll("button")) {
      const chosen = button.dataset.look === this.look;

      button.classList.toggle("on", chosen);
      if (chosen) {
        button.scrollIntoView({ block: "nearest" });
      }
    }

    this.controls.show(this.recipe);
    this.#schedule(0);
  }

  /** A control changed the recipe. */
  #edited(path) {
    // Another film or print is another look, not the preset's
    if (path.endsWith(".stock")) {
      const { film, print } = this.recipe;

      this.recipe.name = `${film.stock} → ${print.stock}`;
      this.recipe.description = "";
    }

    this.#schedule(SETTLE_MS);
  }

  // -------------------------------------------------------------------
  // The scene
  // -------------------------------------------------------------------

  /** Develop the engine's own test chart. */
  async sample() {
    await this.#busy("Drawing the test chart…", async () => {
      const scene = await this.engine.call("showChart", CHART_WIDTH);
      await this.#show({ ...scene, name: "chart", file: null });
    });
  }

  /** Develop an image file, or load a recipe from a `.toml` one. */
  async open(file) {
    if (!file) {
      return;
    }

    if (file.name.endsWith(".toml")) {
      await this.#guarded(async () => {
        this.recipe = await this.engine.call("fromToml", await file.text());
        this.look = null;
        this.#adopt();
      });
      return;
    }

    await this.#busy(`Reading ${file.name}…`, async () => {
      const bytes = await file.arrayBuffer();
      const scene = await this.engine.call("showFile", bytes, $("space").value);
      const name = file.name.replace(/\.[^.]+$/, "");

      await this.#show({ ...scene, name, file });
    });
  }

  /** Read the scene's file again: its colour space was changed. */
  async #reload() {
    await this.open(this.scene?.file);
  }

  /** A new scene is in the engine: show it and develop it. */
  async #show(scene) {
    this.scene = scene;

    // The chart is drawn in one space; a file is in the one chosen
    $("space").disabled = scene.file === null;
    $("space").title = `Colour space of the image: ${scene.space}`;

    await this.#resized();
  }

  /** The preview's size changed, with the scene or by the menu. */
  async #resized() {
    const before = await this.engine.call("before", this.#side());
    this.viewer.showBefore(before);

    this.#schedule(0);
  }

  /** Longer side of the preview, pixels; 0 is full size. */
  #side() {
    return Number($("side").value);
  }

  // -------------------------------------------------------------------
  // Developing
  // -------------------------------------------------------------------

  /** Develop once the controls have rested for `delay` ms. */
  #schedule(delay) {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.#develop(), delay);
  }

  /**
   * Develop the scene through the recipe as it is now, and again if
   * it changed meanwhile: renders never queue up behind a slider.
   */
  async #develop() {
    if (!this.recipe || !this.scene) {
      return;
    }
    if (this.#developing) {
      this.#stale = true;
      return;
    }

    this.#developing = true;
    document.body.classList.add("developing");

    do {
      this.#stale = false;
      await this.#guarded(() => this.#render());
    } while (this.#stale);

    this.#developing = false;
    document.body.classList.remove("developing");
  }

  /** One render of the preview, and everything that describes it. */
  async #render() {
    const recipe = structuredClone(this.recipe);

    $("recipe").textContent = await this.engine.call("toml", recipe);
    this.#edges(recipe);

    const frame = await this.engine.call("render", recipe, this.#side());
    this.viewer.showAfter(frame);
    $("veil").hidden = true;

    $("timing").textContent =
      `plan ${ms(frame.planMs)} · render ${ms(frame.renderMs)}`;
    $("timing").title = `${frame.steps} ms`;
    $("scale").textContent =
      `${frame.pixelUm.toFixed(1)} µm/px · ` +
      `${frame.width} × ${frame.height}`;
  }

  /** Print the film's edges: what is loaded, and what of. */
  #edges(recipe) {
    const name = (id) =>
      this.catalog.stocks.find((stock) => stock.id === id)?.name ?? id;
    const { film, transfer, print } = recipe;
    const positive =
      print.stock === "none" ? "no print" : `print ${name(print.stock)}`;

    $("edge-top").textContent =
      `${name(film.stock)} ▸ ${film.format} ▸ ` +
      `${transfer.kind} ▸ ${positive}`;

    const { name: scene, width, height, space } = this.scene;
    $("edge-bottom").textContent =
      `${scene} ▸ ${width} × ${height} ▸ ${space}`;
  }

  /** Render at full size and save the PNG. */
  async download() {
    const recipe = structuredClone(this.recipe);

    await this.#busy("Developing at full size…", async () => {
      const { data, ...took } = await this.engine.call("exportPng", recipe);
      const name = `${this.scene.name}-${this.look ?? "look"}.png`;
      save(new Blob([data], { type: "image/png" }), name);

      this.lastExport = took;
      $("edge-bottom").textContent =
        `${name} ▸ ${took.width} × ${took.height} ▸ ` +
        `${took.pixelUm.toFixed(1)} µm/px ▸ ` +
        `plan ${ms(took.planMs)} ▸ render ${ms(took.renderMs)}`;
    });
  }

  // -------------------------------------------------------------------
  // Feedback
  // -------------------------------------------------------------------

  /** Run `work`; what it throws goes on the page, not in the void. */
  async #guarded(work) {
    try {
      await work();
      $("error").hidden = true;
    } catch (error) {
      $("error").textContent = error.message;
      $("error").hidden = false;
    }
  }

  /** Run slow `work` under a veil that says what is going on. */
  async #busy(message, work) {
    $("veil").textContent = message;
    $("veil").hidden = false;
    document.body.classList.add("busy");

    await this.#guarded(work);

    document.body.classList.remove("busy");
    $("veil").hidden = !$("picture").hidden;
  }
}

const darkroom = new Darkroom();

// For the console: `darkroom.recipe`, `darkroom.engine.call(...)`
window.darkroom = darkroom;

darkroom.start().catch((error) => {
  $("veil").textContent = `The engine did not start: ${error.message}`;
  $("veil").classList.add("failed");
});
