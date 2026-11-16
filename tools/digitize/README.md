# digitize

Lifts curves out of datasheet PDFs into `data/stocks/<id>/*.csv`.

Most Kodak and Fuji datasheets carry their graphs as vector art, so
the curves are read as the exact paths the manufacturer plotted, not
traced by eye. Raster-only figures are traced by colour.

```sh
cd tools/digitize
uv run python -m stocks.kodak_portra_400
```

- `digitize/`: the library (`Page`, `Figure`, `RasterFigure`, `Axis`,
  `write_csv`). Its module docstring shows a recipe.
- `stocks/<id>.py`: one recipe per stock. It names the source PDF,
  calibrates each figure's axes from its tick marks and maps drawings
  to curves.
- PDFs are read from `~/tmp/open-emulsion/sources/` (`OE_SCRATCH`
  moves the root). They are not committed; `stock.toml` records the
  URL and sha256.
- Each figure writes an overlay PNG to
  `~/tmp/open-emulsion/qa/<id>/`: the sampled points drawn over the
  page. Look at it. Dots off the curve mean a wrong axis; a curve in
  the wrong colour means a wrong label (text order in a PDF is not
  reading order).

## Writing a recipe

1. `Page(pdf, n).dump(clip=...)` lists drawings (index, bbox, item
   counts) and text labels with positions.
2. Curves are the long paths inside the frame. Ticks and grid lines
   are the short or straight ones: their coordinates calibrate the
   axes. Give `Axis.fit` every tick; it rejects ticks that don't fall
   on a line.
3. Tell curves apart by their end points and the labels next to them,
   then confirm on the overlay.
