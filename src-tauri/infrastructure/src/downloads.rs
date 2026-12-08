//! The browser's downloads folder (XDG `DOWNLOAD` dir, usually `~/Downloads`).

use std::path::PathBuf;

use invest_core::ports::{DownloadedFile, DownloadsFolder, PortError};

pub struct LocalDownloadsFolder {
    dir: PathBuf,
}

impl LocalDownloadsFolder {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The user's downloads folder.
    pub fn user() -> Self {
        Self::new(dirs::download_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Downloads")))
    }
}

fn io(e: impl std::fmt::Display) -> PortError {
    PortError::Storage(format!("downloads folder: {e}"))
}

/// Windows-1252 for the bytes that aren't UTF-8 (the £ sign is 0xA3 in both 1252 and Latin-1).
fn decode(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| char::from(b)).collect())
}

impl DownloadsFolder for LocalDownloadsFolder {
    fn location(&self) -> String {
        self.dir.display().to_string()
    }

    fn list_csv(&self) -> Result<Vec<DownloadedFile>, PortError> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&self.dir).map_err(io)? {
            let Ok(entry) = entry else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.to_lowercase().ends_with(".csv") {
                continue;
            }
            // regular files only (no folders, no links to elsewhere)
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if !meta.is_file() {
                continue;
            }
            out.push(DownloadedFile {
                path: entry.path().display().to_string(),
                name,
                size: meta.len(),
                modified: meta.modified().map_err(io)?,
            });
        }
        Ok(out)
    }

    fn read_text(&self, path: &str, max_bytes: u64) -> Result<String, PortError> {
        let p = PathBuf::from(path);
        if p.parent() != Some(self.dir.as_path()) {
            return Err(io("not a file of the downloads folder"));
        }
        let meta = std::fs::symlink_metadata(&p).map_err(io)?;
        if !meta.is_file() || meta.len() > max_bytes {
            return Err(io("not a small regular file"));
        }
        std::fs::read(&p).map(decode).map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_csv_files_and_reads_them() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.CSV"), b"x,y\n").unwrap();
        std::fs::write(dir.path().join("b.csv.part"), b"x").unwrap();
        std::fs::write(dir.path().join("c.txt"), b"x").unwrap();
        std::fs::create_dir(dir.path().join("d.csv")).unwrap();
        std::fs::write(dir.path().join("pound.csv"), b"Book Cost\n\xa3471.12\n").unwrap();
        let f = LocalDownloadsFolder::new(dir.path().to_path_buf());
        let mut names: Vec<_> = f.list_csv().unwrap().into_iter().map(|f| f.name).collect();
        names.sort();
        assert_eq!(names, ["a.CSV", "pound.csv"]);
        let p = dir.path().join("pound.csv").display().to_string();
        assert_eq!(f.read_text(&p, 1000).unwrap(), "Book Cost\n£471.12\n");
        assert!(f.read_text(&p, 3).is_err(), "too big");
        assert!(f.read_text("/etc/passwd", 1000).is_err(), "outside the folder");
    }
}
