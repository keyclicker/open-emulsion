//! Access to `data/`: embedded in the binary, or a directory on disk.

use std::path::PathBuf;

use include_dir::{Dir, include_dir};

use crate::Error;
use crate::table::Table;

/// The repository's `data/` as of compile time.
static EMBEDDED: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../data");

/// A tree laid out like `data/README.md` describes.
#[derive(Clone, Debug)]
pub enum Library {
    /// The data compiled into the binary.
    Embedded,
    /// A directory on disk, for stocks and presets of your own.
    Directory(PathBuf),
}

impl Library {
    /// Text of the file at `path` (relative, `/`-separated).
    pub fn read(&self, path: &str) -> Result<String, Error> {
        let missing = || Error::data(path, "not found");

        match self {
            Self::Embedded => EMBEDDED
                .get_file(path)
                .and_then(|file| file.contents_utf8())
                .map(str::to_owned)
                .ok_or_else(missing),
            Self::Directory(root) => {
                std::fs::read_to_string(root.join(path)).map_err(|_| missing())
            }
        }
    }

    /// Whether `path` exists as a file.
    pub fn exists(&self, path: &str) -> bool {
        match self {
            Self::Embedded => EMBEDDED.get_file(path).is_some(),
            Self::Directory(root) => root.join(path).is_file(),
        }
    }

    /// The CSV at `path`.
    pub fn table(&self, path: &str) -> Result<Table, Error> {
        Table::parse(path, &self.read(path)?)
    }

    /// A table from `reference/`, by file name.
    pub fn reference(&self, file: &str) -> Result<Table, Error> {
        self.table(&format!("reference/{file}"))
    }

    /// Names of the entries directly under `path`, sorted.
    ///
    /// Directories are listed by name, files by stem.
    pub fn list(&self, path: &str) -> Vec<String> {
        let stem = |path: &std::path::Path| {
            path.file_stem().map(|s| s.to_string_lossy().into_owned())
        };

        let mut names: Vec<String> = match self {
            Self::Embedded => EMBEDDED
                .get_dir(path)
                .map(|dir| dir.entries().iter().filter_map(|e| stem(e.path())))
                .into_iter()
                .flatten()
                .collect(),
            Self::Directory(root) => std::fs::read_dir(root.join(path))
                .map(|dir| dir.flatten().filter_map(|e| stem(&e.path())))
                .into_iter()
                .flatten()
                .collect(),
        };

        names.sort();
        names
    }

    /// Ids of all stocks the model can use.
    ///
    /// A folder counts once it has its metadata and the three sets of
    /// curves every stage needs: some datasheets print only a part.
    pub fn stock_ids(&self) -> Vec<String> {
        const REQUIRED: [&str; 4] = [
            "stock.toml",
            "curves.csv",
            "sensitivity.csv",
            "dye_density.csv",
        ];

        let complete = |id: &String| {
            REQUIRED
                .iter()
                .all(|file| self.exists(&format!("stocks/{id}/{file}")))
        };

        self.list("stocks").into_iter().filter(complete).collect()
    }
}
