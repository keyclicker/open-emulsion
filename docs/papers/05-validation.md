# Checks against numbers the model was not built from

*open-emulsion research note 5*

## Summary

A model built from datasheets reproduces datasheets; that proves
nothing. This note compares it with published numbers it did *not*
use: Kodak's laboratory aims, the Academy's density conversions, ISO
speed, and the conventions of Cineon and ACES. Agreements and
disagreements are both listed. Where the model disagrees, nothing was
tuned.

Every number here is produced by
`cargo run -p emulsion-core --example experiments`.

## 1. Agreements

### The LAD patch is neutral

Kodak's labs time a print so that the LAD patch reads Status A 1.09 /
1.06 / 1.03 on 2383, which Kodak describes as "a neutral gray of 1.0
visual density". The model never sees those three numbers. It
computes, from 2383's dye spectra and a xenon lamp, the dye amounts
that *look* neutral at visual density 1.0, and reads them through
Status A:

| Print film | Model | Published aim | Difference |
| --- | --- | --- | --- |
| Kodak 2383 | 1.073 / 1.060 / 1.055 | 1.09 / 1.06 / 1.03 (H-61B) | −0.017 / 0.000 / +0.025 |
| Kodak 2393 | 1.065 / 1.049 / 1.041 | 1.09 / 1.06 / 1.03 (H-61B) | −0.025 / −0.011 / +0.011 |
| Fuji 3513DI | 1.057 / 1.042 / 1.032 | 1.10 / 1.05 / 1.05 (Fuji) | −0.043 / −0.008 / −0.018 |

Green agrees to the third decimal on 2383. That unequal Status A
densities make a visual neutral, and by how much, falls out of the
digitized dye spectra. Swapping the xenon lamp for D55 or a 5400 K
black body moves the result by 0.004: the lamp is not what is left.

### Status M to Academy Printing Density

For each of 31 stocks the Academy fitted a matrix from Status M to
APD on film-recorder patches (S-2008-002 Annex C). The same fit on
the model's patches for Vision3 500T:

|  | Published | Model |
| --- | --- | --- |
| APD red | +1.100 −0.017 −0.000 | +1.106 −0.024 +0.001 |
| APD green | −0.005 +1.022 +0.010 | −0.004 +1.056 −0.017 |
| APD blue | −0.008 +0.028 +0.958 | −0.018 +0.044 +0.947 |

Red and blue diagonals agree within 0.014 on both 500T and 250D.
Green is 0.034 high on both (see section 2). Applied to the model's
own patches, the published matrix predicts their APD with an rms
error of 0.015 D (500T) and 0.010 D (250D); the Academy's own fit
leaves up to 0.03.

This tests the dye spectra between 400 and 700 nm against a
measurement made by other people on real film.

### Speed

ISO 5800 defines the speed of a colour negative from its curves: 0.15
above each record's minimum, `S = √2 / √(H_G·H_slowest)`. On the
digitized curves:

| Stock | Box | Computed |
| --- | --- | --- |
| Kodak Ektar 100 | 100 | 100 |
| Kodak Gold 200 | 200 | 207 |
| Kodak Portra 400 | 400 | 399 |
| Kodak Portra 800 | 800 | 715 |
| Kodak Portra 160 | 160 | 146 |

The current Kodak still stocks are exact to a twentieth of a stop.
The axes and the digitization are right for these. (Vision3 stocks
compute 0.8 to 1.0 stop over their exposure index, as an index that
leaves shadow latitude should.)

### The gray card

Kodak's still-film sheets state the red density a normally exposed
gray card should read. The meter equation `H = 10/S` lands inside
that range on the red curve for 9 of 11 stocks. The two outside miss
by 0.02 and 0.03 D.

### Gammas

Kodak's LAD documents imply a negative gamma of 0.58 as the print
stock sees it (seven printer points per camera stop) and a print
slope of 2.8 at LAD, so a through-gamma of 1.63.

| Quantity | Model, Vision3 on 2383 | Published |
| --- | --- | --- |
| Printing gamma, green | 0.55 to 0.57 | 0.58 |
| Through-gamma, ±1 stop around gray | 1.55 to 1.60 | 1.63 |
| Mid gray on screen | 0.14 of clear-film white | about 0.10 of open gate |

The last row is the same thing in two conventions: an 18 % gray is a
little lighter than the 16 % LAD patch, and clear film passes less
than the open gate.

### The pipeline against itself

- A gray scale developed with inhibition on equals the datasheet
  curve (0.002 in dye amount).
- MTF measured on rendered sine patterns equals the fitted model
  within 0.6 %; rendered grain equals the published granularity
  carried to the pixel through the dye clouds within 0.2 %, and
  reads as published through a 48 µm aperture within 2 %
  ([note 3](03-image-structure.md)).
- Grain leaves the mean colour alone: a flat gray with grain averages
  to the grainless one within 0.4 % from 1.5 to 140 µm per pixel,
  over twelve grain patterns; a colour whose blue the display clips,
  within 8 % ([note 3](03-image-structure.md)).
- A scan inverted exactly returns the scene's gray scale: gamma
  1.0001.
- The GPU and the CPU reference agree within 2.6·10⁻⁵ of display
  range on every stage and recipe tested, on two drivers.

## 2. Disagreements

**2383 is steeper than Kodak's round number.** At the LAD neutral the
digitized curves have Status A slopes of 3.86 / 3.29 / 3.24, or 0.096
/ 0.082 / 0.081 D per printer point, against "approximately 0.07".
Green is 18 % over, red 38 %. The curves are what the 2005 sheet
plots. Either "approximately" covers it, or the plotted film is
steeper than the lab rule of thumb.

**Vision3 red and blue printing gammas are low.** 0.49 to 0.52
against 0.58, 10 to 15 % under, while green is within 5 %. The steep
print slope above compensates in the product, which is why the
through-gamma agrees. It also means a gray scale does not stay
perfectly neutral: red runs 11 % over green one stop above mid gray
on 2383. Real 2383 is known for warm highlights; whether this is that
or an error, we cannot tell.

**Green in Status M to APD.** The model's green diagonal is 1.056
where the Academy measured 1.022, and the green row's blue term has
the opposite sign. APD green is a narrow band at 550 nm, Status M
green a broader one at 540: the ratio depends on the exact shape of
the magenta dye's peak, a few nanometres of which is within the
thickness of a plotted line.

**Vision3's stop 0 is a dense negative.** An 18 % gray at stop 0
sits 0.76 to 0.84 above D-min in APD (green 0.80 to 0.89). Cineon
assumes 0.75 and the ACES unbuild 0.70. Kodak's own sheets differ
among themselves by this much: their stop 0 lies at `H·S` from 10.4
to 16.4 lux-seconds.

**Kodak's LAD negative densities are not a point on these curves.** A
16 % gray reads 0.90 / 1.35 / 1.62 on Vision3 250D against LAD's 0.80
/ 1.20 / 1.60. No single exposure of a current stock gives LAD: it is
a printer set-up aim from 1976, and the model uses it only as the
print-side aim.

**Several Fuji exposure axes are off by stops.** Read by ISO 5800,
Pro 800Z's curves give ISO 134, Superia Reala 100 gives 343, C200
gives 432, Pro 400H gives 211. Digitization error is 0.07 stop. The
axes of those figures cannot be trusted in absolute terms, so the
model does not: mid gray is placed `10/√2` above each curve's own
speed point, which needs no absolute axis
([note 1](01-spectral-model.md), section 2).

**Fuji's print films render cool shadows.** On Eterna-CP 3513DI a
gray scale loses a third of its red two stops under mid gray, and
3523XD needs Status A 1.20 in red for a visual neutral where every
other print film needs 1.06. Fuji's print curves are drawn on an
unnumbered axis, shifted apart by hand; these two results are as
likely to come from that as from the stocks. 3523XD is digitized but
no preset uses it.

**Paper blacks are not neutral.** On Endura Premier the deepest
shadows carry a third less red than green. The published curves do
end at unequal densities; real prints hide this under surface
reflection, which the model does not have.

**D-min spectra and curve minima disagree** by 0.05 D or more on 19
of 35 negatives. They come from different figures, measured on
different equipment (Kodak says so on its granularity figures). The
model takes spectral shape from one and density above minimum from
the other, so the offset drops out.

**Donor dyes fit old stocks poorly.** Vision3 dye shapes leave 22 %
of the midscale neutral of Portra 160NC/VC and 400NC/VC unexplained
before bending. Those stocks predate Vision3 by a decade.

## 3. Spectral upsampling: how wrong is a guessed spectrum

There is no reference for this, so the model is its own: the 24
ColorChecker patches have measured reflectances. Their true layer
exposures are compared with what the pipeline derives from their RGB
values alone.

| Record | rms error, log₁₀ exposure | Without spectra |
| --- | --- | --- |
| red | 0.035 to 0.089 | 0.104 to 0.111 |
| green | 0.019 to 0.020 | 0.055 to 0.081 |
| blue | 0.013 to 0.044 | 0.229 to 0.248 |

"Without spectra" takes linear sRGB values as layer exposures, as a
non-spectral emulation must. Upsampling cuts the blue record's error
fivefold. The red record is the weak one, biased 0.02 to 0.06 low,
worst on cyan (−0.23, three quarters of a stop): real pigments keep a
few percent of reflectance in the far red where the smooth sigmoid
falls to zero. A measured-reflectance prior would do better than a
smoothness prior there.

![Upsampling error per patch](figures/upsampling_error.png)

The one free choice, the brightness level of the upsampled
reflectance, was swept from 0.1 to 0.9 of the optimal colour's
luminance: 0.5 is within 0.003 of the best value for every film and
record.

The table of spectra covers all of sRGB and Display P3. In Rec. 2020,
1.4 % of chromaticities (the green corner) are beyond what a smooth
reflectance at half the optimal luminance can reach, and borrow the
nearest solved spectrum.

## 4. What cannot be checked

No open, measured characterization of a print film exists, nor any
ColorChecker photographed through a negative and a print with
published results. The film-emulation tables shipped with grading
software are of undocumented origin. So the colour of a saturated
patch through the full chain rests on the datasheets and on the
checks above, not on a direct comparison. That comparison (shoot a
chart, print it, measure it) is the experiment this project most
needs.

## Sources

- Kodak H-61, H-61A, H-61B, "LAD: Laboratory Aim Density".
- Academy S-2008-002, "Academy Printing Density", Annex C (in
  TB-2014-005).
- ISO 5800:1987, speed of colour negative films.
- G. Kennel, D. Snider, SMPTE Journal 102(12), 1993; aces-dev v1.3
  `ADX10_to_ACES`.
- SMPTE 196M-2003.
- Fujifilm, Motion Picture Film manual, 2007 (3513DI aims).
