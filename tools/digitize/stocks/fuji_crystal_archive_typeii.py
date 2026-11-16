"""Fujicolor Crystal Archive Paper Type II, Ref. No. AF3-190U2
(Fujifilm North America, PDF of 2012-08).

The bulletin prints no characteristic curves. Its two figures are
colour scans embedded as images (about 0.75 nm per pixel, strokes
3 px wide), traced by hue. The grid is hand-drawn: wavelength axes are
least-squares fits through the four 100 nm lines.
"""

import numpy as np
from PIL import Image

from digitize import (Axis, Page, RasterFigure, qa_dir, source, stock_dir,
                      write_csv)

ID = "fuji_crystal_archive_typeii"
PDF = source("fuji_af3-190u2_crystal_archive_typeii.pdf")

# Image objects on page 4. The sensitivity figure is stored as two
# strips, upper and lower half.
DYE_XREF = 13
SENSITIVITY_XREFS = (11, 12)

# A curve passing under another one is bridged for up to 12 px (9 nm)
BRIDGE = 12


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    page = Page(PDF, 3)
    out, qa = stock_dir(ID), qa_dir(ID)

    # ----------------------------------------------------------------
    # Spectral sensitivity: log10, relative. "0.0" is printed at the
    # bottom of the frame and a 1.0 bracket spans the two grid lines
    # above it.
    # ----------------------------------------------------------------

    strips = [np.asarray(page.image(xref)) for xref in SENSITIVITY_XREFS]
    fig = RasterFigure(
        Image.fromarray(np.vstack(strips)),
        x=Axis.fit([(101.05, 400), (230.50, 500), (360.50, 600),
                    (487.90, 700)]),
        y=Axis.fit([(390.11, 0.0), (266.50, 1.0), (143.50, 2.0)]),
    )

    # Inside the frame
    box = (71, 19, 520, 389)
    table = fig.resample(
        {
            "r": fig.trace_hue("red", box, bridge=BRIDGE),
            "g": fig.trace_hue("green", box, bridge=BRIDGE),
            "b": fig.trace_hue("blue", box, bridge=BRIDGE),
        },
        step=2,
    )
    write_csv(out / "sensitivity.csv", "wavelength_nm", table)
    fig.overlay(qa / "sensitivity.png", table)

    # ----------------------------------------------------------------
    # Spectral dye density: reflection density, each dye peaking
    # at 1.0
    # ----------------------------------------------------------------

    fig = RasterFigure(
        page.image(DYE_XREF),
        x=Axis.fit([(95.50, 400), (233.96, 500), (375.50, 600),
                    (515.86, 700)]),
        y=Axis.fit([(366.50, 0.0), (228.22, 0.5), (89.11, 1.0)]),
    )

    # Inside the frame
    box = (64, 23, 547, 366)
    table = fig.resample(
        {
            "cyan": fig.trace_hue("cyan", box, bridge=BRIDGE),
            "magenta": fig.trace_hue("magenta", box, bridge=BRIDGE),
            "yellow": fig.trace_hue("yellow", box, bridge=BRIDGE),
        },
        step=2,
    )
    write_csv(out / "dye_density.csv", "wavelength_nm", table)
    fig.overlay(qa / "dye_density.png", table)


if __name__ == "__main__":
    main()
