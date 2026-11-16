"""Lift curves out of datasheet figures.

A figure is a set of drawings (vector) or pixels (raster) plus two
calibrated axes. Curves are resampled in plot space onto the uniform
grids of `data/README.md` and written as CSV. Every figure gets an
overlay image so a human (or an agent) can check the result against
the page.

Typical recipe:

    page = Page(source("e4050_portra_400.pdf"), 3)
    page.dump()                      # find drawings and labels
    page.ticks()                     # find tick and grid lines

    fig = Figure(
        page,
        x=Axis.fit([(81.2, -4.0), (118.0, -3.0), (265.6, 1.0)]),
        y=Axis.fit([(287.4, 0.0), (149.0, 3.0)]),
    )
    table = fig.resample(
        {"r": fig.curve(38), "g": fig.curve(37), "b": fig.curve(36)},
        step=0.02,
    )
    write_csv(stock_dir(ID) / "curves.csv", "log_exposure", table)
    fig.overlay(qa_dir(ID) / "curves.png", table)

Modules:

    paths    where PDFs are read and CSVs and overlays are written
    axes     `Axis`: plot coordinate ↔ printed value
    plot     `Plot`: resampling and the QA convention, shared
    vector   `Page`, `Figure`: curves as the paths in the PDF
    raster   `RasterFigure`: curves traced from pixels
    table    `Table`, `write_csv`
"""

from .axes import HAND_DRAWN, PLOTTED, Axis, camera_stops
from .paths import (DATA, REPO, SCRATCH, SOURCES, qa_dir, reference_dir,
                    sha256, source, stock_dir)
from .plot import PALETTE, Plot
from .raster import HUES, RasterFigure
from .table import Table, write_csv
from .vector import Figure, Page

__all__ = [
    "DATA",
    "HAND_DRAWN",
    "HUES",
    "PALETTE",
    "PLOTTED",
    "REPO",
    "SCRATCH",
    "SOURCES",
    "Axis",
    "Figure",
    "Page",
    "Plot",
    "RasterFigure",
    "Table",
    "camera_stops",
    "qa_dir",
    "reference_dir",
    "sha256",
    "source",
    "stock_dir",
    "write_csv",
]
