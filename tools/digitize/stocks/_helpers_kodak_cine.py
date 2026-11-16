"""Shared pieces of the Kodak motion-picture recipes.

Kodak's FrameMaker-era cine datasheets (H-1-xxxxt) flush a stroke
every ~128 segments, so one drawing may hold the tail of one curve
and the head of the next. `pieces` picks subpaths instead of whole
drawings. The granularity figures carry a hand-ticked logarithmic
σ_D axis that `Axis.fit` rejects: `fit_axis` takes a tolerance and
reports the residual it accepted.
"""

from __future__ import annotations

import numpy as np

from digitize import Axis, Page, Table


def pieces(page: Page, *refs: int | tuple[int, int]) -> list[np.ndarray]:
    """Polylines picked by drawing, or by `(drawing, subpath)`.

    A bare index takes every subpath of that drawing, in file order.
    """
    lines = []
    for ref in refs:
        if isinstance(ref, tuple):
            drawing, subpath = ref
            lines.append(page.polylines(drawing)[subpath])
        else:
            lines.extend(page.polylines(ref))

    return lines


def fit_axis(pairs: list[tuple[float, float]], log: bool = False,
             tolerance: float = 0.004) -> Axis:
    """`Axis.fit` with a chosen collinearity tolerance.

    `tolerance` is the largest tick residual allowed, as a fraction
    of the axis span (`Axis.fit` hard-codes 0.004). Raise it only
    for an axis whose printed ticks are themselves uneven, and quote
    the printed residual in `stock.toml`.
    """
    plot = np.array([p for p, _ in pairs], dtype=float)
    value = np.array([v for _, v in pairs], dtype=float)
    if log:
        value = np.log10(value)

    scale, offset = np.polyfit(value, plot, 1)
    residual = np.abs(scale * value + offset - plot).max()
    span = np.ptp(plot)
    if residual > tolerance * span:
        raise ValueError(
            f"ticks are not collinear: residual {residual:.2f} "
            f"over a span of {span:.1f}"
        )

    print(f"fit_axis: residual {residual:.2f} of {span:.1f} "
          f"({residual / abs(scale):.4f} axis units)")
    return Axis(float(scale), float(offset), log)


def scaled(table: Table, factor: float) -> Table:
    """The table with every column multiplied by `factor`."""
    return Table(table.x, {n: v * factor for n, v in table.columns.items()})


def camera_stops(log_h: Axis, ticks: list[tuple[float, float]]
                 ) -> tuple[float, float]:
    """Relate a "Camera Stops" axis to the log H axis it shares.

    `ticks` are `(plot_coordinate, stop)` pairs. Returns, and prints
    for `stock.toml`, `(zero_log_exposure, log_exposure_per_stop)`:
    log H at stop 0 (the normally exposed 18 % gray card) and the
    log H width of one stop as drawn.
    """
    stops = Axis.fit(ticks)
    zero = float(log_h.to_value(stops.to_plot(0.0)))
    per_stop = float(log_h.to_value(stops.to_plot(1.0))) - zero

    print(f"camera_stops: zero_log_exposure = {zero:.4f}, "
          f"log_exposure_per_stop = {per_stop:.4f}")
    return zero, per_stop
