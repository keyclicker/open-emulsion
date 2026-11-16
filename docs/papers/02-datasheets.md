# Datasheets as data

*open-emulsion research note 2*

## Summary

Everything the model knows about a stock comes from its datasheet.
This note says how the curves were lifted out of the PDFs, what the
sheets contain and omit, the errors found in them, and the rule that
fills each gap. 48 stocks were read; 46 have everything the pipeline
needs.

## 1. Reading curves out of a PDF

Most Kodak and Fuji datasheets carry their graphs as vector art: the
curve is a path of line and Bézier segments in page coordinates. The
digitizer (`tools/digitize`) reads those paths directly. Nothing is
traced by eye or by pixel; a curve comes out as the points the
manufacturer's plotting program wrote.

Per figure, a recipe:

1. calibrates each axis by a least-squares line through *every* tick
   or grid line, not two. A tick that is off the line is a finding:
   several sheets have hand-drawn grids (Fuji), a mislabelled tick
   (Portra 160 prints "20" for 2.0; Portra 800 swaps −2.0 and −3.0),
   or ticks unevenly spaced by up to 0.05 log H (Vision3 500T).
   Residuals are recorded in the stock's `notes`;
2. maps drawings to curves by their end points and nearby labels;
3. resamples in plot space onto a uniform grid (2 nm, 0.02 log H, 20
   points per decade of frequency), leaving cells empty where the
   curve is not drawn;
4. draws the sampled points back over the rendered page. Every such
   overlay was looked at. This catches what the text layer hides: a
   PDF's text order is not reading order, and a label block reading
   "G B" may have B on top.

Where a figure exists only as a bitmap (Fuji C200, two paper sheets),
curves are traced by colour or stroke and marked `digitized =
"raster"`.

Current Kodak motion-picture sheets (2022 to 2026) embed their
figures as 450-pixel bitmaps. The same figures, with the same figure
ids, are vector art in the 2015 revisions, which is where the curves
come from. `stock.toml` names both documents and their checksums.

Values are stored as published: no smoothing, no normalization, no
extrapolation. The loader does that, and says how
([note 1](01-spectral-model.md)).

## 2. What the sheets give

| Family | Curves | Sensitivity | Dye spectra | Sharpness | Grain |
| --- | --- | --- | --- | --- | --- |
| Kodak Vision3 / Vision2 (ECN-2) | Status M vs lux-seconds, camera-stop axis | absolute | cyan, magenta, yellow, D-min, midscale | MTF per record | rms curves per record |
| Kodak still (C-41) | Status M vs lux-seconds | absolute | D-min and midscale only | MTF per record (three sheets: none) | Print Grain Index |
| Fuji still | Status M vs lux-seconds | relative | D-min and midscale only | one MTF curve | one rms figure |
| Fuji motion picture | Status M vs camera stops | relative | D-min and midscale only | one square-wave CTF curve | one rms figure |
| Print films | Status A | absolute (Kodak), relative (Fuji) | three dyes and their neutral, no D-min | MTF per record (Kodak), CTF (Fuji) | rms curves (Kodak) |
| RA-4 papers | Status A reflection | yes | three dyes | none | none |

Only Kodak's motion-picture sheets describe a negative completely.

![Vision3 250D as loaded](figures/stock_kodak_vision3_250d_5207.png)

*One stock as the engine holds it: sensitivities, dye spectra and
D-min, published curves against the unmixed dye amounts, and the MTF
with its fit.*

## 3. What was found in them

- **Vision3 dye curves are net of the mask.** The magenta curve is
  negative below 455 nm, and the three curves sum to midscale minus
  D-min within 0.004 D. See note 1, section 3.
- **Vision3 500T's MTF labels are probably swapped.** Its figure
  labels the curves R, G, B from the top; 250D, 200T, 50D and Vision2
  500T label curves of the same shape B, G, R, and blue is the top
  layer, where light has scattered least. The CSV keeps the printed
  labels; `model.toml` swaps them on load.
- **Fuji draws print-film curves apart.** "Curves G and B are shifted
  1.0 Log H to avoid overlapping." Undone (`plotted_offset`), the
  three meet within 0.1 to 0.16 log H at D = 2.
- **Fuji's motion-picture sharpness is a CTF.** "Amplitude relative
  to rectangular wave chart": a square-wave response, up to 4/π above
  the sine-wave MTF. The fit compares in the measured domain
  ([note 3](03-image-structure.md)).
- **A hidden curve is not a missing curve.** Crystal Archive DPII's
  green curve is drawn only above D = 0.76: below, it runs under the
  blue one, whose path it shares. Left empty, the paper printed
  green. The recipe copies blue there and says so.
- **Figures are reused.** Fuji C200 and Superia Premium 400 print
  Superia X-TRA 400's sensitivity, dye and MTF figures; Eterna Vivid
  500 prints Eterna 500's; Fujicolor Positive 3510 and Eterna-CP
  3513DI share spectra to 0.004; Kodak Edge carries Royal
  Generations' sensitivity paths and Endura's dye paths. Stocks that
  differ on the shelf may differ in the data only by their
  characteristic curves.
- **Revisions change the film, not the figures.** The 2026 Vision3
  sheets replace the rem-jet backing with an antihalation undercoat
  and print the 2015 curves. The 2025 Portra and Ektar sheets move
  135 film from 0.13 mm acetate to 0.10 mm ESTAR, which moves the
  halation ring ([note 3](03-image-structure.md)); the curves are
  unchanged since 2008.
- **A camera stop is not always 0.301 log H.** Kodak's stop axes span
  0.300 to 0.315 log H per stop, and stop 0 sits at `H·S` from 7.9
  (Vision2 500T) to 16.4 (Vision3 500T) lux-seconds. The sheets are
  not consistent with each other to better than 0.1 log H.
- **"Log H Ref"** on Kodak still sheets equals `log₁₀(14.5 / S)` on
  every sheet. Kodak does not define it. It is recorded and unused.
- **Fuji's fourth layer** appears as a fourth sensitivity curve on
  Pro and Reala sheets, and is the same artwork on all of them: a
  schematic. It is digitized (`c4`) and unused.

## 4. Gaps, and the rule for each

A gap is filled by one rule, applied to every stock the same way.
`tools/model/generate.py` is the rules; each stock's `model.toml` is
their result, with a comment saying which rule filled what. Nothing
in `model.toml` is a measurement.

| Gap | Stocks | Rule |
| --- | --- | --- |
| No per-dye spectra | all C-41, all Fuji negatives | Dye shapes of the Vision3 stock of the same balance (250D or 500T), scaled and bent to reproduce the stock's own midscale neutral |
| No MTF | Gold 100, Gold 200, UltraMax 400 | Portra 400's fit |
| Antihalation not stated | most | Still films: an undercoat. Fuji ECN-2 stocks: rem-jet |
| Grain as one number or an index | all but Kodak motion picture | Vision3 granularity curves of the same balance, scaled to a target visual rms |

The grain targets need three steps of reasoning.

**Kodak's measured stocks obey a speed law.** Weighting the published
per-record curves as the eye weights print densities (0.24 red, 0.66
green, 0.11 blue, in variance; Bartleson via Kane & Cookingham 1998),
the visual rms granularity at D-min + 1.0 is 5.0 (50D), 7.2 (250D),
7.6 (200T), 9.0 (500T): close to `5.0 · (S/50)^0.26`.

**Print Grain Index ranks Kodak's still stocks.** Kodak replaced rms
granularity by PGI in 2000 and states that the two cannot be
compared. But PGI moves 100.8 units per decade of print granularity
(Kane & Cookingham 1998), and print granularity is linear in negative
granularity (Kodak E-58). So a PGI difference is a granularity ratio.
Portra 400 (PGI 37 for a 4×6 print from 135) is placed on the speed
law, at 8.6, and the others follow: Portra 160 (PGI 28) at 7.0,
Portra 800 (48) at 11.0, Gold 200 (44) at 10.1. The speed law itself
predicts 6.8 and 10.3 for the two Portras, a check on the method.
Ektar 100 prints only "less than 25" and gets the speed law's 6.0.

**Fuji's rms is a different ruler.** Fuji quotes one figure, read at
D-min + 1.0 through the same 48 µm aperture: 3.5 for both Eterna 500T
and 250D, where Kodak's curves give 9.0 and 7.2 for the competing
Vision3 stocks. Fuji's figures are multiplied by 2.3 (the geometric
mean of the two ratios), on the assumption that the competing stocks
were equally grainy. The ratios *between* Fuji stocks are then Fuji's
own. Cross-check: Pro 160NS lands at 6.9, Portra 160 at 7.0.

## 5. Reference tables

| Table | Source | Check |
| --- | --- | --- |
| CIE 1931 observer, daylight components, A, D50, D55, D65, LED illuminants | CIE data tables (CC BY-SA 4.0) | checksums equal CIE's metadata; D65 gives x 0.3127, y 0.3290 |
| Status M, A, T spectral products | ISO 5-3:1995, transcribed | one cell differs from a second carrier (Status A blue at 480 nm: the standard's printed value is kept) |
| Academy Printing Density and its printer lamphouse | SMPTE ST 2065-2:2020 CSVs | equal to the 2012 printed tables |
| Standard lens, sensitometric illuminants | ISO 7589 via colour-science | daylight equals D55 rounded |
| Xenon projector lamp | Kinoton 75P via colour-science | plausibility only: x 0.315, y 0.333 |
| ColorChecker reflectances | BabelColor average of 30 charts | agrees with BabelColor's sheet to 0.0005 |
| Wratten 2B, 2E, 80A, 81 and 85 series, ND, CC filters | Kodak Wratten 2 sheets, vector | filter steps add up (85N3 − 85 = 0.3) |
| Camera sensitivities (5 cameras) | ASWF rawtoaces-data (Apache-2.0) | one camera against Jiang et al. 2013: r > 0.99 |

Not found anywhere citable: the spectra of any minilab scanner
(Frontier, Noritsu), the separate channels of an additive printer,
enlarger dichroic filters, and a maker's own xenon lamp table.
`data/reference/index.toml` lists every file's source, URL, checksum
and how it was verified.

## 6. The stocks

Per-dye spectra "no" means donor dyes (section 4). Grain "curves"
means measured granularity curves.

**Camera negatives**

| Stock | Publication | Per-dye spectra | MTF | Grain |
| --- | --- | --- | --- | --- |
| `fuji_c200` | AF3-0249E, 2017-05 | no | yes | rms 4 |
| `fuji_eterna_250d_8563` | KB-0507ER, 2007-05 | no | CTF | rms 3.5 |
| `fuji_eterna_250t_8553` | KB-1101E, 2011-02 | no | CTF | rms 3.5 |
| `fuji_eterna_400t_8583` | KB-1101E, 2011-02 | no | CTF | rms 3.7 |
| `fuji_eterna_500t_8573` | KB-501E, 2005-01 | no | CTF | rms 3.5 |
| `fuji_eterna_vivid_160t_8543` | KB-0701E, 2007-03 | no | CTF | rms 3.5 |
| `fuji_eterna_vivid_250d_8546` (curves only, not used) | KB-1101E, 2011-02 | no | no | – |
| `fuji_eterna_vivid_500t_8547` | KB-0901E, 2009-04 | no | CTF | rms 3.5 |
| `fuji_f64d_8522` | KB-1101E, 2011-02 | no | CTF | rms 2.5 |
| `fuji_fujicolor_100` | 013AR0317A, 2007-08 | no | yes | rms 4 |
| `fuji_pro_160c` | AF3-175E, 2005-01 | no | yes | rms 3 |
| `fuji_pro_160ns` | 163AR109A, 2004-07 | no | yes | rms 3 |
| `fuji_pro_400h` | AF3-176E, 2005-01 | no | yes | rms 4 |
| `fuji_pro_800z` | AF3-177E, 2005-01 | no | yes | rms 5 |
| `fuji_reala_500d_8592` | KB-1101E, 2011-02 | no | CTF | rms 4.0 |
| `fuji_superia_1600` | AF3-145E, 2003-02 | no | yes | rms 7 |
| `fuji_superia_premium_400` | 013AR0324A, 2009-03 | no | yes | rms 4 |
| `fuji_superia_reala_100` | AF3-967E, 2000-12 | no | yes | rms 4 |
| `fuji_superia_xtra_400` | AF3-0217E, 2006-10 | no | yes | rms 4 |
| `kodak_ektar_100` | E-4046, 2025-01 | no | yes | PGI |
| `kodak_gold_100` | E-7022, 2007-02 | no | no | PGI |
| `kodak_gold_200` | E-7022, 2023-06 | no | no | PGI |
| `kodak_portra_160` | E-4051, 2025-01 | no | yes | PGI |
| `kodak_portra_160nc` | E-4040, 2009-02 | no | yes | PGI |
| `kodak_portra_160vc` | E-4040, 2009-02 | no | yes | PGI |
| `kodak_portra_400` | E-4050, 2025-01 | no | yes | PGI |
| `kodak_portra_400nc` | E-4040, 2009-02 | no | yes | PGI |
| `kodak_portra_400vc` | E-4040, 2009-02 | no | yes | PGI |
| `kodak_portra_800` | E-4040, 2025-01 | no | yes | PGI |
| `kodak_ultramax_400` | E-7023, 2016-02 | no | no | PGI |
| `kodak_vision2_250d_5205` | H-1-5205t, 2004-08 | yes | yes | – |
| `kodak_vision2_500t_5218` | H-1-5218t, 2006-03 | yes | yes | curves |
| `kodak_vision3_200t_5213` | H-1-5213, 2026-03 | yes | yes | curves |
| `kodak_vision3_250d_5207` | H-1-5207, 2026-03 | yes | yes | curves |
| `kodak_vision3_500t_5219` | H-1-5219, 2026-03 | yes | yes | curves |
| `kodak_vision3_50d_5203` | H-1-5203, 2026-03 | yes | yes | curves |

**Print films**

| Stock | Publication | Per-dye spectra | MTF | Grain |
| --- | --- | --- | --- | --- |
| `fuji_eterna_cp_3513di` | KB-505E, 2007-07 | yes | CTF | – |
| `fuji_eterna_cp_3523xd` | KB-1004E, 2010-05 | yes | CTF | – |
| `fuji_fujicolor_positive_3510` | KB-301E, 2007-11 | yes | CTF | – |
| `kodak_vision_2383` | H-1-2383, 2026-08 | yes | yes | curves |
| `kodak_vision_premier_2393` | H-1-2393t, 1998-09 | yes | yes | curves |

**Papers**

| Stock | Publication | Per-dye spectra | MTF | Grain |
| --- | --- | --- | --- | --- |
| `fuji_crystal_archive_dpii` | AF3-0212E5, 2022-02 | yes | no | – |
| `fuji_crystal_archive_typeii` (no curves, not used) | AF3-190U2, 2012-08 | yes | no | – |
| `kodak_ektacolor_edge` | E-7020, 2019-04 | yes | no | – |
| `kodak_endura_premier` | E-4070, 2017-12 | yes | no | – |
| `kodak_portra_endura` | E-4021, 2009-09 | yes | no | – |
| `kodak_royal_generations` | E-7009, 2003-06 | yes | no | – |
| `kodak_supra_endura` | E-4021, 2009-09 | yes | no | – |

Some sheets came from mirrors, because the Wayback Machine refused
this machine all session; each `stock.toml` says where its PDF was
fetched. Not found: Kodak ColorPlus 200 (Kodak never published a
sheet), Pro Image 100, Fuji Superia 200.

## Sources

- P. J. Kane, R. E. Cookingham, "A Color Grain Ruler for the
  Measurement of Print Graininess", IS&T PICS 1998.
- Kodak E-58, "Print Grain Index", 2000.
- Kodak H-24 Module 7A; Fujifilm Pro 400H data sheet (layer
  structure and coloured couplers).
- The datasheets themselves: publication, date, URL and sha256 in
  each `data/stocks/<id>/stock.toml`.
