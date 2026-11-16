"""Kodak Professional Supra Endura Paper, publication E-4021 (2009-09).

Shares its publication, and its spectral figures, with Portra Endura:
see `kodak_portra_endura`.
"""

from digitize import Axis

from stocks.kodak_portra_endura import Characteristic, write_paper

ID = "kodak_supra_endura"

# The "-1.0" tick and label of this figure are drawn at x = 508.78,
# 15 pt (0.25 log H) off the scale set by the frame (-3.0 and 0.0) and
# the -2.0 tick, in the 2008 revision too. It is left out of the fit.
SUPRA = Characteristic(
    x=Axis.fit([(370.40, -3.0), (432.81, -2.0), (554.91, 0.0)]),
    y=Axis.fit([(523.72, 0.0), (462.87, 1.0), (400.96, 2.0),
                (339.21, 3.0)]),
    r=86, g=113, b=132,
)


def main() -> None:
    """Write the stock's CSVs and QA overlays."""
    write_paper(ID, SUPRA)


if __name__ == "__main__":
    main()
