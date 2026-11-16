"""Kodak Professional Portra Endura Paper, publication E-4021 (2009-09).

E-4021 covers Portra Endura and Supra Endura: one figure of
characteristic curves per paper (page 7), one set of spectral
sensitivity and dye density curves for both (page 8). All vector.
`write_paper` writes one of the two stocks; `kodak_supra_endura` calls
it with its own figure.
"""

from dataclasses import dataclass

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

ID = "kodak_portra_endura"
PDF = source("e4021_portra_supra_endura.pdf")


@dataclass(frozen=True)
class Characteristic:
    """One characteristic-curve figure on page 7 of E-4021.

    Each curve is a run of 19 consecutive drawings, one per plotted
    0.15 log H interval; `r`, `g`, `b` are the first of each run.
    """

    x: Axis
    y: Axis
    r: int
    g: int
    b: int


# The frame carries the -3.0 / 0.0 and 0.0 / 3.0 labels, the inner
# ticks are separate strokes.
PORTRA = Characteristic(
    x=Axis.fit([(374.19, -3.0), (436.15, -2.0), (497.96, -1.0),
                (558.70, 0.0)]),
    y=Axis.fit([(270.84, 0.0), (210.40, 1.0), (148.59, 2.0),
                (86.34, 3.0)]),
    r=24, g=43, b=62,
)


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    write_paper(ID, PORTRA)


def write_paper(stock_id: str, characteristic: Characteristic) -> None:
    """Write the CSVs and overlays of one of the E-4021 papers."""
    out, qa = stock_dir(stock_id), qa_dir(stock_id)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status A
    # reflection density
    # ----------------------------------------------------------------

    page = Page(PDF, 6)
    fig = Figure(page, x=characteristic.x, y=characteristic.y)
    table = fig.resample(
        {name: fig.curve(*range(first, first + 19))
         for name, first in (("r", characteristic.r),
                             ("g", characteristic.g),
                             ("b", characteristic.b))},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), grid every 50 nm
    # ----------------------------------------------------------------

    page = Page(PDF, 7)
    fig = Figure(
        page,
        x=Axis.fit([(74.10, 250), (94.19, 300), (114.29, 350),
                    (134.39, 400), (154.48, 450), (174.58, 500),
                    (194.67, 550), (214.77, 600), (234.87, 650),
                    (254.96, 700), (274.62, 750)]),
        y=Axis.fit([(369.20, 2.0), (407.08, 1.0), (444.94, 0.0),
                    (520.68, -2.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(34), "g": fig.curve(35), "b": fig.curve(36)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: three dyes, each peaking near 1.0
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.44, 400), (112.11, 450), (142.79, 500),
                    (173.39, 550), (204.07, 600), (234.74, 650),
                    (265.42, 700)]),
        y=Axis.fit([(297.52, 0.0), (260.67, 0.5), (223.76, 1.0),
                    (186.90, 1.5), (149.99, 2.0), (113.13, 2.5)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(26),
            "magenta": fig.curve(25),
            "yellow": fig.curve(24),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
