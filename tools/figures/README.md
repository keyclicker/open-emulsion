# figures

Draws the figures of `docs/papers` from the numerical experiments.
Two commands regenerate everything, from the repository root:

```sh
cargo run -p emulsion-core --example experiments
(cd tools/figures && uv run python plot.py)
```

1. `crates/emulsion-core/examples/experiments.rs` runs every
   experiment (one function each) on the data compiled into the
   crate and writes plain CSV tables to `.scratch/experiments/`
   (git-ignored).
2. `plot.py` reads those tables and writes
   `docs/papers/figures/*.png`, one function per figure.

- `OE_SCRATCH` moves `.scratch` for both. A directory
  given as argument wins: `... --example experiments -- <dir>`,
  `plot.py <dir>`.
- The tables are scratch and not committed; the figures are. Rerun
  both commands after a change to `data/` or to the core: a figure
  is only as current as the tables it was drawn from.
- `plot.py` prints the size of every PNG and flags one over 150 kB
  or wider than 1600 px.

## Figures

| File                        | Shows                                       | Tables       |
| --------------------------- | ------------------------------------------- | ------------ |
| `stock_<id>.png`            | a stock as loaded: sensitivities, dyes, curves, MTF | `a_*`, `d_mtf_*` |
| `unmixing_5219.png`         | published dyes summed over D-min against the midscale neutral | `b_spectra` |
| `upsampling_error.png`      | exposure error per ColorChecker patch and record | `c_patches` |
| `upsampling_spectra.png`    | measured against upsampled reflectance, three patches | `c_spectra` |
| `upsampling_brightness.png` | exposure error against the upsampler's brightness | `c_brightness` |
| `upsampling_grid.png`       | which chromaticities the upsampler solves   | `c_grid`, `c_locus`, `c_cells` |
| `mtf_fits.png`              | published MTF and fitted model, six stocks  | `d_mtf_*`    |
| `tone_curves.png`           | tone curves of eight looks                  | `f_tone`     |
| `colorchecker_looks.png`    | ColorChecker, scene against render, four looks | `f_colorchecker` |
| `scanner_weights.png`       | scanner channels over a negative's dyes     | `g_weights`, `a_dyes` |
| `scanner_purity.png`        | dye separation of each scanner              | `g_purity`   |
| `halation_profile.png`      | radial profile of the halo, by base         | `h_halation*` |
| `grain_sigma.png`           | granularity against dye amount              | `h_grain_sigma` |
| `grain_fields.png`          | rendered flat gray, finest and coarsest stock | `h_grain_field` |
| `grain_selwyn.png`          | rendered noise against averaging area       | `h_grain_selwyn`, `h_grain_aperture` |
| `grain_spectrum.png`        | noise power spectrum: model, render, scanned | `h_grain_spectrum` |
| `edge_profile.png`          | a step edge with and without adjacency      | `h_edge`     |
| `mtf_loop.png`              | published, fitted and rendered MTF          | `h_mtf_rendered` |

## Style

One palette for all figures, set at the top of `plot.py`: red, green,
blue for the r, g, b records; cyan, magenta, yellow for the dyes;
eight fixed hues for anything else. One font size, thin lines, white
background, no titles: captions live in the papers. Panels carry a
letter for the caption to refer to.
