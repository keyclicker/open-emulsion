# Data

Measurements the model runs on. Everything here comes from a primary
source (manufacturer datasheet, CIE/ISO/SMPTE standard, published
measurement) named next to the data.

```
data/
  stocks/<id>/        one film or paper
    stock.toml        metadata, scalars, provenance: the datasheet
    model.toml        modelling choices: not the datasheet (optional)
    sensitivity.csv   spectral sensitivity
    dye_density.csv   spectral dye density
    curves.csv        characteristic (H&D) curves
    mtf.csv           modulation transfer        (optional)
    granularity.csv   rms granularity curves     (optional)
    granularity_density.csv   density curves drawn with them (optional)
  reference/          standards, illuminants, filters, devices
    index.toml        one [[dataset]] per CSV
    *.csv
  presets/*.toml      looks: stock + print/scan + settings
```

`<id>` is `maker_name_speed`, snake case: `kodak_portra_400`,
`kodak_vision3_500t_5219`, `kodak_vision_2383`, `fuji_pro_400h`,
`fuji_eterna_cp_3513di`, `fuji_crystal_archive_dpii`.

## CSV

- UTF-8, one header row, `,` separator, `.` decimal, no quotes.
- First column is the abscissa, on a uniform grid:
  - `wavelength_nm`: step 2 nm (digitized curves), native step for
    standards. Integer values.
  - `log_exposure`: step 0.02 (log10).
  - `cycles_per_mm`: log-uniform, 20 points per decade.
- An empty cell means "not plotted there". Never extrapolate, never
  fill gaps.
- 4 decimals for digitized curves. Standard tables keep the digits
  they are published with (rounding would zero the tails of the
  colour-matching functions).
- Values are as published. No normalization, no smoothing, no
  re-scaling: the loader does that, the files stay comparable with
  the datasheet.

### Stock files

| File              | Columns                                              | Values                    |
| ----------------- | ---------------------------------------------------- | ------------------------- |
| `sensitivity.csv` | `wavelength_nm,r,g,b`                                | log10 sensitivity         |
| `dye_density.csv` | `wavelength_nm,cyan,magenta,yellow,dmin,midscale`    | spectral diffuse density  |
| `curves.csv`      | `log_exposure,r,g,b`                                 | density                   |
| `mtf.csv`         | `cycles_per_mm,r,g,b` or `cycles_per_mm,all`         | response, percent         |
| `granularity.csv` | `log_exposure,r,g,b`                                 | rms granularity (σ_D·1000) |

`r,g,b` always mean the red-, green- and blue-sensitive records
(cyan, magenta, yellow dye). A column the datasheet doesn't plot is
left out (`dmin`, `midscale`).

- A gap inside a sensitivity column is a curve leaving the plot and
  coming back (a UV branch): the loader reads each run as its own
  branch and lets it fall away past its ends.
- `granularity_density.csv` (`log_exposure,r,g,b`) holds the density
  curves cine sheets draw in the granularity figure. That figure has
  its own relative exposure axis; these curves tie it to density.
- Curves drawn apart "to avoid overlapping" (Fuji print films) stay
  as drawn; `[curves].plotted_offset = { r, g, b }` says by how much.
- `[mtf].kind = "ctf"` marks a square-wave response (Fuji's
  motion-picture sheets); without it the curve is a sine-wave MTF.
- Extra columns and files a sheet happens to offer are kept and
  ignored by the loader: Fuji's fourth-layer sensitivity (`c4`),
  Portra 800's pushed curves (`curves_push1.csv`).
- A folder is used by the pipeline once it has `stock.toml`,
  `curves.csv`, `sensitivity.csv` and `dye_density.csv`.

## `stock.toml`

```toml
id = "kodak_portra_400"
name = "Kodak Professional Portra 400"
manufacturer = "kodak"        # kodak | fuji
kind = "negative"             # negative | print_film | paper
process = "C-41"              # C-41 | ECN-2 | ECP-2E | RA-4
balance = "daylight"          # daylight | tungsten (camera films)
speed = 400                   # ISO / EI (camera films)

[base]
material = "acetate"          # acetate | polyester | rc_paper
thickness_um = 130
antihalation = "dye_layer"    # dye_layer | remjet | none

[source]
publication = "E-4050"
title = "KODAK PROFESSIONAL PORTRA 400 Film"
date = "2016-02"
url = "https://..."
sha256 = "..."                # of the PDF
retrieved = "2026-11-16"

[sensitivity]
definition = "reciprocal of exposure (erg/cm^2) to produce density 1.0 above D-min"
figure = "p. 4, Spectral-Sensitivity Curves"
digitized = "vector"          # vector | raster

[dye_density]
normalization = "dyes normalized to form a visual neutral density of 1.0 ..."
figure = "p. 4, Spectral-Dye-Density Curves"
digitized = "vector"

[curves]
densitometry = "status_m"     # status_m | status_a
exposure = "daylight 5500 K, 1/100 s"
axis = "lux_seconds"          # lux_seconds | relative
gray_log_exposure = -1.6      # only if the datasheet marks the
                              # 18 % gray normal exposure point
log_h_ref = -1.44             # Kodak's "Log H Ref", as printed
figure = "p. 4, Characteristic Curves"
digitized = "vector"

[mtf]
figure = "p. 4, Modulation-Transfer Curves"
digitized = "vector"

[granularity]
rms = 4.0                     # diffuse rms granularity ×1000, 48 µm
                              # aperture, as published
print_grain_index = [ { format = "135", print = "4x6 in", pgi = 37 } ]
definition = "..."            # measurement conditions, as published
```

- Every per-curve table carries `figure` and `digitized`, plus `notes`
  for anything a reader of the CSV must know (clipped axis, merged
  curves, low source resolution). A curve read from another revision
  than `[source]` names it: `source = { publication, date, url,
  sha256 }`.
- What else a sheet states is transcribed in tables of its own:
  `[normal_exposure]` (Kodak's gray-card densities), `[lad]`,
  `[printing]`, `[exposure]`.
- Leave out what the datasheet doesn't give. List it under
  `missing = ["mtf", ...]` at top level.
- Statements copied from the datasheet (definitions, conditions) are
  quoted as written.

## `model.toml`

What the datasheet does not say and the model needs. Written by
`tools/model/generate.py`, one rule per gap, the same for every
stock; each file says which rule filled what.

```toml
dye_donor = "kodak_vision3_250d_5207"   # per-dye spectra to borrow
mtf_donor = "kodak_portra_400"          # MTF to borrow
antihalation = "dye_layer"              # remjet | dye_layer | none
grain_donor = "kodak_vision3_250d_5207" # granularity curves to borrow
grain_rms = 8.6                         # ...scaled to this visual rms
```

`stock.toml` stays a transcript of the publication. A value in
`model.toml` is an assumption; `docs/papers` argues each one.

## `presets/<name>.toml`

A look: a film, how it is printed or scanned, how it is viewed. Every
field but `name` and `film.stock` has a default. `emulsion show
<name>` prints one with all fields; `crates/emulsion-core/src/recipe.rs`
documents them.

## `reference/index.toml`

```toml
[[dataset]]
file = "cie_1931_2deg.csv"
columns = "wavelength_nm,x_bar,y_bar,z_bar"
quantity = "CIE 1931 2° colour-matching functions"
kind = "standard"             # standard | measured | model
source = "CIE 018:2019 / https://cie.co.at/datatable/..."
url = "https://..."
sha256 = "..."                # of the downloaded source, if a file
retrieved = "2026-11-16"
notes = ""
```

`kind = "model"` marks anything that is not a measurement: a
parametric LED, a fitted filter edge, an idealized lamp.
