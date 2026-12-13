# Research notes

What open-emulsion computes, why, and how far to trust it.

| Note | Question it answers |
| --- | --- |
| [1. A spectral model of the negative–positive system](01-spectral-model.md) | What is computed between scene and screen, and what each step assumes |
| [2. Datasheets as data](02-datasheets.md) | Where the curves come from, what the sheets omit, and the rule that fills each gap |
| [3. Sharpness, halation and grain](03-image-structure.md) | How the film's spatial behaviour follows from published MTF and granularity, and what a scanner's or enlarger's lens does to it |
| [4. The colour science of scanning a negative](04-scanning.md) | Why a scan and a print of one negative differ, and how a scan is inverted |
| [5. Checks against numbers the model was not built from](05-validation.md) | Where it agrees with Kodak, the Academy and ISO, and where it does not |

Short on time: read the summary of note 1 and section 2 of note 5.

Every figure is drawn from the code:

```sh
cargo run --release -p emulsion-core --example experiments
(cd tools/figures && uv run python plot.py)
```

## Conventions

- "Measured" means read from a publication named next to the data.
  "Model" and "assumption" mean exactly that; each one is stated
  where it is used and listed in `data/stocks/<id>/model.toml`.
- Densities are base-10. Exposure is in log₁₀ lux-seconds where a
  datasheet gives it, relative otherwise.
- r, g, b are the red-, green- and blue-sensitive records, which
  form cyan, magenta and yellow dye.
