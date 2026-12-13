# Sharpness, halation and grain

*open-emulsion research note 3*

## Summary

Three things happen in the plane of the film that a colour model
alone does not give: light spreads inside the emulsion, some of it
returns from the back of the base, and the image is made of grains.
A fourth happens on the way out: the negative is seen through a
lens. All four have a physical scale in micrometres, so they depend
on the frame format and on how many pixels cover it. A recipe names
the format; the same film on Super 8 and on 6×7 differs by exactly
this.

Sharpness and the amount of grain are taken from the datasheets.
Halation's geometry is exact; its strength has no measurement behind
it. Neither has the size of the dye clouds a given stock's grain is
made of: the model uses one published pair of sizes for all. The
lenses are two published curves, a film scanner's and an enlarging
lens's.

## 1. Sharpness: one MTF curve, two effects

A datasheet MTF curve is not a simple low-pass. Most rise above
100 % before they fall: Portra 400 green reaches 117 % near 10
cycles/mm. Two effects multiply.

**Scatter.** Light diffuses in the turbid emulsion before it is
absorbed. This acts on exposure, before development, and is a
low-pass. We model it as two Gaussians per record, a core and a tail:

```
O(f) = w·G(σ₁ f) + (1 − w)·G(σ₂ f),    G(σ f) = exp(−2π²σ²f²)
```

**Adjacency.** Development inhibitor released where density forms
diffuses sideways and holds its surroundings back
([note 1](01-spectral-model.md), section 4). A fine pattern escapes
the inhibitor its own neighbourhood releases; a broad one does not.
For a neutral target of low contrast the pipeline's two-pass
development has the transfer function

```
C(f) = (1 − m·G(σ_d f)) / (1 − m)
```

which is 1 for broad patterns and `1/(1 − m)` for fine ones. `m` is
the share of a neutral exposure change that inhibition takes back.

The published curve is fitted with `O·C`: per record `w`, `σ₁`, `σ₂`
and `m`, and one diffusion length `σ_d` for the stock, since it is
one chemical species in one gelatin pack. Parameters are bounded
(scatter 0.5 to 46 µm, diffusion 8 to 80 µm, `m` up to 0.5) and `m`
is pulled weakly towards zero, so a curve with no bump gets no
adjacency effect.

![Published MTF and fits](figures/mtf_fits.png)

*Published points and fitted curves for six stocks. For Portra 160
green the scatter and adjacency factors are drawn apart.*

Results over the 37 stocks with a curve:

- The fit reproduces the published curves with a median rms error of
  0.0076 in log₁₀ response, about 1.8 %.
- Kodak negatives: core 0.5 to 3.6 µm, tail 4 to 11 µm, `m` from 0.06
  to 0.37, green usually highest. Diffusion lengths 14 to 46 µm.
  A knife-edge measurement on Kodak Gold gives an exponential spread
  of 19.5 µm (Rajkowski & Nowak 1999): the same scale, from a
  different experiment.
- For 20 stocks, most of Fuji's, the diffusion length runs to its
  upper bound. Their curves are already above 100 % at the lowest
  plotted frequency, so the data fix the height of the bump and not
  its width. The strength is still read from the sheet; the length
  is not.
- Fuji's motion-picture sheets plot the response to a square wave.
  The fit compares in that domain, through Coltman's series
  `CTF(f) = (4/π)·Σ (−1)ᵏ·MTF((2k+1)f)/(2k+1)`.

**The loop closes.** Rendering sine exposures through the pipeline
and measuring their modulation gives back the fitted model within
0.6 % from 2 to 100 cycles/mm, and with it the published curve.

![Rendered against published MTF](figures/mtf_loop.png)

*Published MTF, fitted model and MTF measured on rendered sine
patterns, Vision3 250D and Portra 400.*

The same mechanism draws edges: a step from one stop under to one
over mid gray overshoots by 5 to 8 % of the step on Portra 400 and 1
to 3 % on Vision3 250D, and is monotone with adjacency off.

![Edge profiles](figures/edge_profile.png)

The print stock scatters too. Kodak's print films publish MTF; a
contact print applies it at the scale of the negative. Only its
scatter part is used: adjacency in the print stock is not modelled.

## 2. Halation

Light that crosses the emulsion enters the base. At the back surface
most of it leaves, but light scattered beyond the critical angle is
totally reflected and returns to expose the film a second time, at a
distance. A ray at angle θ in a base of thickness `t` comes back at
`r = 2·t·tan θ`; beyond `θ_c = asin(1/n)` reflection is total. A
point of light is therefore surrounded by a ring of radius

```
r_c = 2·t·tan(asin(1/n))
```

238 µm for 130 µm of triacetate (n = 1.48), 152 µm for the 100 µm
polyester base current Portra and Ektar are coated on. The profile
around a point follows from geometry alone: a Lambertian scatterer,
a path of `2t / cos θ`, oblique incidence on return, and the Fresnel
reflectance of the base–air surface:

```
h(r) ∝ R(θ) · cos⁴θ · 10^(−2·D_AH / cos θ),    tan θ = r / 2t
```

`R` is 3.7 % at normal incidence and 1 past the ring, so the halo is
a ring with a tail, not a blur. A Gaussian is the wrong shape.

![Halation profiles](figures/halation_profile.png)

Protection decides how much of it is seen:

- **Rem-jet** (classic ECN-2 negatives): a carbon layer in optical
  contact with the back of the base. No base–air surface, no
  halation.
- **An undercoat** between emulsion and base (C-41 films, print
  films, Vision3 since 2026): crossed twice, obliquely. Gray-silver
  undercoats are coated to a density of 0.33 to 0.53 (Kodak US
  5,246,823); we take 0.43, which leaves 3 % of the bare halo.
- **None** (`film.antihalation = "none"`): a rem-jet film with its
  backing removed before exposure.

What is not measured anywhere is how much light takes part. The model
returns 20 % of the red record's exposure, 7 % of green and 1 % of
blue for an unprotected film, before the undercoat's 3 %: red light
crosses the pack most freely and the yellow filter layer keeps blue
from the base. These three numbers are assumptions, and
`film.halation` scales them.

The halo is added so that a uniform field keeps its exposure: the
film's speed was measured with its halation in it.

## 3. Grain

### What is published

Kodak's motion-picture sheets plot rms granularity (the standard
deviation of density read through a 48 µm aperture, ×1000) against
exposure, per record. The curves are not what a random-dot model
predicts. They peak in the toe, at 0.15 to 0.17 of density above
D-min, and fall as density rises: the fast, coarse component of each
layer forms the toe and then saturates. `σ ∝ √D` is wrong for colour
negative. Blue is 1.5 to 2.7 times green.

![Granularity curves](figures/grain_sigma.png)

*Granularity against dye amount as the engine uses it: measured for
Vision3, scaled donor curves for Portra 400 and Pro 400H.*

The model uses these curves as they are, indexed by dye amount.
Stocks with one rms figure or a Print Grain Index borrow the Vision3
shape, scaled to a target derived in
[note 2](02-datasheets.md), section 4.

### From an aperture to a pixel

Selwyn's law: for apertures much larger than the grains, `σ·√A` is
constant. A pixel covering `p × p` µm of film would then carry

```
σ_pixel = σ₄₈ · √(1810 µm² / p²)
```

which is 7.1 times the published figure at 6 µm per pixel (a
6000-pixel scan of a 36 mm frame), and the same again, independently,
in the pixel next to it. Rendered that way a film looks like no scan
of it ever did: every pixel its own colour.

The law says so itself. The 48 µm aperture passes little beyond the
first zero of its response, at 25 cycles/mm; the Nyquist frequency
of 6 µm pixels is 83. Carrying the figure from one to the other
assumes the grain's noise power is flat between the two, and that is
where it falls. The law's own conditions exclude the case: the
aperture must be much larger than the grains, and for dye images it
"may not apply because the cells are not opaque" (Dutton 1970).

### Dye clouds

Colour-film grain is not silver. Dye forms around each developed
crystal as a cloud with soft edges, larger than the crystal: 1 to
10 µm across in Kodak's micrographs (H-1, via Vitale 2010), around
crystals of 0.2 to 2 µm. The clouds overlap, tens to hundreds deep:
what is seen as grain is the chance of their number, and its
smallest feature is one cloud.

A random scatter of equal clouds has the noise power spectrum of one
cloud's profile. Graves and Saunders (1985) derived it for colour
negative film with incorporated couplers; as Stephenson and Saunders
(2007) give it:

```
W(f) = W(0) · exp(−(2/9π)^⅓ · (π·f·d)²)
```

`d` is the cloud's diameter; the exponent is that of a Gaussian
holding as much dye as a sphere of that diameter, standard deviation
0.32·d. "Measurement of the noise power spectrum of real film grain
shows good agreement", and better with two diameters, "one
representing the diameter of a single dye-cloud, the other
representing a typical dye-cloud cluster": 6.5 µm and 15 µm, the two
spectra averaged. This is the model's grain: two independent
populations, half of `W(0)` each. Its noise power is 5 % down at
10 cycles/mm and half gone at 40.

![Noise power spectrum](figures/grain_spectrum.png)

*The model's spectrum and its two populations; the same measured on
renders at 1.5 µm per pixel the way spectra are measured on film,
with a long slit; and what the lens of a film scanner (section 4)
leaves of it.*

Three things follow.

**The published figure is not quite `W(0)`.** A 48 µm disc reads
90 % of the noise power of the 6.5 µm clouds and 78 % of the
clusters': 84 % of the two. `W(0)` is the published `σ₄₈² · area`
over 0.84, so that the model read through the datasheet's aperture
gives the datasheet's number.

**A pixel reads less than Selwyn's law.** The rms of a square of
side `p` follows from the same integral. At 6 µm it is 0.54 of the
law's value, at 1.5 µm 0.17; below the clouds' size it stops
growing. For areas much wider than the clouds the law holds, 9 %
high.

![Selwyn's law and the dye clouds](figures/grain_selwyn.png)

*rms of the magenta dye amount of a flat gray against the area it is
averaged over: Selwyn's law from the published figure, the model,
and renders at two pixel sizes averaged over boxes.*

**Neighbouring pixels share grain.** At 6 µm per pixel the single
clouds give neighbours a correlation of 0.3 and the clusters 0.7:
grain shows as clumps a few pixels wide, not as one value per pixel.

A pixel is taken to read the film as a sensor would: the mean over
its own square. Along one axis the pixels `m` apart then share

```
C[m] = ∫ tri(x − m) · g(x) dx
```

the clouds' covariance `g`, a Gaussian of variance `2σ²`, under the
overlap of two unit boxes. Each population is white noise through
the filter whose autocorrelation is exactly `C`, the root of its
spectrum; the plan computes its taps for the pixel size at hand. The
filter sums to 1: large areas read what they would of white noise.

Checked on rendered fields: the rms of a flat gray equals this model
within 0.2 % at 6 and at 1.5 µm per pixel, and within 0.6 % averaged
over boxes of 2 to 32 pixels; a 48 µm disc of 2 µm pixels reads the
published figure within 2 %
(`grain_reads_as_published_through_the_standard_aperture` in
`crates/emulsion-core/tests/pipeline.rs`); the slit-scanned spectrum
follows the model over two decades of power, within the scatter of
the estimate, about 10 %.

![Rendered grain](figures/grain_fields.png)

**The three records are independent.** Each is its own coating with
its own crystals, and Kodak's grain simulations draw the three
"normally distributed, spatially uncorrelated, and
channel-independent" (Kane & Cookingham 1998); Stephenson and
Saunders assume the same. Independent dye amounts do not make
independent colour channels: every dye absorbs in all three bands,
so a scanner's or a print stock's channels see mixtures. That
correlation comes with the spectral model and needs no parameter.
What couples the layers chemically, the inhibitor that drifts
between them, is left out.

`film.grain_size` scales both diameters. At 0 the noise is white and
Selwyn's law is back.

### Grain does not move the mean

Grain is noise in dye amount, that is, in density. Noise that averages
to zero in density does not average to zero in light: a grainy patch
passes more light than a smooth one of the same mean density, by
`exp((ln 10 · σ)² / 2)`. Every curve after the negative bends it
again: the print's, a scan's inversion, the display's. A densitometer
reads a large patch, so the published curves are those of the mean,
and a pixel's σ grows as pixels shrink: grain carried through these
curves as it is would make colour follow the pixel size, and with it
the film format. A Super 8 frame 2400 pixels across, printed on
2383, would turn a gray yellow.

The model keeps the mean and the grain apart. The image goes through
every stage without grain. The grain travels beside it as an image of
its own, zero-mean, and each stage passes it on through its derivative
at the mean: `dT = −ln 10 · T · Σ dye · da` through a dye stack, the
slope of the response curve through the print or the inversion. At
the display the two are added. This is the grain of the nonlinear
chain to first order, close to it while a pixel's noise is small next
to its light. Its mean is zero at every stage, so a patch averages to
its grainless colour at any pixel size, up to what the display clips.
The mean of a patch has grain of its own, by Selwyn's law: 0.8 % rms
in red and green for a patch 0.38 mm wide, 0.2 % for 1.5 mm. Over
twelve grain patterns the three channels of a gray come out within
0.4 %, 0.1 % and 0.01 % of the grainless patch at 1.5, 6 and 140 µm
per pixel, through a print and through an inverted scan
(`grain_leaves_the_mean_colour_alone_at_any_pixel_size` in
`crates/emulsion-core/tests/pipeline.rs` holds one pattern to three
times its patch's rms).

The print stock's own grain is added to the print's dye amounts the
same way.

### Two layers of grain

A print carries the negative's grain, multiplied by the print's
gamma of about 3, and its own. Kodak 2383's granularity is published;
it is fine in red and green and coarse in blue, where the eye does
not look. Its clouds are taken to be the negative's: nothing is
published. At 6 µm per pixel mid-gray luminance noise goes from 9 %
to 12 % on Vision3 50D with the print's grain, and from 17 % to 19 %
on 500T.

## 4. The lens

A negative is never looked at directly. A scanner images it onto a
sensor, an enlarger onto paper, and the lens in between passes fine
detail at less than full contrast: picture and grain alike. Without
it a render is a scan no scanner could make, sharp up to its last
pixel.

Two lenses are published well enough to use.

- **A film scanner.** ARRI's curve for the ARRISCAN at 6K across
  Super 35 (Kiening 2008, Fig. 16), sensor included: 90 % at
  15 cycles/mm, 50 % at 43, 10 % at 81. A Gaussian through the 50 %
  point is within 0.04 of the curve everywhere.
- **An enlarging lens.** Kodak's "composite of data from high
  quality enlarging lenses used in the trade", the lens of its Color
  Grain Ruler (Kane & Cookingham 1998, Fig. 2), at 4×, close to the
  4.4× of a 4×6 inch print from 135. Its axis is on the print; on
  the film the half-contrast frequencies are 43, 53 and 59 cycles/mm
  for red, green and blue light. The curve falls more evenly than a
  Gaussian, nearly as an exponential.

Both are modelled as a Gaussian with the published frequency of half
contrast (MTF50), `σ = √(ln 2 / 2) / (π·f₅₀)`: 4.4 µm for the
scanner. The blur acts on the light that came through the negative,
before the print stock or the inversion responds to it, on the image
and on its grain; where a print stock scatters too, the two Gaussians
are one, variances added.

`transfer.lens` picks it. `"auto"` is the scanner's for a scan, the
enlarging lens for a print on paper, and no lens for print film,
which is contact printed: the loss of a contact printer is not
published, and the print stock's own MTF is already there. `"none"`
is a perfect lens. A number is an MTF50 in cycles/mm on the film.

What the two steps do to a flat gray at 6 µm per pixel, as rms of
the linear output over its mean, red / green / blue:

| | white noise by Selwyn's law | dye clouds | and the lens |
| --- | --- | --- | --- |
| Vision3 500T, scanned | 31 / 30 / 63 % | 17 / 16 / 37 % | 10 / 10 / 22 % |
| Portra 400 on Endura | 45 / 39 / 56 % | 25 / 21 / 32 % | 15 / 14 / 23 % |

What is left is the low frequencies, the clumps. Kodak made its
grain rulers the same way: white noise per channel, shaped by the
enlarging lens. Read through the 48 µm aperture, the scanner's lens
costs 6 % of the rms: the published figures are of the negative
itself.

## What is not modelled

- The skew of grain in light. First-order grain is symmetric where
  real grain is not: transmittance cannot go below 0, and steep curves
  (a scan's inversion most) stretch the bright side of real grain.
  Where a pixel's rms approaches its mean, first-order grain is
  weaker than the real thing, and reaches below black, where the
  display clips it and the mean with it. That is the coarse blue grain
  of 2383 under colours with little blue, at pixels of a few µm: a
  dark orange printed on 2383 has 13 % of its blue pixels at black at
  6 µm per pixel and its blue 6 % high, 17 % and 8 % at 1.5 µm. Grays
  keep their mean (3 % of blue pixels at black at 1.5 µm). Keeping
  the mean here too needs the grain's variance carried through the
  stages beside it.
- The clouds of each stock. One pair of diameters stands for every
  stock, record and print material; real clouds grow with the
  crystals, so fast films should have wider ones than slow films,
  and print films narrower. No datasheet says by how much. The model
  is consistent with the one thing the sheets do say: a 6.5 µm cloud
  spreads light as a Gaussian of 2.1 µm, and the cores of the fitted
  MTFs, which contain the clouds, are 0.5 to 3.6 µm.
- The shape of a lens's MTF beyond its half-contrast point, its
  falling off towards the corners, focus through the depth of the
  three layers, and the lens a print is projected or looked at
  through.
- Grain past the edge of the frame. Blurs repeat the edge pixels, so
  the outermost two or three pixels carry more grain than the rest.
- The mean shift of a real print of a grainy negative. Its curve
  responds to the light at the scale of its own grain, so a grainy
  negative prints slightly differently from a smooth one of the same
  density. The size of this is not published; the model leaves it
  out.
- Grain as particles. At extreme magnification grain is not Gaussian
  and has structure (Newson et al. 2017 model it as a Boolean
  process); a spectrum lacks "the phase and density correlations
  required to create the appearance of individual grains" (Stephenson
  & Saunders 2007). The model reproduces the variance and the
  spectrum, not the look of single clouds below a few µm per pixel.
- The dependence of adjacency effects on modulation depth and mean
  density beyond what the two-pass development gives.
- Wavelength dependence of halation within a record, and multiple
  bounces.

## Sources

- B. Rajkowski, P. Nowak, Optica Applicata 29(3), 1999 (adjacency
  length on Kodak Gold).
- J. W. Coltman, "The Specification of Imaging Properties by Response
  to a Sine Wave Input", JOSA 44, 1954.
- Kodak US 5,246,823 (antihalation undercoat density); Kodak US
  5,288,715 (base refractive index).
- Kodak E-58, "Print Grain Index", 2000; P. J. Kane, R. E.
  Cookingham, IS&T PICS 1998.
- D. M. Dutton, "The Definition and Measurement of Granularity",
  EG&G L-998, 1970 (Selwyn's law and its limits).
- H. M. Graves, A. E. Saunders, "The Noise-Power Spectrum of Colour
  Negative Film with Incorporated Couplers", J. Photogr. Sci. 33(4),
  145-153, 1985 (the spectrum of dye clouds; not read: as Stephenson
  & Saunders quote it).
- I. Stephenson, A. Saunders, "Simulating Film Grain using the
  Noise-Power Spectrum", EG UK Theory and Practice of Computer
  Graphics, 2007 (the formula, the two diameters).
- T. Vitale, "Film Grain, Resolution and Fundamental Film
  Particles", v24, 2010 (dye-cloud sizes from Kodak H-1; secondary).
- H. Kiening, "4K+ Systems: Theory Basics for Motion Picture
  Imaging", ARRI, 2008 (the ARRISCAN's MTF).
- A. Newson, J. Delon, B. Galerne, "A Stochastic Film Grain Model for
  Resolution-Independent Rendering", Computer Graphics Forum 36(8),
  2017.
