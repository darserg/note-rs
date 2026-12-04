//! The one open file: loading and safe saving.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Document {
    pub path: PathBuf,
    pub text: String,
    pub dirty: bool,
    disk: String, // what we last read from or wrote to disk
    crlf: bool,   // keep Windows line endings
}

impl Document {
    pub fn open(path: &Path) -> io::Result<Self> {
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let disk = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let crlf = disk.contains("\r\n");
        let text = disk.replace("\r\n", "\n");
        Ok(Self {
            path,
            text,
            dirty: false,
            disk,
            crlf,
        })
    }

    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let out = if self.crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        };
        // If another program changed the file, keep its version as a backup.
        match fs::read_to_string(&self.path) {
            Ok(other) if other != self.disk && other != out => {
                let time = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                fs::write(self.sibling(&format!("conflict-{time}")), other)?;
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        // Write a temporary file first, so a crash can't leave a half-written note.
        let temp = self.sibling("tmp");
        let mut file = fs::File::create(&temp)?;
        if let Ok(meta) = fs::metadata(&self.path) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(out.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, &self.path)?;
        self.disk = out;
        self.dirty = false;
        Ok(())
    }

    /// True if the file changed on disk and we have no unsaved edits.
    pub fn changed_outside(&self) -> bool {
        !self.dirty && fs::read_to_string(&self.path).is_ok_and(|s| s != self.disk)
    }

    fn sibling(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(".");
        name.push(suffix);
        name.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_keeps_crlf_and_backs_up_conflicts() {
        let dir = std::env::temp_dir().join(format!("note-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("n.md");

        let mut doc = Document::open(&path).unwrap();
        assert_eq!(doc.text, "");
        fs::write(&path, "a\r\nb").unwrap();
        assert!(doc.changed_outside());

        doc = Document::open(&path).unwrap();
        assert_eq!(doc.text, "a\nb");
        doc.text.push_str("\nc");
        doc.dirty = true;
        doc.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "a\r\nb\r\nc");

        fs::write(&path, "theirs").unwrap();
        doc.text = "mine".into();
        doc.dirty = true;
        doc.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        let backups = fs::read_dir(&dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains("conflict")
            })
            .count();
        assert_eq!(backups, 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
