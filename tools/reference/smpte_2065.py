"""Academy Printing Density (APD), from SMPTE ST 2065-2:2020.

SMPTE publishes the ACES documents openly at pub.smpte.org. The 2020
edition ships its two tables as CSV elements inside the publication
zip: the spectral responsivities Π_APD and the influx spectrum S_APD
(a Bell & Howell Model C printer lamp house with a Wratten 2B).

The 2012 edition prints the same tables in its annexes; the run ends
by comparing the two editions cell by cell.

The ADX → ACES "unbuild" constants are not spectral data: they are
quoted in `index.toml` from the Academy CTL fetched below.
"""

import io
import re
import zipfile

import pymupdf

from common import fetch, plain, write_csv

PUB = "https://pub.smpte.org/doc/st2065-2/"
EDITION_2020 = PUB + "20200527-pub/st2065-2-20200527-pub.zip"
EDITION_2012 = PUB + "20120312-pub/st2065-2-2012.pdf"

UNBUILD_CTL = (
    "https://raw.githubusercontent.com/ampas/aces-dev/v1.3/"
    "transforms/ctl/csc/ADX/ACEScsc.Academy.ADX10_to_ACES.ctl"
)

# element inside the zip → (output CSV, columns, pages of the same
# table in the 2012 PDF, zero-based)
ELEMENTS = {
    "st2065-2a-2020.csv": (
        "smpte_2065_2_apd.csv",
        "wavelength_nm,r,g,b",
        range(7, 10),  # Table A.1
    ),
    "st2065-2b-2020.csv": (
        "smpte_2065_2_influx.csv",
        "wavelength_nm,power",
        range(11, 13),  # Table B.1
    ),
}


def elements(publication) -> dict[str, str]:
    """Text of the CSV elements: a zip nested in the publication zip."""
    with zipfile.ZipFile(publication) as outer:
        inner_name = next(n for n in outer.namelist() if n.endswith(".zip"))
        inner = zipfile.ZipFile(io.BytesIO(outer.read(inner_name)))

        return {name: inner.read(name).decode() for name in ELEMENTS}


def data_rows(text: str, width: int) -> list[list[str]]:
    """Rows of a CSV element that start with a wavelength."""
    rows = []
    for line in text.splitlines():
        cells = [cell.strip() for cell in line.split(",")][:width]
        if cells[0].isdigit():
            rows.append([cells[0], *(plain(c) for c in cells[1:])])

    return rows


def printed_table(pdf, pages: range, width: int) -> dict[int, list[float]]:
    """A table of the 2012 edition, read from the text of `pages`.

    The annex tables are set in several column groups per page; every
    run of `width` numbers that starts with a 3-digit wavelength and
    continues with decimals is one row.
    """
    doc = pymupdf.open(pdf)
    text = "\n".join(doc[number].get_text() for number in pages)
    numbers = re.findall(r"(?<![\w.])\d+(?:\.\d+)?(?![\w.])", text)

    table: dict[int, list[float]] = {}
    i = 0
    while i <= len(numbers) - width:
        head, *values = numbers[i:i + width]

        if re.fullmatch(r"\d{3}", head) and all("." in v for v in values):
            table[int(head)] = [float(v) for v in values]
            i += width
        else:
            i += 1

    return table


def compare_editions(name: str, rows: list[list[str]],
                     printed: dict[int, list[float]]) -> None:
    """The 2020 CSV must equal the 2012 printed table, cell by cell."""
    if sorted(printed) != [int(row[0]) for row in rows]:
        raise ValueError(f"{name}: the editions cover different wavelengths")

    worst = max(
        abs(float(cell) - old)
        for row in rows
        for cell, old in zip(row[1:], printed[int(row[0])])
    )
    if worst > 1e-9:
        raise ValueError(f"{name}: editions differ by {worst}")
    print(f"check  {name}: equals ST 2065-2:2012 in all {len(rows)} rows")


def main() -> None:
    texts = elements(fetch("smpte", EDITION_2020))
    edition_2012 = fetch("smpte", EDITION_2012)
    fetch("aces", UNBUILD_CTL)

    for element, (name, columns, pages) in ELEMENTS.items():
        width = len(columns.split(","))
        rows = data_rows(texts[element], width)

        write_csv(name, columns, rows)
        compare_editions(name, rows, printed_table(edition_2012, pages, width))


if __name__ == "__main__":
    main()
