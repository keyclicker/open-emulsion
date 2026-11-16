# open-emulsion

Physically based film emulation: scene light → negative → print or
scan → display. Rust + wgpu. Built on published measurements
(Kodak and Fuji datasheets, CIE/ISO/SMPTE standards), not on looks
tuned by eye.

## Layout

| Path                   | What                                         |
| ---------------------- | -------------------------------------------- |
| `crates/emulsion-core` | data model, spectral math, CPU reference     |
| `crates/emulsion-gpu`  | wgpu pipeline (WGSL), must match the CPU ref |
| `crates/emulsion-cli`  | `emulsion` binary                            |
| `crates/emulsion-web`  | wasm module: the engine behind the page      |
| `web/`                 | the page (plain JS) and its `build.sh`       |
| `data/`                | measurements; schema in `data/README.md`     |
| `tools/digitize/`      | datasheet → CSV (Python, run with `uv`)      |
| `tools/reference/`     | standards → `data/reference`                 |
| `tools/model/`         | the rules that write `model.toml`            |
| `tools/figures/`       | figures of the research notes                |
| `docs/papers/`         | research notes (Markdown)                    |

## Where things are decided

- A stock's numbers: its datasheet, transcribed in `stock.toml` and
  the CSVs next to it.
- What the datasheet does not say: `tools/model/generate.py`, one
  rule per gap, written out as `model.toml`.
- What the pipeline computes: `emulsion_core::plan` (a recipe
  resolved into tables) and `emulsion_core::render` (the tables
  executed). The GPU mirrors `render` and nothing else.
- What the page shows: nothing of its own. `web/` calls
  `emulsion-web`, which calls `plan` and a renderer; no pipeline logic
  in JavaScript. A control's label and hint follow the field's docs in
  `recipe.rs` (`web/fields.js`).
- Why: `docs/papers`.

## Rules

- Data is measured or it is labeled. Never invent a curve, a number
  or a citation. A value that is an assumption, a fit or a model says
  so where it is defined (`kind = "model"`, a comment, a paper).
- Every dataset names its primary source (publication, URL, date,
  sha256 of the file it came from).
- Do not copy data or code from GPL projects (e.g. `agx-emulsion`).
  Reading them for ideas and cross-checking numbers is fine.
- Source documents (datasheets, standards) are not committed: they
  live in `.sources/`. Scratch (QA overlays, check runs, experiment
  tables, test images, notes) goes to `.scratch/`. Both are
  git-ignored, in the repository root: not `~/tmp`, not `/tmp`.
- `.scratch/README.md`, where a checkout has one, maps the scratch
  and lists the open threads. Read it first; keep it current.
- Work lands on `main`. No PRs here.
- The CPU reference in `emulsion-core` is the specification. The GPU
  path is tested against it: change `render.rs`, then the shader,
  then run `cargo test -p emulsion-gpu`.
- `emulsion-gpu` is async for the browser's sake; native code calls
  `blocking::Renderer`. After a change to `emulsion-web` or `web/`,
  run `web/build.sh` (README, "In the browser") and look at the page:
  `web/dist` is not committed.
- After a change to `data/` or the model, rerun the experiments and
  the figures (`docs/papers/README.md`): the notes quote them.
