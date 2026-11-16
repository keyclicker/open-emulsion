"""Kodak Ektacolor Edge Paper, publication E-7020 (2019-04).

Three vector figures: characteristic and spectral-dye-density curves
on page 3, spectral-sensitivity curves on page 4.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

ID = "kodak_ektacolor_edge"
PDF = source("e7020_ektacolor_edge.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux seconds) vs Status A
    # reflection density. Each curve is a run of consecutive drawings.
    # The 0.0 / 4.0 and -4.00 / 1.00 ends are the thin frame lines
    # the ticks are spaced on.
    # ----------------------------------------------------------------

    page = Page(PDF, 2)
    fig = Figure(
        page,
        x=Axis.fit([(368.18, -4.0), (405.60, -3.0), (443.09, -2.0),
                    (480.50, -1.0), (517.99, 0.0), (555.41, 1.0)]),
        y=Axis.fit([(269.73, 0.0), (224.14, 1.0), (178.55, 2.0),
                    (132.96, 3.0), (87.37, 4.0)]),
    )
    table = fig.resample(
        {
            "r": fig.curve(*range(3, 18)),
            "g": fig.curve(*range(43, 55)),
            "b": fig.curve(*range(30, 43)),
        },
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: three dyes, each peaking at 1.0
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(367.41, 400), (398.14, 450), (428.86, 500),
                    (459.59, 550), (490.32, 600), (521.05, 650),
                    (551.77, 700)]),
        y=Axis.fit([(514.94, 0.0), (478.09, 0.5), (441.26, 1.0),
                    (404.37, 1.5), (367.54, 2.0), (330.67, 2.5)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(70),
            "magenta": fig.curve(71),
            "yellow": fig.curve(72),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), grid every 50 nm
    # ----------------------------------------------------------------

    page = Page(PDF, 3)
    fig = Figure(
        page,
        x=Axis.fit([(73.60, 250), (93.70, 300), (113.79, 350),
                    (133.89, 400), (153.99, 450), (174.08, 500),
                    (194.18, 550), (214.28, 600), (234.37, 650),
                    (254.47, 700), (274.13, 750)]),
        y=Axis.fit([(101.07, 2.0), (138.94, 1.0), (176.80, 0.0),
                    (214.67, -1.0), (252.54, -2.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(28), "g": fig.curve(27), "b": fig.curve(26)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)


if __name__ == "__main__":
    main()
