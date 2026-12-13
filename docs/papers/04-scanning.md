# The colour science of scanning a negative

*open-emulsion research note 4*

## Summary

A negative has no colour until something looks at it. A print stock
looks with three spectral sensitivities; a scanner looks with three
others. Both reduce the negative's spectrum to three numbers, and the
choice of spectral bands decides how cleanly the three dyes come
apart. This note treats printing and scanning as the same operation
with different eyes, measures how different those eyes are, and
describes the two ways the model turns a scan into a picture.

## 1. One operation

Whatever looks at the negative computes, per channel `k`,

```
T_k = Σ_λ w_k(λ) · 10^(−D_neg(λ)),        Σ_λ w_k(λ) = 1
```

and `−log₁₀ T_k` is a density: Status M if `w` are the ISO 5-3
spectral products, printing density if they are a printer's light
times a print stock's sensitivities, scanner density if they are a
scanner's light times its sensor. In the model these are literally
one code path; a recipe's `transfer` section only chooses `w`:

| `transfer.scanner` | `w` | Source |
| --- | --- | --- |
| (optical printing) | printer lamphouse × print stock sensitivities | SMPTE ST 2065-2, the stock's datasheet |
| `status_m` | Status M spectral products | ISO 5-3 |
| `apd` | Academy Printing Density | SMPTE ST 2065-2 |
| `arriscan` | LEDs at 660 / 540 / 450 nm | Flueckiger et al. 2018 |
| `scanity` | LEDs at 660 / 530 / 445 nm | same |
| `camera:<camera>:<backlight>` | camera sensitivities × a backlight | rawtoaces camera data, CIE LED illuminants |

Only the LED *peaks* of film scanners are published. Their widths are
not: the model uses 20 nm Gaussians, the width the same source quotes
for narrow-band film scanning. Nothing citable exists for minilab
scanners (Fuji Frontier, Noritsu) beyond "RGB and infrared LEDs on a
monochrome sensor", so a Frontier is modelled as what it physically
is, a narrow-band scan printed digitally on Crystal Archive paper,
and not as Fuji's undocumented image processing on top of it.

![Scanner bands over the dyes of a negative](figures/scanner_weights.png)

*Channel weights of each way of looking, over the dye spectra of
Vision3 250D.*

## 2. How clean is each eye

Each channel should respond to its own dye and to nothing else. The
derivative of the three channel densities with respect to the three
dye amounts, at mid gray, with each row divided by its own dye's
entry, measures how far from that a set of bands is. Its determinant
is 1 for perfect separation.

| Seen by | Determinant | Mean crosstalk | Largest |
| --- | --- | --- | --- |
| Scanity LEDs | 0.996 | 0.057 | 0.110 |
| ARRISCAN LEDs | 0.993 | 0.054 | 0.090 |
| Academy Printing Density | 0.983 | 0.073 | 0.132 |
| Status M | 0.982 | 0.076 | 0.136 |
| Kodak 2383 through a printer | 0.981 | 0.077 | 0.133 |
| Endura Premier through an enlarger | 0.969 | 0.096 | 0.157 |
| Nikon D850 on a white LED | 0.776 | 0.275 | 0.582 |

![Purity of each way of seeing](figures/scanner_purity.png)

Three observations.

- **APD does what it was designed for.** Its numbers are those of
  2383 looking through a printer, to the second decimal. A scan in
  APD sees the negative as the print film would.
- **Narrow bands see cleaner than any print stock.** They sit on the
  dye peaks and off the slopes. A scanned negative carries *more*
  saturation than an optical print of it.
- **A colour camera on white light is a different instrument.** Its
  blue channel reads 0.58 of the magenta dye for each unit of yellow,
  and each channel reads only 0.60 to 0.66 of a density unit per unit
  of its own dye: broad bands average transmittance over the slope of
  a dye, which is not the same as averaging density. No matrix
  applied afterwards restores what the bands mixed, because the
  mixing is not linear in density.

Rendered consequence, Portra 400 printed on Endura, mean chroma of
the 18 coloured ColorChecker patches relative to the scene:

| Negative seen by | Chroma |
| --- | --- |
| enlarger (optical print) | 1.10 |
| narrow-band scan, digital print | 1.21 |
| camera scan, digital print | 0.83 |

Same film, same paper, same neutral scale: between the cleanest way
of looking and the muddiest, chroma differs by a factor of 1.46.

## 3. Calibrating a scan

A scanner's densities are not the print stock's, so a paper exposed
from them directly would not even be neutral. Real systems calibrate.
The model calibrates the way Cineon and ADX do, on the neutral scale:
along the film's gray scale, each scanner channel is mapped by a
one-dimensional table to what the print stock would have seen of the
same patch. Then:

- grays print exactly as in the optical path (tested: within 0.004);
- colours differ by the scanner's crosstalk and nothing else.

This is the model's definition of a minilab: scan, neutral
calibration, digital exposure of a real paper through its real
curves. `portra_400_minilab` against `portra_400_endura` is that one
difference in isolation.

## 4. Inverting without a print

With `print.stock = "none"` the scan is turned into a positive
directly. Two inversions are offered; they are the two things people
mean by "scanning film".

**Gamma (default).** Density above the film base, divided by the
film's mid-scale gamma, is log exposure relative to mid gray:

```
log₁₀(E_k / 0.18) = (D_k − D_k,gray) / γ_k
```

with `γ_k` the slope of the scanner density over one stop under to
three over. Clear film is set to black. This is the Cineon
conversion, with the stock's own gamma per channel in place of
Cineon's 0.6 for every film. It is a straight line, so the film's toe
and shoulder stay in the picture: highlights roll off as the negative
does, shadows compress. The result is the open, soft look of a lab
scan, with mid-tone gamma near 1.1.

Its honest defect: the three records do not leave the toe together,
so deep shadows take a tint (blue on Portra 400). Scanning software
has a shadow-balance control for exactly this; the model shows it
uncorrected.

**Exact.** The whole neutral curve of each channel is inverted, toe
and shoulder included. A gray scale comes back as the scene: gamma
1.0001, 18 % gray at 0.1801. What remains is the colour error of the
chain itself (the film's sensitivities are not the eye's, the dyes
overlap): mean ΔE 5.8 on the ColorChecker for Vision3 500T scanned in
APD, neutrals within 0.5, blue worst at 15. This is a film scanned to
a scene-linear master, the starting point of a digital intermediate.

In both cases three exposures become display RGB through a matrix
fitted on the ColorChecker under the film's light, with neutrals
constrained to stay neutral: the way a camera is profiled.

## 5. What exists and what does not

| Standard | What it fixes | Status here |
| --- | --- | --- |
| Status M (ISO 5-3) | process-control densities; "can only approximate printing densities" (SMPTE RP 180) | a scanner choice, and the datasheet curves' metric |
| Cineon printing density | 0.002 D per code, D-min at 95, gamma 0.6 | responsivities never published; the gamma inversion follows its logic |
| Academy Printing Density (ST 2065-2) | responsivities = printer lamphouse × averaged print-film sensitivity | a scanner choice; the printer light of optical printing |
| ADX (ST 2065-3) | 16-bit encoding of APD above D-min, gains 1.00 / 0.92 / 0.95 | not written as a file format yet |

A check the standards allow: the Academy published, per stock, the
matrix from Status M to APD. The model's dye spectra predict it; see
[note 5](05-validation.md).

## What is not modelled

- Scanner flare and sensor noise. The lens is in: its MTF softens
  picture and grain ([note 3](03-image-structure.md), section 4).
- Frame-by-frame automatic exposure and colour correction, which is
  most of what distinguishes one lab's scans from another's.
- ADX and Cineon files as outputs.
- Infrared channels and dust removal.

## Sources

- B. Flueckiger et al., "Investigation of Film Material–Scanner
  Interaction", DIASTOR, 2018 (scanner LED wavelengths; narrow
  against broad bands).
- SMPTE ST 2065-2:2020 (APD), ST 2065-3:2020 (ADX), RP 180-1999.
- ISO 5-3 (Status M).
- G. Kennel, D. Snider, "Gray-Scale Transformations of Digital Film
  Data for Display, Conversion, and Film Recording", SMPTE Journal
  102(12), 1993 (Cineon).
- Academy S-2008-002 (Status M to APD per stock); aces-dev
  `ADX10_to_ACES` (the ACES unbuild).
- Camera sensitivities: ASWF rawtoaces-data. LED illuminants: CIE
  015:2018.
