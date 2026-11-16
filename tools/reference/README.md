# reference

Fetches the standard tables, illuminants, filters and device spectra
of `data/reference/`. One script per source family; each downloads
its sources, writes the CSVs and prints the sha256 of every source,
which `data/reference/index.toml` records by hand together with the
provenance notes.

```sh
cd tools/reference
for script in cie iso_5_3 smpte_2065 colour_science cameras kodak_wratten
do
    uv run python $script.py
done
uv run python verify.py
```

| Script              | Source                                | Writes                             |
| ------------------- | ------------------------------------- | ---------------------------------- |
| `cie.py`            | CIE data tables (cie.co.at)           | `cie_*`                            |
| `iso_5_3.py`        | ANSI/ISO 5-3-1995 scan, transcribed   | `iso_5_3_*`                        |
| `smpte_2065.py`     | SMPTE ST 2065-2:2020 CSV elements     | `smpte_2065_2_*`                   |
| `colour_science.py` | colour-science v0.4.7 dataset modules | `iso_7589_*`, `lamp_*`, `target_*` |
| `cameras.py`        | ASWF `rawtoaces-data`                 | `camera_*`                         |
| `kodak_wratten.py`  | Kodak Wratten 2 data sheets (plots)   | `filter_wratten_*`                 |

- Sources are cached in `~/tmp/open-emulsion/sources/reference/`
  (`OE_SCRATCH` moves the root) and never committed. Delete a file
  there to download it again.
- A generator that has a second carrier compares the two as it runs
  and fails on a difference. `verify.py` checks the result: index
  against files and cached sources, then the physics (white points,
  peaks, one table rebuilt from another).
- `kodak_wratten.py` reads curves off vector plots with
  `tools/digitize` and writes an overlay per sheet to
  `~/tmp/open-emulsion/qa/reference/`. Look at them after a change:
  the dots must sit on the curves.
- Number formats are set in `common.py`: published decimals are kept
  digit for digit, only digitized curves are rounded to 4 decimals.
