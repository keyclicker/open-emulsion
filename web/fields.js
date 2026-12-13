// The recipe, field by field, as the page lays it out.
//
// Labels and hints follow the field docs in
// `crates/emulsion-core/src/recipe.rs`, which is where a field's
// meaning is decided. Defaults are not repeated here: the engine
// sends them (`catalog.defaults`).
//
// A field is `{ path, label, hint, kind, ... }`:
//
// - `range`: a slider; `min`, `max`, `step`, and `show` to print it
// - `number`: a whole number
// - `stock`: a stock of one of `kinds`; `none` adds that choice
// - `format`: a frame format
// - `select`, `choice`: one of `options`, as a menu or as buttons
// - `text`: one of `suggestions`, or any other, typed in
//
// `more: true` folds a field away under "More"; `used(recipe)` says
// whether the pipeline reads the field in this recipe at all.

// ---------------------------------------------------------------------
// How numbers read
// ---------------------------------------------------------------------

/** Stops or printer points: signed. */
const signed = (digits) => (v) =>
  (v > 0 ? "+" : v < 0 ? "−" : "") + Math.abs(v).toFixed(digits);

/** An amount where 1 is "as measured". */
const amount = (v) => `×${v.toFixed(2)}`;

/** A fraction, in percent. */
const percent = (digits) => (v) => `${(100 * v).toFixed(digits)} %`;

// ---------------------------------------------------------------------
// What a recipe uses
// ---------------------------------------------------------------------

/** There is a print to expose and to look at. */
const printed = (recipe) => recipe.print.stock !== "none";

/** The negative is scanned. */
const scanned = (recipe) => recipe.transfer.kind === "scan";

/** Light sources recipes can name, besides a film's own balance. */
const LIGHTS = ["d50", "d55", "d65", "d:7500", "a", "3200k", "5600k", "e"];

/** Cameras a negative can be scanned with: `data/reference/camera_*`. */
const CAMERAS = [
  "nikon_d850",
  "canon_eos_r5",
  "canon_eos_5d_mark_ii",
  "sony_ilce_7rm4",
  "fujifilm_gfx_100",
];

// ---------------------------------------------------------------------
// The fields
// ---------------------------------------------------------------------

/** The four parts of a recipe and their fields, in page order. */
export const GROUPS = [
  {
    title: "Film",
    about: "the camera negative and its exposure",
    fields: [
      {
        path: "film.stock",
        label: "Stock",
        hint: "The camera film.",
        kind: "stock",
        kinds: ["negative"],
      },
      {
        path: "film.format",
        label: "Format",
        hint:
          "Frame format: sets how many µm a pixel covers, and with " +
          "it grain size, sharpness and halation radius.",
        kind: "format",
      },
      {
        path: "film.exposure",
        label: "Exposure",
        hint:
          "Exposure compensation in stops. 0 puts an 18 % gray where a " +
          "meter would.",
        kind: "range",
        min: -4,
        max: 4,
        step: 0.05,
        show: signed(2),
      },
      {
        path: "film.light",
        label: "Light",
        hint:
          "Scene light: balanced (whatever the film is balanced for) or " +
          "an illuminant, e.g. d55, 3200k. Shooting tungsten film under " +
          "d55 gives the blue cast it gives in life.",
        kind: "text",
        suggestions: ["balanced", ...LIGHTS],
      },
      {
        path: "film.filter",
        label: "Filter",
        hint:
          "Filters on the lens, +-separated: Kodak Wratten numbers (85, " +
          "85b, 80a, 81ef, 2b), colour compensating filters (cc20m), or " +
          "none. Exposure is metered through them. Tungsten film in " +
          "daylight: light d55, filter 85.",
        kind: "text",
        suggestions: ["none", "85", "85b", "80a", "81ef", "2b", "cc20m"],
      },
      {
        path: "film.grain",
        label: "Grain",
        hint: "Grain amount: 0 off, 1 as published.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
      },
      {
        path: "film.grain_size",
        label: "Grain size",
        hint:
          "Size of the dye clouds grain is made of: 1 as modelled, 0 for " +
          "grain with no structure of its own. Wider clouds make softer, " +
          "clumpier grain; a large area reads as published either way.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
      },
      {
        path: "film.halation",
        label: "Halation",
        hint: "Halation amount: 0 off, 1 as modelled for the stock's base.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
      },
      {
        path: "film.antihalation",
        label: "Antihalation",
        hint:
          "Antihalation protection: stock (as the film is made), remjet, " +
          "dye_layer or none. A rem-jet film with its backing removed " +
          "before exposure (none) halates freely.",
        kind: "select",
        options: ["stock", "remjet", "dye_layer", "none"],
      },
      {
        path: "film.scatter",
        label: "Scatter",
        hint: "Light scatter in the emulsion: 0 off, 1 as fitted to the MTF.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
      },
      {
        path: "film.adjacency",
        label: "Adjacency",
        hint:
          "Development adjacency (edge effects): 0 off, 1 as fitted to " +
          "the MTF.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
      },
      {
        path: "film.interimage",
        label: "Interimage",
        hint:
          "Share of the development inhibition that lands in the other " +
          "two layers and raises colour saturation, 0–1. At 2/3 the " +
          "inhibitor spreads evenly over the three records.",
        kind: "range",
        min: 0,
        max: 1,
        step: 0.01,
        show: (v) => v.toFixed(2),
      },
      {
        path: "film.seed",
        label: "Grain seed",
        hint: "Seed of the grain pattern.",
        kind: "number",
        more: true,
      },
    ],
  },

  {
    title: "Transfer",
    about: "how the negative is seen",
    fields: [
      {
        path: "transfer.kind",
        label: "Kind",
        hint:
          "optical: printer light through the negative onto the print " +
          "stock. scan: a scanner measures the negative and the print " +
          "(if any) is exposed digitally, channel by channel.",
        kind: "choice",
        options: ["optical", "scan"],
      },
      {
        path: "transfer.scanner",
        label: "Scanner",
        hint:
          "Scan: the scanner. status_m, apd, arriscan, scanity, or " +
          "camera:<camera>:<backlight>.",
        kind: "text",
        suggestions: [
          "status_m",
          "apd",
          "arriscan",
          "scanity",
          ...CAMERAS.map((camera) => `camera:${camera}:led_b3`),
        ],
        used: scanned,
      },
      {
        path: "transfer.lens",
        label: "Lens",
        hint:
          "The lens between negative and positive, which softens picture " +
          "and grain alike. auto: a film scanner's for a scan, an " +
          "enlarging lens for a print on paper, none for print film, " +
          "which is contact printed. none: a perfect lens. Or the " +
          "frequency on the film it passes at half contrast (MTF50) in " +
          "cycles/mm: 43 is the film scanner.",
        kind: "text",
        suggestions: ["auto", "none", "30", "43", "60", "90"],
      },
      {
        path: "transfer.inversion",
        label: "Inversion",
        hint:
          "Scan without a print: how density becomes a positive. gamma " +
          "divides density over the film base by the film's mid-scale " +
          "gamma, as Cineon-style scanning does: the film's toe and " +
          "shoulder stay in the picture. exact inverts the whole neutral " +
          "curve and returns scene exposure.",
        kind: "choice",
        options: ["gamma", "exact"],
        used: (recipe) => scanned(recipe) && !printed(recipe),
      },
      {
        path: "transfer.light",
        label: "Printer light",
        hint:
          "Optical: the printer's light. printer is the Bell & Howell " +
          "additive lamphouse of SMPTE ST 2065-2, enlarger a 3000 K " +
          "halogen lamp; or any illuminant.",
        kind: "text",
        suggestions: ["printer", "enlarger", ...LIGHTS],
        used: printed,
        more: true,
      },
    ],
  },

  {
    title: "Print",
    about: "the positive: a print film, a paper, or none",
    fields: [
      {
        path: "print.stock",
        label: "Stock",
        hint:
          "A print film or paper, or none: then a scan is inverted to " +
          "scene-linear values instead.",
        kind: "stock",
        kinds: ["print_film", "paper"],
        none: true,
      },
      {
        path: "print.exposure",
        label: "Exposure",
        hint: "Print exposure in stops. Positive prints darker.",
        kind: "range",
        min: -2,
        max: 2,
        step: 0.05,
        show: signed(2),
        used: printed,
      },
      ...["Red", "Green", "Blue"].map((colour, index) => ({
        path: `print.balance.${index}`,
        label: `${colour} light`,
        hint:
          "Colour balance in printer points (0.025 log E each) of red, " +
          "green, blue light. More light of a colour means less of it " +
          "in the print.",
        kind: "range",
        min: -20,
        max: 20,
        step: 0.5,
        show: signed(1),
        used: printed,
      })),
      {
        path: "print.grain",
        label: "Grain",
        hint: "Grain of the print stock itself: 0 off, 1 as published.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
        used: printed,
      },
      {
        path: "print.scatter",
        label: "Scatter",
        hint:
          "Light scatter in the print stock: 0 off, 1 as fitted to its " +
          "MTF.",
        kind: "range",
        min: 0,
        max: 3,
        step: 0.05,
        show: amount,
        used: printed,
        more: true,
      },
      {
        path: "print.reference",
        label: "Reference",
        hint:
          "Scene reflectance that prints to the aim density. Labs time " +
          "on Kodak's LAD patch, a 16 % gray.",
        kind: "range",
        min: 0.04,
        max: 0.5,
        step: 0.01,
        show: percent(0),
        used: printed,
        more: true,
      },
      {
        path: "print.density",
        label: "Aim density",
        hint:
          "Visual density the reference prints to. 0 picks the stock's " +
          "convention: 1.0 for print film (LAD), 0.75 for paper.",
        kind: "range",
        min: 0,
        max: 2,
        step: 0.05,
        show: (v) => (v > 0 ? v.toFixed(2) : "stock"),
        used: printed,
        more: true,
      },
    ],
  },

  {
    title: "View",
    about: "how the positive is looked at",
    fields: [
      {
        path: "view.flare",
        label: "Flare",
        hint:
          "Stray light as a fraction of white. SMPTE 196M allows 0.16 % " +
          "to 0.25 % on a cinema screen; it is what limits film black.",
        kind: "range",
        min: 0,
        max: 0.02,
        step: 0.0002,
        show: percent(2),
        used: printed,
      },
      {
        path: "view.white",
        label: "White",
        hint:
          "What maps to display white: base (clear film or paper white) " +
          "or light (the open gate, the bare illuminant).",
        kind: "choice",
        options: ["base", "light"],
        used: printed,
      },
      {
        path: "view.light",
        label: "Light",
        hint:
          "Viewing light: auto (xenon projection for print film, D50 " +
          "for paper) or an illuminant.",
        kind: "text",
        suggestions: ["auto", "lamp_xenon_kinoton_75p", ...LIGHTS],
        used: printed,
        more: true,
      },
    ],
  },
];

// ---------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------

/** The value at `path` (`a.b.0`) of `recipe`. */
export function read(recipe, path) {
  return path.split(".").reduce((node, key) => node[key], recipe);
}

/** Set the value at `path` (`a.b.0`) of `recipe`. */
export function write(recipe, path, value) {
  const keys = path.split(".");
  const leaf = keys.pop();

  keys.reduce((node, key) => node[key], recipe)[leaf] = value;
}
