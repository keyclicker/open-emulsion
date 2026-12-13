# open-emulsion

Film emulation computed from the manufacturers' own measurements.

A photograph on film is two photographs: a negative, then a print (or
a scan) of it. open-emulsion follows the light through both,
wavelength by wavelength, using the curves Kodak and Fuji publish in
their datasheets. Rust, with the pipeline on the GPU (wgpu).

![The test chart through six looks](docs/looks.jpg)

## Use

```sh
cargo build --release

# A look by name
emulsion render in.exr -o out.png --preset portra_400_endura

# Any film on any print stock, with overrides
emulsion render in.tif -o out.png \
    --film kodak_vision3_250d_5207 --print kodak_vision_2383 \
    --exposure +0.5 --set film.format=super16 --set print.balance=[0,0,-3]

emulsion list presets     # 28 looks
emulsion list stocks      # 46 films, print films and papers
emulsion show portra_400_endura > mine.toml   # edit, then --recipe mine.toml
emulsion chart -o chart.exr                   # the test chart above
```

**Feed it scene-linear images**: linear EXR or TIFF from a raw
developer with no tone curve (`--input-space linear-prophoto`,
`linear-rec2020`, `acescg`, ...). Film is the tone curve. A JPEG
already has a camera's curve baked in; it works, with contrast
stacked on contrast.

It renders on the GPU and falls back to the CPU (`--cpu` forces it).
24 megapixels take about half a second on an integrated Radeon.

## In the browser

The same pipeline compiled to WebAssembly, behind one page: pick a
look, tweak it, drop an image, see the film render.

```sh
web/build.sh              # → web/dist, a static directory
web/build.sh ~/some/www   # ... and a copy where a server looks
```

Serve `web/dist` with any static server; it fetches nothing else. It
renders through WebGPU where the browser has it and on the CPU
reference where it does not (one thread: slower, the same pixels).
`?cpu` in the URL forces the CPU. Either way a download matches the
command line's PNG to one 16-bit step.

The build needs a Rust toolchain with the `wasm32-unknown-unknown`
target, and `wasm-bindgen`'s CLI in the version `Cargo.lock` pins
(fetched with nix if it is not on `PATH`). A distro's toolchain may
need naming: `CARGO=cargo-1.97 WASM_LD=wasm-ld-22 web/build.sh`.

Chromium on Linux keeps WebGPU behind
`--enable-unsafe-webgpu --enable-features=Vulkan`.

On a tablet the panels share a dock beside or under the picture, and
fingers get targets their size. Pinch to zoom, drag to pan, double
tap for 1:1, hold to see the scene; sliders move by as much as the
finger does. A finished PNG goes to the share sheet. To spare a
tablet's memory, an image over 12 megapixels (6 on the CPU) is
averaged in whole blocks until it fits, and the page says so:
`?megapixels=` in the URL sets the limit, 0 lifts it. Images the
engine does not decode itself (HEIC, WebP, AVIF) are decoded by the
browser, in 8 bits. Added to a home screen, the page is a full-screen
app.

## What a look is made of

| Recipe field            | What it does                                              |
| ----------------------- | --------------------------------------------------------- |
| `film.stock`            | the camera negative                                       |
| `film.format`           | frame size: sets grain, sharpness and halation scale      |
| `film.exposure`         | stops over or under a metered exposure                    |
| `film.light`, `filter`  | scene light vs the film's balance; Wratten filters        |
| `film.grain`, `halation`, `scatter`, `adjacency`, `interimage` | 0 = off, 1 = as measured |
| `film.grain_size`       | width of the grain's dye clouds, 1 = as modelled          |
| `film.antihalation`     | `none` strips the backing: halos around every light       |
| `transfer.kind`         | `optical` printer, or `scan`                              |
| `transfer.scanner`      | `status_m`, `apd`, `arriscan`, `scanity`, `camera:...`    |
| `transfer.lens`         | scanner or enlarger lens: `auto`, `none`, or its MTF50    |
| `print.stock`           | print film, paper, or `none` (invert the scan)            |
| `print.exposure`, `balance` | printer lights: density and colour of the print       |
| `view.light`, `flare`   | projector lamp or D50; stray light sets the black         |

Every field has a default that means "as the data says".
`crates/emulsion-core/src/recipe.rs` documents them all.

## How it works

1. **Spectrum.** Each pixel's RGB becomes a smooth reflectance, lit
   by the light the film is balanced for.
2. **Exposure.** The three layers integrate that light with their
   published spectral sensitivities. Scatter and halation blur it.
3. **Development.** Published density curves, unmixed into amounts of
   each dye. Development inhibitors sharpen edges and lift saturated
   colours, at the strength the published MTF implies. Grain follows
   the published granularity, in dye clouds a few µm wide.
4. **Print or scan.** The print stock's sensitivities (or a scanner's
   bands) look through the negative's dye spectra. This is where the
   orange mask does its job. The lens of the scanner or enlarger
   softens picture and grain.
5. **Viewing.** The print's dyes under a xenon lamp or D50, seen by
   the CIE observer.

The reasoning, the assumptions and the checks are in
[`docs/papers`](docs/papers/README.md).

## How right is it

Checked against numbers the model was not built from:

- A visual neutral of density 1.0 on Kodak 2383 comes out at Status A
  1.07 / 1.06 / 1.06. Kodak's lab aim is 1.09 / 1.06 / 1.03.
- Status M to Academy Printing Density, red and blue, within 0.01 of
  the Academy's published coefficients for Vision3 500T and 250D.
  Green is 0.05 high.
- GPU and CPU agree to 1e-5.

What it does not know: anything a datasheet doesn't say. Those gaps
are filled by stated rules (`data/stocks/*/model.toml`), not by eye.
See [`docs/papers/02-datasheets.md`](docs/papers/02-datasheets.md).

## Layout

| Path                   | What                                           |
| ---------------------- | ---------------------------------------------- |
| `crates/emulsion-core` | data model, spectral math, CPU reference       |
| `crates/emulsion-gpu`  | the same pipeline in WGSL, tested against it   |
| `crates/emulsion-cli`  | the `emulsion` binary                          |
| `crates/emulsion-web`  | the pipeline as WebAssembly, for the page      |
| `web/`                 | the page, and `build.sh` that builds it        |
| `data/`                | digitized datasheets, standards, presets       |
| `tools/`               | datasheet digitizer, model rules, figures      |
| `docs/papers/`         | research notes                                 |

## Data and credit

Curves are read from Kodak and Fujifilm datasheets; each
`data/stocks/<id>/stock.toml` names its publication, URL and
checksum. Standard tables come from CIE (CC BY-SA 4.0), ISO 5-3, ISO
7589 and SMPTE ST 2065-2; `data/reference/index.toml` lists every
source. Kodak, Fujifilm and their product names are trademarks of
their owners; this project is not affiliated with them.

## License

The code is licensed under the [GNU AGPL v3](LICENSE) only
(`AGPL-3.0-only`). Datasheet values and standard tables in `data/`
keep the terms of their sources, listed above.
