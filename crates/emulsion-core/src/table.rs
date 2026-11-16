//! CSV tables in the `data/README.md` convention.

use crate::Error;
use crate::spectrum::Curve;

/// A parsed CSV: named columns over a shared abscissa.
///
/// Empty cells are NaN: the curve is not plotted there.
#[derive(Clone, Debug)]
pub struct Table {
    /// Where the table came from, for error messages.
    pub origin: String,
    names: Vec<String>,
    columns: Vec<Vec<f64>>,
}

impl Table {
    /// Parse CSV text. `origin` names the file in errors.
    pub fn parse(origin: &str, text: &str) -> Result<Self, Error> {
        let malformed = |what: String| Error::Data {
            origin: origin.to_owned(),
            what,
        };

        let mut lines = text.lines().filter(|line| !line.trim().is_empty());
        let header = lines.next().ok_or_else(|| malformed("empty".into()))?;

        let names: Vec<String> = header
            .split(',')
            .map(|name| name.trim().to_owned())
            .collect();
        let mut columns = vec![Vec::new(); names.len()];

        for (row, line) in lines.enumerate() {
            let cells: Vec<&str> = line.split(',').collect();
            if cells.len() != names.len() {
                return Err(malformed(format!(
                    "row {} has {} cells, header has {}",
                    row + 2,
                    cells.len(),
                    names.len()
                )));
            }

            for (column, cell) in columns.iter_mut().zip(cells) {
                let cell = cell.trim();
                let value = if cell.is_empty() {
                    f64::NAN
                } else {
                    cell.parse().map_err(|_| {
                        malformed(format!(
                            "row {}: bad number {cell:?}",
                            row + 2
                        ))
                    })?
                };
                column.push(value);
            }
        }

        if columns[0].len() < 2 {
            return Err(malformed("fewer than two rows".into()));
        }

        Ok(Self {
            origin: origin.to_owned(),
            names,
            columns,
        })
    }

    /// Column names, abscissa first.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Whether a column exists and holds at least two values.
    pub fn has(&self, name: &str) -> bool {
        self.names.iter().position(|n| n == name).is_some_and(|i| {
            self.columns[i].iter().filter(|v| v.is_finite()).count() >= 2
        })
    }

    /// One column against the abscissa, where it is plotted.
    pub fn curve(&self, name: &str) -> Result<Curve, Error> {
        if !self.has(name) {
            return Err(Error::Data {
                origin: self.origin.clone(),
                what: format!("no column {name:?}"),
            });
        }

        let index = self.names.iter().position(|n| n == name).unwrap();
        let points = self.columns[0]
            .iter()
            .zip(&self.columns[index])
            .map(|(&x, &y)| (x, y));

        Ok(Curve::new(points))
    }

    /// One column as its separately plotted branches.
    ///
    /// A gap in the column means the curve left the plot there (a
    /// sensitivity diving under the frame and resurfacing in the UV),
    /// not that it runs straight across: each run of at least two
    /// values is its own curve.
    pub fn branches(&self, name: &str) -> Result<Vec<Curve>, Error> {
        if !self.has(name) {
            return Err(Error::data(
                &self.origin,
                format!("no column {name:?}"),
            ));
        }

        let index = self.names.iter().position(|n| n == name).unwrap();
        let mut branches = Vec::new();
        let mut run = Vec::new();

        let rows = self.columns[0].iter().zip(&self.columns[index]);
        for (&x, &y) in rows.chain([(&f64::NAN, &f64::NAN)]) {
            if y.is_finite() {
                run.push((x, y));
                continue;
            }
            if run.len() >= 2 {
                branches.push(Curve::new(run.drain(..)));
            }
            run.clear();
        }

        Ok(branches)
    }

    /// Three columns as curves, e.g. `["r", "g", "b"]`.
    pub fn curves(&self, names: [&str; 3]) -> Result<[Curve; 3], Error> {
        Ok([
            self.curve(names[0])?,
            self.curve(names[1])?,
            self.curve(names[2])?,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_cells_are_gaps() {
        let table =
            Table::parse("test", "x,a,b\n0,1.0,\n1,2.0,5.0\n2,,6.0\n").unwrap();

        assert_eq!(table.curve("a").unwrap().x, [0.0, 1.0]);
        assert_eq!(table.curve("b").unwrap().y, [5.0, 6.0]);
        assert!(table.curve("c").is_err());
    }

    #[test]
    fn gaps_split_branches() {
        let text = "x,a\n0,1\n1,2\n2,\n3,5\n4,\n5,7\n6,8\n7,9\n";
        let branches =
            Table::parse("test", text).unwrap().branches("a").unwrap();

        // The lone value at x = 3 is not a curve
        assert_eq!(branches.len(), 2);
        assert_eq!(branches[0].x, [0.0, 1.0]);
        assert_eq!(branches[1].x, [5.0, 6.0, 7.0]);
    }

    #[test]
    fn ragged_rows_are_rejected() {
        assert!(Table::parse("test", "x,a\n0,1\n1\n").is_err());
    }
}
