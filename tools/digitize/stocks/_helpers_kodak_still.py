"""Helpers shared by the Kodak still colour negative recipes."""

from __future__ import annotations

import numpy as np

from digitize import Figure


def reach_edges(fig: Figure, lines: list[np.ndarray], lo: float, hi: float,
                within: float = 0.5) -> list[np.ndarray]:
    """Move curve ends that touch the frame onto its edge.

    Kodak draws full-width curves up to the frame line, which is the
    axis limit. The path itself may stop a fraction of the line width
    short of it, and `Figure.resample` then drops the first or last
    grid point (400 or 700 nm). This is not extrapolation of the
    curve: the end vertex keeps its y and moves at most `within`.

    Args:
        fig: The calibrated figure the lines belong to.
        lines: Polylines of one curve, from `Figure.curve`.
        lo: Axis value at one frame edge, e.g. 400.
        hi: Axis value at the other frame edge, e.g. 700.
        within: Largest move in plot units. The default is half the
            1 pt stroke of the frame.

    Returns:
        Copies of `lines` with the touching end vertices moved.
    """
    edges = fig.x.to_plot(np.array([lo, hi], dtype=float))
    centre = edges.mean()
    out = [line.copy() for line in lines]

    for line in out:
        for end in (0, -1):
            for edge in edges:
                if abs(line[end, 0] - edge) > within:
                    continue

                # A hair past the edge, so the grid line is crossed
                line[end, 0] = edge + np.sign(edge - centre) * 1e-6

    return out
