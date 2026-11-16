# digitize

Lifts curves out of datasheet PDFs into `data/stocks/<id>/*.csv`.

Most Kodak and Fuji datasheets carry their graphs as vector art, so
the curves are read as the exact paths the manufacturer plotted, not
traced by eye. Bitmap figures are traced by hue or along the stroke.

```sh
cd tools/digitize
uv run python -m stocks.kodak_portra_400   # one recipe → its CSVs
uv run python check.py                     # all recipes, compared
```

- `digitize/`: the library. One helper per job; a recipe that needs
  something new gets it added here, not in a private module.
- `stocks/<id>.py`: one recipe per stock. It names the source PDF,
  calibrates each figure's axes from its tick marks and maps drawings
  to curves. `stocks/kodak_portra_400.py` is the model.
- PDFs live in `.sources/` at the repository root, flat:
  `source("e4050_portra_400.pdf")`. The folder is git-ignored;
  `stock.toml` records the URL and sha256 (`sha256(path)`).
  `OE_SOURCES` moves it.
- QA: every figure writes an overlay PNG to `.scratch/qa/<id>/`
  (git-ignored; `OE_SCRATCH` moves `.scratch`) and prints its tick
  residuals and
  column extents. Look at the PNG. Dots off the curve mean a wrong
  axis; a dot in the wrong colour means a wrong label (text order in
  a PDF is not reading order). Dots are discs in the column's colour
  with a black rim, so they show on any curve.

## API

`from digitize import ...`

| Name | Job |
| ---- | --- |
| `source(name)`, `stock_dir(id)`, `reference_dir()`, `qa_dir(name)` | where PDFs, CSVs and overlays live |
| `Axis.fit(pairs, log=False, tolerance=PLOTTED)` | least-squares axis through `(plot, value)` ticks; raises on a tick off the line |
| `HAND_DRAWN` | the `tolerance` for a grid redrawn by hand |
| `axis.residual` | worst tick off the fit, axis units: quote it in `stock.toml` |
| `camera_stops(log_h, ticks)` | log H at stop 0 and per stop, for `stock.toml` |
| `Page(pdf, n)` | one page, upright even if it carries `/Rotate` |
| `page.dump(clip=)` | list drawings and text labels |
| `page.ticks(clip=)` | list axis-parallel segments: tick candidates |
| `page.render(clip, zoom)`, `page.image(xref)` | pixels for a `RasterFigure`: rendered, or as stored |
| `Figure(page, x, y)` | a vector figure |
| `fig.curve(38, (40, 1), clip_x=)` | a curve from drawings or `(drawing, subpath)` pieces |
| `fig.outlined_curve(i)`, `fig.dotted_curve(i)` | curves stored as a filled outline, or one polygon per dot |
| `RasterFigure(image, x, y)` | a bitmap figure |
| `fig.trace_hue("cyan", box, bridge=)` | a coloured curve; columns hidden under another curve are dropped |
| `fig.trace_stroke(seed, min_width, box)` | a black curve, followed from a seed pixel |
| `fig.resample(curves, step= \| per_decade=, spread=, frame=)` | curves → `Table` on a uniform grid |
| `fig.overlay(path, table)` | QA image and printed report |
| `table.merged(other)`, `table.scaled(factor)` | join two tables; change units |
| `write_csv(path, abscissa, table)` | the CSV of `data/README.md` |

## Writing a recipe

1. `Page(pdf, n).dump(clip=...)` lists drawings (index, bbox, item
   counts) and text labels; `.ticks(clip=...)` lists the straight
   segments.
2. Curves are the long paths inside the frame. Ticks and grid lines
   calibrate the axes: give `Axis.fit` every one. It rejects ticks
   that don't fall on a line; pass `tolerance=HAND_DRAWN` only when
   the printed grid is uneven, and say so in `stock.toml`.
3. Tell curves apart by their end points and the labels next to them.
   A drawing that holds several curves is picked apart with
   `(drawing, subpath)`.
4. Each figure is the same four steps, under a banner comment:
   `Figure`, `resample`, `write_csv`, `overlay`.
   - `step=0.02` (log exposure), `step=2` (nm), `per_decade=20` (MTF).
   - `frame=(400, 700)` for curves drawn up to the frame: without it
     the first and last row can be lost to the frame's line width.
   - `spread=` above the stroke thickness for outlined curves.
5. Run it, open the overlays, then `uv run python check.py`.

## check

`check.py` reruns every recipe (and `tools/reference/kodak_wratten.py`,
which uses this library) into `.scratch/check/` and
compares each CSV with `data/`, byte for byte. It never writes
`data/`: recipes obey `OE_DATA`, which moves the output root.

Run it after any change to the library. A refactor must report every
CSV identical; a changed number is a decision to make, not a side
effect. Logs of the run are in `.scratch/check/logs/`.
