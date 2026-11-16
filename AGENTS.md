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
| `data/`                | measurements; schema in `data/README.md`     |
| `tools/digitize/`      | datasheet → CSV (Python, run with `uv`)      |
| `docs/papers/`         | research reports (Markdown)                  |

## Rules

- Data is measured or it is labeled. Never invent a curve, a number
  or a citation. A value that is an assumption, a fit or a model says
  so where it is defined (`kind = "model"`, a comment, a paper).
- Every dataset names its primary source (publication, URL, date,
  sha256 of the file it came from).
- Do not copy data or code from GPL projects (e.g. `agx-emulsion`).
  Reading them for ideas and cross-checking numbers is fine.
- Source PDFs are not committed: they live in
  `~/tmp/open-emulsion/sources/`. Scratch goes to `~/tmp/open-emulsion/`.
- Work lands on `main`. No PRs here.
- The CPU reference in `emulsion-core` is the specification. The GPU
  path is tested against it.
