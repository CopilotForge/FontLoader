use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Debug, Default, Serialize, Deserialize)]
struct PathLog {
    paths: Vec<String>,
    #[serde(default)]
    saved_on_exit: bool,
}

pub struct ActiveLog(File);

impl ActiveLog {
    pub fn append(&mut self, path: &str) -> io::Result<()> {
        let mut record = serde_json::to_vec(path)?;
        record.push(b'\n');
        self.0.write_all(&record)?;
        self.0.sync_data()
    }
}

#[derive(Clone, Debug)]
pub struct SessionFiles {
    active_path: PathBuf,
    last_path: PathBuf,
}

impl SessionFiles {
    pub fn new(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self {
            active_path: root.join("active-session.json"),
            last_path: root.join("last-session.json"),
        })
    }

    pub fn read_active(&self) -> io::Result<Vec<String>> {
        read_log(&self.active_path, |bytes| {
            let mut reader = serde_json::Deserializer::from_slice(bytes);
            let mut paths = PathLog::deserialize(&mut reader)?.paths;
            let offset = reader.into_iter::<String>().byte_offset();
            let tail = &bytes[offset..];
            for line in tail.split_inclusive(|&byte| byte == b'\n') {
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                if !line.ends_with(b"\n") && line.starts_with(b"\"") {
                    break;
                }
                paths.push(serde_json::from_slice(line)?);
            }
            Ok(paths)
        })
    }

    pub fn archive_invalid_active(&self) -> io::Result<PathBuf> {
        let archive = tempfile::Builder::new()
            .prefix("active-session-invalid-")
            .tempdir_in(self.active_path.parent().unwrap())?;
        let file_name = "active-session.json";
        fs::rename(&self.active_path, archive.path().join(file_name))?;
        Ok(archive.keep().join(file_name))
    }

    pub fn restore_paths(&self, active: &[String]) -> io::Result<Vec<String>> {
        let previous: PathLog =
            read_log(&self.last_path, |bytes| serde_json::from_slice(bytes)).unwrap_or_default();
        let paths = if active.is_empty() || (previous.saved_on_exit && !previous.paths.is_empty()) {
            previous.paths
        } else {
            active.to_vec()
        };
        // Keep the full snapshot after partial exit cleanup. Consume only the
        // exit marker so a later interrupted session can replace these paths.
        if previous.saved_on_exit || !active.is_empty() {
            write_paths(&self.last_path, &paths, false)?;
        }
        Ok(paths)
    }

    pub fn start_active_batch(&self, paths: &[String]) -> io::Result<ActiveLog> {
        write_paths(&self.active_path, paths, false).map(ActiveLog)
    }

    pub fn write_active(&self, paths: &[String]) -> io::Result<()> {
        write_paths(&self.active_path, paths, false).map(drop)
    }

    pub fn write_last(&self, paths: &[String]) -> io::Result<()> {
        write_paths(&self.last_path, paths, !paths.is_empty()).map(drop)
    }
}

fn read_log<T: Default>(
    path: &Path,
    decode: impl FnOnce(&[u8]) -> serde_json::Result<T>,
) -> io::Result<T> {
    match fs::read(path) {
        Ok(bytes) => {
            decode(&bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(error),
    }
}

fn write_paths(path: &Path, paths: &[String], saved_on_exit: bool) -> io::Result<File> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "日志路径无父目录"))?;
    fs::create_dir_all(parent)?;

    let mut data = serde_json::to_vec_pretty(&PathLog {
        paths: paths.to_vec(),
        saved_on_exit,
    })?;
    data.push(b'\n');
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(&data)?;
    temporary.as_file_mut().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)
}

#[cfg(test)]
mod tests {
    use super::SessionFiles;
    use std::{fs, io::Write};

    #[test]
    fn session_files_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        let files = SessionFiles::new(directory.path().to_path_buf()).unwrap();
        let paths = vec![
            "C:\\Fonts\\one.ttf".to_string(),
            "C:\\Fonts\\two.otf".to_string(),
        ];

        files.write_active(&paths[..1]).unwrap();
        files.write_last(&paths).unwrap();

        let active = files.read_active().unwrap();
        assert_eq!(active, paths[..1]);
        assert_eq!(files.restore_paths(&active).unwrap(), paths);
        assert_eq!(files.restore_paths(&[]).unwrap(), paths);
    }

    #[test]
    fn interrupted_session_supersedes_legacy_pending_fonts() {
        let directory = tempfile::tempdir().unwrap();
        let files = SessionFiles::new(directory.path().to_path_buf()).unwrap();
        fs::write(&files.last_path, br#"{"paths":["old.ttf"]}"#).unwrap();
        let active = ["current.ttf".to_string()];
        assert_eq!(files.restore_paths(&active).unwrap(), active);
        assert_eq!(files.restore_paths(&[]).unwrap(), active);
    }

    #[test]
    fn reads_legacy_snapshot_and_recovers_only_complete_appends() {
        let directory = tempfile::tempdir().unwrap();
        let files = SessionFiles::new(directory.path().to_path_buf()).unwrap();
        let path = directory.path().join("active-session.json");
        fs::write(&path, br#"{"paths":["C:\\Fonts\\one.ttf"]}"#).unwrap();
        let mut paths = files.read_active().unwrap();
        assert_eq!(paths, ["C:\\Fonts\\one.ttf"]);

        let mut log = files.start_active_batch(&paths).unwrap();
        let snapshot = fs::read(&path).unwrap();
        let next = "C:\\Fonts\\中文.otf";
        log.append(next).unwrap();
        drop(log);
        paths.push(next.to_owned());
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..snapshot.len()], &snapshot);
        assert_eq!(
            &bytes[snapshot.len()..],
            "\"C:\\\\Fonts\\\\中文.otf\"\n".as_bytes()
        );

        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"\"C:\\\\Fonts\\\\\xe4\xb8").unwrap();
        drop(file);
        assert_eq!(files.read_active().unwrap(), paths);

        files.write_active(&paths).unwrap();
        let compacted: serde_json::Value =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(compacted["paths"], serde_json::json!(paths));
    }
}
