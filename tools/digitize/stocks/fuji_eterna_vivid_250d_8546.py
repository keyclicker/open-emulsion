"""Fujicolor Negative Film ETERNA Vivid 250D, 8546 / 8646.

Only the characteristic curves were found: FUJIFILM MOTION PICTURE
FILM MANUAL, Ref. No. KB-1101E (2011-02), p. 37 (PDF page 20), vector,
text labels.
"""

import math

from digitize import Figure, Page, qa_dir, source, stock_dir, write_csv

from stocks._helpers_fuji_neg import fit_axis, report

ID = "fuji_eterna_vivid_250d_8546"
MANUAL = source("fuji_motion_picture_film_manual_2011.pdf")

# The exposure axis is printed in camera stops
STOP = math.log10(2.0)


def main() -> None:
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Characteristic curves: camera stops (-6..6) vs Status M density.
    # Written as relative log exposure, 0 = camera stop 0.0.
    # ----------------------------------------------------------------

    fig = Figure(
        Page(MANUAL, 19),
        x=fit_axis([(278.64, -6 * STOP), (291.05, -5 * STOP),
                    (303.47, -4 * STOP), (315.89, -3 * STOP),
                    (328.30, -2 * STOP), (340.72, -1 * STOP),
                    (353.14, 0 * STOP), (365.56, 1 * STOP),
                    (377.98, 2 * STOP), (390.39, 3 * STOP),
                    (402.81, 4 * STOP), (415.23, 5 * STOP),
                    (427.65, 6 * STOP)], name="curves.x"),
        y=fit_axis([(209.13, 0.0), (188.31, 0.5), (167.48, 1.0),
                    (146.65, 1.5), (125.82, 2.0), (104.99, 2.5),
                    (84.16, 3.0)], name="curves.y"),
    )
    table = fig.resample(
        {"r": fig.curve(16), "g": fig.curve(15), "b": fig.curve(14)},
        step=0.02,
    )
    write_csv(out / "curves.csv", "log_exposure", table)
    fig.overlay(qa / "curves.png", table)
    report(table, "curves")


if __name__ == "__main__":
    main()
