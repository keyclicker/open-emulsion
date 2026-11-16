"""Write `data/stocks/<id>/model.toml`: the modelling choices.

Datasheets leave gaps: C-41 and Fuji sheets plot no per-dye spectra,
most give grain as one number or a Print Grain Index, some plot no
MTF, few name their antihalation layer. Each gap is filled by one
rule, applied to every stock the same way. This script is those
rules; the files it writes say which rule filled what.

    python3 tools/model/generate.py

Stocks whose datasheet leaves no gap get no file. A hand-written
`model.toml` (first line not "# Generated") is left alone.
"""

import tomllib
from pathlib import Path

STOCKS = Path(__file__).resolve().parents[2] / "data" / "stocks"

# Per-dye spectra come from the Vision3 stock of the same balance
DYE_DONOR = {
    "daylight": "kodak_vision3_250d_5207",
    "tungsten": "kodak_vision3_500t_5219",
}

# Kodak sheets without an MTF figure borrow Portra 400's
MTF_DONOR = "kodak_portra_400"

# Visual rms granularity (×1000, 48 µm, D-min + 1.0) of the measured
# Vision3 stocks, weighted as `Grain::visual` does:
# 50D 5.0, 250D 7.2, 200T 7.6, 500T 9.0. They follow
# rms = 5.0 · (speed / 50)^0.26, used where nothing else is known.
SPEED_LAW = (5.0, 50.0, 0.26)

# Kodak's Print Grain Index moves 100.8 units per decade of print
# granularity (Kane & Cookingham 1998), and print granularity is
# linear in negative granularity (Kodak E-58). PGI therefore ranks
# Kodak's stocks; the level is set by Portra 400 (PGI 37 at 4.4×)
# sitting on the speed law.
PGI_PER_DECADE = 100.8
PGI_ANCHOR = 37.0
PGI_ANCHOR_SPEED = 400.0

# Fuji quotes one rms figure, measured its own way: Eterna 500T and
# 250D both read 3.5 where Kodak's 500T and 250D read 9.0 and 7.2 by
# the curves above. Their geometric mean ratio converts Fuji's
# figure, assuming the competing stocks were equally grainy.
FUJI_RMS_FACTOR = 2.3


def speed_law(speed: float) -> float:
    """Visual rms granularity of a Kodak stock of this speed."""
    level, reference, exponent = SPEED_LAW
    return level * (speed / reference) ** exponent


def pgi_135(stock: dict) -> float | None:
    """Print Grain Index of a 4×6 in print from 135, if published."""
    table = stock.get("granularity", {}).get("print_grain_index", [])
    for row in table:
        if row.get("format") == "135" and row.get("print", "").startswith("4x6"):
            return row.get("pgi")
    return None


def model(stock: dict, folder: Path) -> list[str]:
    """Lines of one stock's `model.toml`, empty if it needs none."""
    lines: list[str] = []
    balance = stock.get("balance", "daylight")
    speed = float(stock.get("speed", 100))
    maker = stock["manufacturer"]

    def has_column(file: str, column: str) -> bool:
        path = folder / file
        return path.exists() and column in path.read_text().splitlines()[0].split(",")

    # ----------------------------------------------------------------
    # Dyes
    # ----------------------------------------------------------------

    if not has_column("dye_density.csv", "cyan"):
        lines += [
            "# The datasheet plots D-min and a midscale neutral, no per-dye",
            "# spectra: the dye shapes are those of the Vision3 stock of the",
            "# same balance, scaled and bent to reproduce this stock's own",
            "# midscale neutral.",
            f'dye_donor = "{DYE_DONOR[balance]}"',
            "",
        ]

    # ----------------------------------------------------------------
    # Sharpness
    # ----------------------------------------------------------------

    if not (folder / "mtf.csv").exists():
        lines += [
            "# No MTF figure in the datasheet.",
            f'mtf_donor = "{MTF_DONOR}"',
            "",
        ]

    # ----------------------------------------------------------------
    # Antihalation
    # ----------------------------------------------------------------

    if "antihalation" not in stock.get("base", {}):
        if stock.get("process") == "ECN-2":
            lines += [
                "# Not stated in the datasheet. ECN-2 camera films of this",
                "# generation carry a rem-jet backing.",
                'antihalation = "remjet"',
                "",
            ]
        else:
            lines += [
                "# Not stated in the datasheet. Still films carry no rem-jet:",
                "# an antihalation layer under the emulsion.",
                'antihalation = "dye_layer"',
                "",
            ]

    # ----------------------------------------------------------------
    # Grain
    # ----------------------------------------------------------------

    if not (folder / "granularity.csv").exists():
        published = stock.get("granularity", {}).get("rms")
        pgi = pgi_135(stock)

        if maker == "fuji" and published is not None:
            rms = FUJI_RMS_FACTOR * published
            why = [
                f"# Fuji publishes rms {published:g} by its own method; ×"
                f"{FUJI_RMS_FACTOR} puts it on",
                "# the scale of Kodak's granularity curves (Eterna against",
                "# Vision3 at equal speed).",
            ]
        elif pgi is not None:
            anchor = speed_law(PGI_ANCHOR_SPEED)
            rms = anchor * 10 ** ((pgi - PGI_ANCHOR) / PGI_PER_DECADE)
            why = [
                f"# Print Grain Index {pgi:g} (135, 4×6 in) against Portra 400's"
                f" {PGI_ANCHOR:g},",
                f"# at {PGI_PER_DECADE} units per decade of granularity; Portra 400"
                " sits on",
                "# the speed law of the measured Vision3 stocks.",
            ]
        else:
            rms = speed_law(speed)
            why = [
                "# No usable grain figure in the datasheet: the speed law of",
                "# the measured Vision3 stocks, rms = 5.0 · (speed / 50)^0.26.",
            ]

        lines += [
            "# Granularity curves (shape against density, split between the",
            "# records) are those of the Vision3 stock of the same balance,",
            "# scaled to this visual rms ×1000 at D-min + 1.0.",
            *why,
            f'grain_donor = "{DYE_DONOR[balance]}"',
            f"grain_rms = {rms:.1f}",
            "",
        ]

    return lines


def main() -> None:
    for folder in sorted(STOCKS.iterdir()):
        source = folder / "stock.toml"
        if not source.exists():
            continue

        stock = tomllib.loads(source.read_text())
        if stock["kind"] != "negative":
            continue

        target = folder / "model.toml"
        if target.exists() and not target.read_text().startswith("# Generated"):
            print(f"{folder.name}: hand-written, kept")
            continue

        lines = model(stock, folder)
        if not lines:
            target.unlink(missing_ok=True)
            continue

        header = [
            "# Generated by tools/model/generate.py. Modelling choices,",
            "# not datasheet values: see docs/papers.",
            "",
        ]
        target.write_text("\n".join(header + lines).rstrip() + "\n")
        print(f"{folder.name}: {len(lines)} lines")


if __name__ == "__main__":
    main()
