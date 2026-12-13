# A spectral model of the negative–positive system, from datasheets

*open-emulsion research note 1*

## Summary

A colour photograph on film is two photographs: a negative, and a
print of that negative seen by a second emulsion (or a scanner). Each
step is spectral. The look of a stock is what its sensitivities, dyes
and curves do to light, twice.

Manufacturers publish enough to compute this. A datasheet gives the
spectral sensitivity of the three records, the spectral density of
the three dyes, and the density each record reaches for a given
exposure. This note describes a model that uses those measurements
directly, with wavelength as a variable from the scene to the screen,
and says exactly where it has to assume something the datasheet does
not state.

The chain:

```
scene RGB ──► spectrum ──► layer exposures ──► dye amounts
   (1)           (2)             (3)          (negative)
                                                  │
   display ◄── viewing ◄── print dyes ◄── what the print stock
     (6)         (5)                      or scanner sees   (4)
```

Sharpness, halation and grain act between (2) and (3) and are the
subject of [note 3](03-image-structure.md). Scanning replaces the
print stock in (4): [note 4](04-scanning.md). How well the result
agrees with numbers it was not built from: [note 5](05-validation.md).

## 1. From RGB to a spectrum

A camera pixel is three numbers; an emulsion integrates a spectrum.
Any reconstruction is a choice among metamers, so the choice should be
smooth, bounded like a surface colour, and, for scene-linear data,
*linear in brightness*: twice the light must give twice the exposure
with the same spectral shape.

We use the reflectance family of Jakob & Hanika (2019), a sigmoid of
a quadratic in wavelength:

```
ρ(λ) = S(c₀λ² + c₁λ + c₂),    S(v) = ½ + v / (2·√(1 + v²))
```

Their table indexes the three coefficients by full tristimulus, so
shape changes with brightness. We index by chromaticity only and need
a rule that picks one member per chromaticity.

**The rule that fails.** Fixing the peak of ρ (say 0.8) seems
natural. It has two solutions for warm colours: the smooth ramp one
expects, and a dim gray carrying a lobe beyond 700 nm, where the eye
sees almost nothing. The lobe costs no colour error and satisfies the
peak. Films whose red record keeps a floor of sensitivity out there
(Kodak Gold 200 plots one) then see ten times the red exposure. This
was found the hard way: skin went scarlet on one stock only.

**The rule we use.** Every chromaticity has a brightest possible
reflectance, its optimal colour (MacAdam's limit): a spectrum of
zeros and ones with at most two transitions. We give each
chromaticity the member of the family whose luminance is half that
limit. Luminance is prescribed, so nothing can hide where luminance
is not counted; white is a flat 50 % and saturated colours are
soft-edged bands. The factor ½ is a choice.

A pixel's light is then `k · ρ(λ) · L(λ)`: a surface of that colour
under the scene illuminant `L`. Input is adapted (Bradford) to
equal-energy white first, so a neutral pixel is exactly flat whatever
the input colour space, and the scene is relit by whatever the film
is balanced for: D55 for daylight stocks, a 3200 K Planckian for
tungsten ones. A different `L` reproduces a real mismatch: tungsten
film under daylight goes blue, a Wratten 85 (Kodak's published
density) brings it back.

Between scene and film sits a lens. Film is sensitive well into the
near UV; glass is not transparent there. We use the ISO 7589 standard
lens, which passes half the light at 385 nm.

## 2. Exposure

Each record `k` integrates the light with its spectral sensitivity:

```
H_k = ∫ ρ(λ) · L(λ) · T_lens(λ) · s_k(λ) dλ
```

Datasheets plot `log s_k` in absolute units (the reciprocal of the
exposure in erg/cm² that produces a stated density). Only the shape
is used. Each `s_k` is scaled so that the reference illuminant
exposes all three records equally: by construction, a neutral under
the light the film is balanced for sits on one point of the
datasheet's exposure axis for all three curves, which is how the
curves were measured.

Where does a metered mid gray sit on that axis? In order of
preference:

1. Where the datasheet marks it. Kodak's motion-picture sheets draw a
   camera-stop axis under the lux-second axis; stop 0 is the normal
   exposure.
2. Where Kodak's still-film sheets imply it: "a normally exposed and
   processed color negative" should read a stated red density on a
   gray card (0.77–0.87 for Portra 400). Reading that back through
   the red curve gives the exposure.
3. From the curves' own speed point. ISO 5800 reads a film's speed
   off its curves (0.15 above each minimum, `S = √2 / H_m`), and a
   meter set to `S` gives a gray card `10 / S` lux-seconds: together,
   mid gray sits `10/√2` above the speed-point exposure, whatever the
   units of the axis. Rule 2 agrees with this within 0.05 log H on
   current Kodak stocks. It is used instead of `10 / S` with the
   speed on the box because several Fuji sheets have exposure axes
   that are off by stops ([note 5](05-validation.md)).

## 3. From density curves to dye amounts

A characteristic curve is a densitometer reading: Status M for
negatives, Status A for prints (ISO 5-3). Each channel averages the
*transmittance* of the film with a spectral weight, so each reading
contains all three dyes plus the base. The curves are integral
densities; a spectral model needs the amount of each dye.

Let the film's spectral density be

```
D(λ) = D_min(λ) + a_c·ε_c(λ) + a_m·ε_m(λ) + a_y·ε_y(λ)
```

For every point of the exposure axis we solve (Newton, three
unknowns) for the amounts `a` whose `D(λ)`, read through the ISO 5-3
spectral products, gives the three published densities above their
minimum. The result is three curves of dye amount against log
exposure. One unit of a dye is scaled to read 1.0 in its own channel.

### The orange mask is already in the dye curves

A colour negative's couplers are coloured: unreacted, they form the
orange mask; where dye forms they are consumed. A model would seem to
need mask spectra and consumption rates, neither of which is
published.

It does not. Kodak's Vision3 sheets plot cyan, magenta and yellow
"dye" curves with the remark "D-mins subtracted", and the magenta
curve is *negative* below 455 nm. No dye has negative density: the
curve is dye formed minus mask destroyed. If so, the curves must sum
to the published midscale neutral minus the published D-min. They do:

```
midscale − D_min = 0.74·cyan + 0.70·magenta + 0.77·yellow
```

fits the Vision3 500T sheet with an rms residual of 0.004 D over
400–790 nm, the thickness of a plotted line.

![The published dyes sum to the published neutral](figures/unmixing_5219.png)

*Vision3 500T: published dye curves at their fitted amounts, their
sum over D-min, and the published midscale neutral (circles). Below,
the residual.*
 So `ε` above are net
spectra, `D_min` holds the full mask, and the model is linear in dye
amounts with no further assumption. (This is Hanson's 1952
description of integral masking, read off a 2015 datasheet.)

### Stocks without dye curves

Kodak's C-41 sheets and all Fuji negative sheets plot only D-min and
a midscale neutral. For these the dye *shapes* are borrowed from the
Vision3 stock of the same balance; three scale factors are fitted to
the stock's own midscale-minus-D-min, and what residual remains is
shared among the dyes in proportion to their density at each
wavelength, so the stock's published neutral is reproduced exactly.
This is the model's largest assumption about colour: a Fuji negative
is rendered with Kodak dye shapes bent to Fuji's neutral.
[Note 2](02-datasheets.md) lists which stocks this applies to.

### Beyond the plot

Datasheet curves end where the plot frame ends, typically 8 stops
over mid gray and still climbing. Past the last point the final slope
is continued and decays exponentially over one log unit. That
shoulder is a model.

## 4. Development: inhibition

Development is not point-wise. DIR couplers release an inhibitor in
proportion to dye formed; it diffuses and holds development back,
nearby and in the neighbouring layers. Two visible consequences:
edges gain contrast (adjacency effect), and a saturated colour, whose
other two layers release little inhibitor, develops more than the
same exposure inside a neutral (interimage effect).

The datasheet curves are measured on uniform neutral patches with all
of this in them. So the model must add inhibition without moving
neutrals:

```
a⁰   = f(log H)                         first pass: datasheet curves
I_k  = Σ_j C_kj · (G_σ ∗ a⁰_j)          inhibitor reaching record k
a_k  = f̃_k(log H_k − I_k)               second pass
```

`G_σ` is a Gaussian blur and `f̃` is derived from `f` so that a
uniform neutral gives back `f` exactly: `f̃_k(u − Σ_j C_kj f_j(u)) =
f_k(u)`.

The strength and range are not free. A published MTF curve that rises
above 100 % is this effect, and fitting it ([note 3](03-image-structure.md))
gives each record's neutral inhibition `m_k` (0.1 to 0.25) and the
diffusion length (17 to 46 µm for the Kodak stocks; a knife-edge
measurement on Kodak Gold gives 19.5 µm, Rajkowski & Nowak 1999).

What MTF cannot tell is how `m_k` divides between a layer and its
neighbours, because the test target is neutral. We assume the
inhibitor that travels tens of µm sideways crosses a film pack 20 µm
thick freely: a third of it lands in each record. A single-record
exposure then has a gamma `(1 − m/3)/(1 − m)` times the neutral one:
1.07 to 1.17 for the fitted stocks. Patents put working colour
negatives at 1.10 to 1.35 (Agfa US 4,830,954; Kodak US 6,696,232), so
this is the cautious end, and `film.interimage` moves it.

## 5. Printing

The print stock sees the negative through the printer's light:

```
P_k = ∫ L_printer(λ) · 10^(−D_neg(λ)) · s′_k(λ) dλ
```

This integral is what the trade calls printing density, and it is why
a negative's "colour" is undefined until something looks at it. The
mask spectra, the dyes' unwanted absorptions and the print stock's
sensitivities meet here and nowhere else.

`L_printer` is published: SMPTE ST 2065-2 tabulates the lamphouse of
a Bell & Howell Model C additive printer behind a Wratten 2B, the
light Academy Printing Density is defined with. For paper we use a
3000 K halogen lamp.

A lab does not use absolute exposures; it times the printer until a
reference patch prints to an aim. We do the same. The reference is a
16 % gray (Kodak's LAD patch) exposed normally. The aim is a *visual*
neutral of density 1.0 for print film (0.75 for paper): the dye
amounts whose spectrum, under the viewing light, has that light's own
chromaticity at a tenth of its luminance. Three exposure offsets, one
per print record, put the reference there. Printer points (0.025 log
E each, 12 to the stop) move it.

The print's own curves and dyes come from its datasheet by the method
of section 3, with Status A in place of Status M. A contact print is
the size of the negative, so the print stock's own scatter and grain
(both published for Kodak's print films) are applied at the same
scale: scatter to the light the print sees, grain to its dye amounts.
Paper is printed through an enlarging lens and a scan is made through
the scanner's: either softens the light the positive sees.
Grain changes no mean short of the display's clip: it travels beside
the image, through each stage's derivative
([note 3](03-image-structure.md)).

## 6. Viewing

A print film is projected by a xenon lamp (a measured projector
spectrum; SMPTE 196M asks for 5400 K), a paper is seen under D50.
The light through the print's dyes, weighted by the CIE 1931 colour
matching functions, is the colour on the screen. Two conventions turn
it into display values:

- White. The viewer is adapted to the screen. The clear base of the
  print (or the paper white) maps to display white by default; the
  open gate is the alternative. Chromaticity is adapted from the
  viewing light to the display white (Bradford).
- Black. A cinema screen has stray light: SMPTE 196M allows 0.16 to
  0.25 % of open gate. Print D-max above 2.7 is not visible in a
  theatre, and the default flare of 0.2 % keeps it from being visible
  here.

A print film timed to LAD puts mid gray near 10 % of white, where the
ACES output transforms also put it: dark, and right for a dark
surround.

![Tone curves of eight looks](figures/tone_curves.png)

*Gray scales through eight looks. Print films share a long shoulder
and a black set by flare; paper is brighter and reaches white three
stops over gray; an inverted scan follows the scene until the film's
toe.*

![ColorChecker through four looks](figures/colorchecker_looks.png)

*Each patch: the scene above the diagonal, the look below.*

## What is not modelled

- Push and pull processing. Portra 800's sheet prints pushed curves;
  they are digitized and unused.
- Reciprocity failure, latent-image keeping, lens flare.
- Adjacency and interimage effects in the print stock, and any
  departure of mask consumption from proportionality.
- Paper as a layer on a scattering base (Williams–Clapper). Paper
  datasheets plot reflection densities; they are used as plotted.

## Sources

- W. Jakob, J. Hanika, "A Low-Dimensional Function Space for
  Efficient Spectral Upsampling", Computer Graphics Forum 38(2), 2019.
- D. L. MacAdam, "Maximum Visual Efficiency of Colored Materials",
  JOSA 25, 1935.
- W. T. Hanson, "Color Negative and Color Positive Film for Motion
  Picture Use", J. SMPTE 58, 1952.
- ISO 5-3, spectral conditions for densitometry (Status M, Status A).
- ISO 7589, illuminants for sensitometry (standard lens).
- SMPTE ST 2065-2:2020, Academy Printing Density (printer lamphouse).
- SMPTE 196M-2003, screen luminance and viewing conditions.
- Kodak H-61, H-61A, H-61B, Laboratory Aim Density.
- B. Rajkowski, P. Nowak, "Numerical investigation of sharpness in
  photographic layers containing DIR compounds", Optica Applicata
  29(3), 1999.
- Agfa US 4,830,954; Kodak US 6,696,232 (interimage magnitudes).
- Kodak and Fujifilm datasheets: each stock's `stock.toml` names its
  publication, URL and checksum.
