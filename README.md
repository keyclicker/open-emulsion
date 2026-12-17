<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)"
            srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="open-emulsion" width="420">
  </picture>
</p>

<p align="center">
  Trace the light through a film negative and onto a print.
</p>

<p align="center">
  <a href="#installation">
    <img src="docs/images/badge-rust.svg" alt="Rust"></a>
  <a href="#in-the-browser">
    <img src="docs/images/badge-wgpu.svg" alt="wgpu"></a>
  <a href="#license">
    <img src="docs/images/badge-license.svg" alt="AGPL-3.0"></a>
</p>

<p align="center">
  <a href="#installation">Install</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#in-the-browser">Browser</a> ·
  <a href="#the-model">Model</a>
</p>

The same negative can look quite different on two photographic papers.
open-emulsion lets you change the film, the print stock or the scanner
and see what each step contributes to the final image.

The model starts with spectral measurements published by Kodak and
Fujifilm. It runs on the GPU through wgpu, with a CPU implementation
for machines without a suitable adapter.

![A test chart rendered with six film looks](docs/looks.jpg)

<p align="center">
  <em>One test chart, six looks. Compare the grays and saturated colors.</em>
</p>

## Installation

Use Rust 1.93 or newer. Install the command-line tool from the checkout.

```sh
git clone https://github.com/keyclicker/open-emulsion.git
cd open-emulsion
cargo install --locked --path crates/emulsion-cli
```

## Quick start

Generate a scene-linear chart, then compare a print on Endura paper
with a scan of the same film stock.

```sh
emulsion chart -o chart.exr
emulsion render chart.exr -o print.png --preset portra_400_endura
emulsion render chart.exr -o scan.png --preset portra_400_scan
```

For your own images, start with a scene-linear EXR or TIFF. A JPEG
already has a tone curve, so applying a second one can exaggerate
contrast.

Use `emulsion list presets` to browse the looks. To tweak one, run
`emulsion show portra_400_endura > look.toml`, edit the file and use
`emulsion render chart.exr -o custom.png --recipe look.toml`.

The [rendering guide](docs/guide.md) covers input color spaces,
[recipe fields](docs/guide.md#recipe-fields) and custom film and
paper combinations.

## In the browser

Add the `wasm32-unknown-unknown` Rust target and install the
`wasm-bindgen` CLI version pinned in `Cargo.lock`. The build script
can also fetch the CLI through Nix.

```sh
web/build.sh
python3 -m http.server --bind localhost --directory web/dist
```

Open `http://localhost:8000`, drop in a photo and select a look.
The browser uses WebGPU when available and falls back to the CPU.

See [browser options](docs/guide.md#in-the-browser) for touch
controls, tablet memory limits and the CPU fallback.

## The model

The [research notes][papers] follow each stage from exposure to viewing.
Note 5 compares the model with independent lab measurements. Where
datasheets leave gaps, each stock's `model.toml` records the assumptions.
See the [validation results](docs/guide.md#validation-and-limitations).

## License

The code uses [AGPL-3.0-only][license]. Data retains its original terms.
Each stock cites its Kodak or Fujifilm publication. The [source index][data]
covers CIE (CC BY-SA 4.0), ISO 5-3, ISO 7589 and SMPTE ST 2065-2.

Kodak, Fujifilm and their product names are trademarks of their owners.
This project is independent of both companies.

[papers]: docs/papers/README.md
[license]: LICENSE
[data]: data/reference/index.toml
