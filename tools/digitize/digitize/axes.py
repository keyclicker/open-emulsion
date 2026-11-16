"""Axes: the map between plot coordinates and printed values."""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np

# Largest tick residual `Axis.fit` accepts, as a fraction of the span
# of the ticks
PLOTTED = 0.004     # a figure plotted by software: catches a misread tick
HAND_DRAWN = 0.02   # a grid redrawn by hand in a drawing program


@dataclass(frozen=True)
class Axis:
    """Affine map between a plot coordinate and an axis value.

    The plot coordinate is PDF points (vector) or pixels (raster).
    A log axis is affine in log10(value).

    Attributes:
        scale: Plot units per value unit (per decade if log).
        offset: Plot coordinate of value 0 (of value 1 if log).
        log: The axis is logarithmic.
        residual: Worst tick off the fitted line, in axis units
            (decades if log). Quote it in `stock.toml` when a grid
            is uneven.
    """

    scale: float
    offset: float
    log: bool = False
    residual: float = 0.0

    @staticmethod
    def fit(pairs: list[tuple[float, float]], log: bool = False,
            tolerance: float = PLOTTED) -> Axis:
        """Least-squares axis through `(plot_coordinate, value)` ticks.

        Pass every tick you can read, not just two: a mislabeled or
        misread tick then shows up as a residual and raises. On a
        hand-drawn grid the fit averages the unevenness out; reading
        from line to line instead would kink the curve at every line.

        Args:
            pairs: `(plot_coordinate, value)` of every printed tick.
            log: Fit in log10(value).
            tolerance: Largest accepted residual, as a fraction of
                the span of the ticks. `HAND_DRAWN` for a grid that
                is itself uneven; a larger number only with a comment
                saying what is printed.

        Raises:
            ValueError: A tick is further off the line than that.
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
                f"over a span of {span:.1f} ({residual / span:.4f} of "
                f"it, tolerance {tolerance})"
            )

        return Axis(float(scale), float(offset), log,
                    float(residual / abs(scale)))

    def to_plot(self, value):
        """Axis value → plot coordinate."""
        value = np.asarray(value, dtype=float)
        if self.log:
            value = np.log10(value)
        return self.scale * value + self.offset

    def to_value(self, plot):
        """Plot coordinate → axis value."""
        value = (np.asarray(plot, dtype=float) - self.offset) / self.scale
        return 10.0**value if self.log else value


def camera_stops(log_h: Axis, ticks: list[tuple[float, float]]
                 ) -> tuple[float, float]:
    """Relate a "Camera Stops" axis to the log H axis it shares.

    Prints the result: it goes into `stock.toml`.

    Args:
        log_h: The calibrated log exposure axis.
        ticks: `(plot_coordinate, stop)` of every camera-stop tick.

    Returns:
        `(zero_log_exposure, log_exposure_per_stop)`: log H at stop 0
        (the normally exposed 18 % gray card) and the log H width of
        one stop as drawn.
    """
    stops = Axis.fit(ticks)
    zero = float(log_h.to_value(stops.to_plot(0.0)))
    per_stop = float(log_h.to_value(stops.to_plot(1.0))) - zero

    print(f"camera_stops: zero_log_exposure = {zero:.4f}, "
          f"log_exposure_per_stop = {per_stop:.4f}")
    return zero, per_stop
