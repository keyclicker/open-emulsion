"""Kodak Professional Portra 400, publication E-4050 (2016-02).

All four figures are vector art on page 4.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

ID = "kodak_portra_400"
PDF = source("e4050_portra_400.pdf")


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: log H (lux-seconds) vs Status M density
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(81.2, -4.0), (118.0, -3.0), (154.9, -2.0),
                    (191.9, -1.0), (228.7, 0.0), (265.6, 1.0)]),
        y=Axis.fit([(287.4, 0.0), (241.3, 1.0), (195.1, 2.0),
                    (149.0, 3.0), (102.9, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(38), "g": fig.curve(37), "b": fig.curve(36)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(76.2, 250), (96.2, 300), (136.4, 400), (176.5, 500),
                    (216.5, 600), (256.7, 700), (276.7, 750)]),
        y=Axis.fit([(494.6, 0.0), (456.7, 1.0), (418.8, 2.0),
                    (380.9, 3.0), (343.1, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(54), "g": fig.curve(55), "b": fig.curve(53)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: only D-min and midscale neutral are given
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(357.1, 400), (387.9, 450), (418.7, 500), (449.4, 550),
                    (480.2, 600), (511.0, 650), (541.8, 700)]),
        y=Axis.fit([(288.1, 0.0), (251.2, 0.5), (214.3, 1.0),
                    (177.5, 1.5), (140.6, 2.0), (103.7, 2.5)]),
    )
    table = fig.resample(
        {"dmin": fig.curve(69), "midscale": fig.curve(68)},
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(348.4, 1), (370.5, 2), (399.6, 5), (421.6, 10),
                    (443.6, 20), (472.7, 50), (494.7, 100), (516.7, 200)],
                   log=True),
        y=Axis.fit([(511.2, 1), (489.6, 2), (460.9, 5), (439.2, 10),
                    (417.5, 20), (388.9, 50), (367.1, 100), (345.4, 200)],
                   log=True),
    )
    table = fig.resample(
        {"r": fig.curve(116), "g": fig.curve(115), "b": fig.curve(114)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)


if __name__ == "__main__":
    main()
