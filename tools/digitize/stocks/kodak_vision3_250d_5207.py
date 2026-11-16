"""Kodak Vision3 250D Color Negative Film 5207 / 7207, H-1-5207.

The current sheet (H-1-5207, 2026-03) embeds its figures as bitmaps.
The H-1-5207t revision of 2015-07 has them as vector art, read here
from a retailer's copy of Kodak's file (kodak.com no longer has it):
MTF on page 3, granularity, sensitometry and spectral sensitivity on
page 4, dye density on page 5.
"""

from digitize import Axis, Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_kodak_cine import camera_stops, pieces, scaled

ID = "kodak_vision3_250d_5207"
PDF = source(
    "h15207t_2015-07_wittner_"
    "KODAK_VISION3_250D_Color_Negative_Film_5207_7207.pdf"
)


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # MTF: log-log, cycles/mm vs response (%)
    # ----------------------------------------------------------------

    page = Page(PDF, 2)
    fig = Figure(
        page,
        x=Axis.fit([(360.73, 1), (382.69, 2), (395.52, 3), (404.60, 4),
                    (411.67, 5), (417.48, 6), (422.35, 7), (426.56, 8),
                    (430.31, 9), (433.63, 10), (455.59, 20), (468.42, 30),
                    (477.50, 40), (484.57, 50), (490.38, 60), (495.25, 70),
                    (499.46, 80), (503.21, 90), (506.53, 100),
                    (528.49, 200), (541.32, 300), (550.41, 400),
                    (557.48, 500), (563.28, 600)], log=True),
        y=Axis.fit([(489.36, 1), (469.35, 2), (457.67, 3), (449.35, 4),
                    (442.88, 5), (437.66, 6), (433.19, 7), (429.34, 8),
                    (425.90, 9), (422.87, 10), (402.86, 20), (391.18, 30),
                    (382.86, 40), (376.39, 50), (371.17, 60), (366.70, 70),
                    (362.85, 80), (359.41, 90), (356.38, 100),
                    (336.38, 200)], log=True),
    )

    # Labelled B, G, R from the top; the 500T sheet has R, G, B
    table = fig.resample(
        {"r": fig.curve(46), "g": fig.curve(45), "b": fig.curve(44)},
        per_decade=20,
    )
    write_csv(out / "mtf.csv", "cycles_per_mm", table)
    fig.overlay(qa / "mtf.png", table)

    page = Page(PDF, 3)

    # ----------------------------------------------------------------
    # Sensitometric curves: log H (lux-seconds) vs Status M density.
    # A log H tick every two camera stops.
    # ----------------------------------------------------------------

    log_h = Axis.fit([(357.07, -3.7), (380.11, -3.1), (403.20, -2.5),
                      (426.24, -1.9), (449.33, -1.3), (472.42, -0.7),
                      (495.46, -0.1), (518.55, 0.5), (541.59, 1.1)])
    camera_stops(
        log_h,
        [(357.07, -8), (368.57, -7), (380.11, -6), (391.66, -5),
         (403.20, -4), (414.75, -3), (426.24, -2), (437.79, -1),
         (449.33, 0), (460.88, 1), (472.42, 2), (483.92, 3), (495.46, 4),
         (507.00, 5), (518.55, 6), (530.09, 7), (541.59, 8)],
    )

    fig = Figure(
        page,
        x=log_h,
        y=Axis.fit([(309.72, 0.0), (248.22, 1.0), (186.73, 2.0),
                    (125.23, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(74), "g": fig.curve(72), "b": fig.curve(73)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)

    # ----------------------------------------------------------------
    # Diffuse rms granularity: σ_D (log axis, right) vs log relative
    # exposure, and the density curves it is read against
    # ----------------------------------------------------------------

    log_rel = Axis.fit([(67.22, 0.0), (104.15, 1.0), (141.08, 2.0),
                        (177.95, 3.0), (214.89, 4.0), (251.81, 5.0)])

    # Each σ_D tick is a pair of lines 0.46 pt apart: their centres
    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(347.51, 0.001), (330.03, 0.002), (319.82, 0.003),
                    (312.55, 0.004), (306.93, 0.005), (302.34, 0.006),
                    (298.48, 0.007), (295.08, 0.008), (292.13, 0.009),
                    (289.45, 0.01), (271.97, 0.02), (261.76, 0.03),
                    (254.56, 0.04), (248.93, 0.05), (231.46, 0.10)],
                   log=True),
    )
    table = fig.resample(
        {
            "r": pieces(page, (6, 2)),
            "g": pieces(page, (6, 1)),
            "b": pieces(page, (6, 0)),
        },
        step=0.02,
    )
    write_csv(out / "granularity.csv", "log_exposure", scaled(table, 1000))
    fig.overlay(qa / "granularity.png", table)

    fig = Figure(
        page,
        x=log_rel,
        y=Axis.fit([(347.54, 0.0), (335.23, 0.2), (322.93, 0.4),
                    (310.62, 0.6), (298.39, 0.8), (286.08, 1.0),
                    (273.77, 1.2), (261.47, 1.4), (249.16, 1.6),
                    (236.86, 1.8), (224.55, 2.0), (212.24, 2.2),
                    (200.00, 2.4), (187.70, 2.6), (175.39, 2.8),
                    (163.09, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(5), "g": fig.curve(4), "b": fig.curve(3)},
        step=0.02,
    )
    write_csv(out / "granularity_density.csv", "log_exposure", table)
    fig.overlay(qa / "granularity_density.png", table)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10 of 1 / (erg/cm²), 0.2 above D-min
    # ----------------------------------------------------------------

    fig = Figure(
        page,
        x=Axis.fit([(352.70, 250), (372.74, 300), (392.79, 350),
                    (412.84, 400), (432.89, 450), (452.98, 500),
                    (473.03, 550), (493.08, 600), (513.13, 650),
                    (533.17, 700), (553.22, 750)]),
        y=Axis.fit([(669.70, 0.0), (631.76, 1.0), (593.87, 2.0),
                    (555.93, 3.0), (518.00, 4.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(91), "g": fig.curve(90), "b": fig.curve(89)},
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: dyes, midscale neutral, minimum density
    # ----------------------------------------------------------------

    page = Page(PDF, 4)
    fig = Figure(
        page,
        x=Axis.fit([(78.26, 400), (124.33, 500), (170.46, 600),
                    (216.53, 700), (262.65, 800)]),
        y=Axis.fit([(354.81, -0.2), (336.36, 0.0), (317.99, 0.2),
                    (299.54, 0.4), (281.10, 0.6), (262.72, 0.8),
                    (244.28, 1.0), (225.84, 1.2), (207.40, 1.4),
                    (189.02, 1.6), (170.58, 1.8)]),
    )
    table = fig.resample(
        {
            "cyan": fig.curve(26),
            "magenta": fig.curve(25),
            "yellow": fig.curve(24),
            "dmin": fig.curve(28),
            "midscale": fig.curve(27),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
