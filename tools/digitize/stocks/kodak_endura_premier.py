"""Kodak Professional Endura Premier Paper, publication E-4070 (2017-12).

Three vector figures: characteristic and spectral-sensitivity curves
on page 4, spectral-dye-density curves on page 5.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

ID = "kodak_endura_premier"
PDF = source("e4070_endura_premier.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status A
    # reflection density. Frame corners are the -3.0/0.0 and 0.0/3.0
    # labels, the inner ticks are separate strokes.
    # ----------------------------------------------------------------

    page = Page(PDF, 3)
    fig = Figure(
        page,
        x=Axis.fit([(364.70, -3.0), (426.16, -2.0), (487.72, -1.0),
                    (549.20, 0.0)]),
        y=Axis.fit([(257.17, 0.0), (195.65, 1.0), (134.07, 2.0),
                    (72.55, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(8), "g": fig.curve(9), "b": fig.curve(10)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), grid every 50 nm
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(350.59, 250), (370.64, 300), (390.69, 350),
                    (410.75, 400), (430.80, 450), (450.85, 500),
                    (470.87, 550), (490.92, 600), (510.97, 650),
                    (531.03, 700), (551.08, 750)]),
        y=Axis.fit([(315.74, 2.0), (353.61, 1.0), (391.53, 0.0),
                    (429.41, -1.0), (467.33, -2.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(19), "g": fig.curve(18), "b": fig.curve(17)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: three dyes, each peaking at 1.0
    # ----------------------------------------------------------------

    page = Page(PDF, 4)
    fig = Figure(
        page,
        x=Axis.fit([(88.90, 400), (119.63, 450), (150.35, 500),
                    (181.08, 550), (211.81, 600), (242.54, 650),
                    (273.26, 700)]),
        y=Axis.fit([(234.87, 0.0), (198.02, 0.5), (161.19, 1.0),
                    (124.30, 1.5), (87.47, 2.0), (50.60, 2.5)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(15),
            "magenta": fig.curve(16),
            "yellow": fig.curve(17),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
