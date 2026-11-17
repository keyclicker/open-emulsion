# Sharpness, halation and grain

*open-emulsion research note 3*

## Summary

Three things happen in the plane of the film that a colour model
alone does not give: light spreads inside the emulsion, some of it
returns from the back of the base, and the image is made of grains.
All three have a physical scale in micrometres, so they depend on the
frame format and on how many pixels cover it. A recipe names the
format; the same film on Super 8 and on 6×7 differs by exactly this.

Sharpness and grain are taken from the datasheets. Halation's
geometry is exact; its strength is the one parameter here with no
measurement behind it.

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
constant. A pixel covering `p × p` µm of film therefore carries

```
σ_pixel = σ₄₈ · √(1810 µm² / p²)
```

At 6 µm per pixel (a 6000-pixel scan of a 36 mm frame) that is 7.1
times the published figure. The noise is independent between records
and between pixels: dye clouds are about a micrometre across, far
below a pixel. Only when pixels become smaller than a few micrometres
does the cloud size show; then the noise field is blurred to it.

Checked on rendered fields: the rms of a flat gray at 6 µm per pixel
equals the published curve scaled this way within 0.8 %, and
averaging over boxes of 2 to 32 pixels follows `1/√A` within 1 to
4 %.

![Rendered grain](figures/grain_fields.png)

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
its grainless colour at any pixel size, up to what the display clips:
within 0.5 % at 1.5, 6 and 140 µm per pixel, through a print and
through an inverted scan, on every channel the display clips on fewer
than 0.2 % of pixels
(`grain_leaves_the_mean_colour_alone_at_any_pixel_size` in
`crates/emulsion-core/tests/pipeline.rs`).

The print stock's own grain is added to the print's dye amounts the
same way.

### Two layers of grain

A print carries the negative's grain, multiplied by the print's
gamma of about 3, and its own. Kodak 2383's granularity is published;
it is fine in red and green and coarse in blue, where the eye does
not look. At 6 µm per pixel the print adds roughly as much noise as
the finest negative carries: mid-gray luminance noise goes from 17 %
to 22 % on Vision3 50D, and from 30 % to 34 % on 500T.

## What is not modelled

- The skew of grain in light. First-order grain is symmetric where
  real grain is not: transmittance cannot go below 0, and steep curves
  (a scan's inversion most) stretch the bright side of real grain.
  Where a pixel's rms approaches its mean, first-order grain is
  weaker than the real thing, and reaches below black, where the
  display clips it and the mean with it. That is the coarse blue grain
  of 2383 and of Vision3's blue record at pixels of a few µm: the blue
  of grays rises by a few per cent, that of colours with little blue
  by up to 30 % (the same test). Keeping the mean here too needs the
  grain's variance carried through the stages beside it.
- The mean shift of a real print of a grainy negative. Its curve
  responds to the light at the scale of its own grain, so a grainy
  negative prints slightly differently from a smooth one of the same
  density. The size of this is not published; the model leaves it
  out.
- Grain as particles. At extreme magnification grain is not Gaussian
  and has structure (Newson et al. 2017 model it as a Boolean process).
  The model reproduces its variance at every scale above a few µm.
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
- A. Newson, J. Delon, B. Galerne, "A Stochastic Film Grain Model for
  Resolution-Independent Rendering", Computer Graphics Forum 36(8),
  2017.
