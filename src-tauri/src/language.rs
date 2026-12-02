use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const PREFERENCE_FILE: &str = "language";

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    Chinese,
}

impl Language {
    pub fn initial(app_data_dir: &Path) -> Self {
        match fs::read_to_string(app_data_dir.join(PREFERENCE_FILE)).as_deref() {
            Ok("en") => Self::English,
            Ok("zh-CN") => Self::Chinese,
            _ => system_language(),
        }
    }

    pub fn save(self, app_data_dir: &Path) -> io::Result<()> {
        let mut file = NamedTempFile::new_in(app_data_dir)?;
        file.write_all(self.text("en", "zh-CN").as_bytes())?;
        file.persist(app_data_dir.join(PREFERENCE_FILE))?;
        Ok(())
    }

    pub fn text<'a>(self, english: &'a str, chinese: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::Chinese => chinese,
        }
    }
}

#[cfg(windows)]
fn system_language() -> Language {
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

    const PRIMARY_LANGUAGE_MASK: u16 = 0x03ff;
    const LANG_CHINESE: u16 = 0x04;
    match unsafe { GetUserDefaultUILanguage() } & PRIMARY_LANGUAGE_MASK {
        LANG_CHINESE => Language::Chinese,
        _ => Language::English,
    }
}

#[cfg(not(windows))]
fn system_language() -> Language {
    Language::English
}
