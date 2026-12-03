// Settings shared by the tray app and the settings window (which runs as `squirrel.exe --settings`).
use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub const APP: &str = "Squirrel";
/// The server uploads go to once uploading is turned on. Users can point it at their own.
pub const DEFAULT_SERVER: &str = "https://sqrl.abdullahcxd.org";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub hotkey: String,
    pub save_dir: PathBuf,
    /// Off by default: captures are saved and copied to the clipboard as images, nothing leaves the PC.
    pub upload: bool,
    pub server: String,
    pub upload_key: String, // only for servers that set UPLOAD_KEY; public servers need none
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey: "control+shift+KeyS".into(),
            save_dir: dirs::picture_dir().unwrap_or_default().join(APP),
            upload: false,
            server: DEFAULT_SERVER.into(),
            upload_key: String::new(),
        }
    }
}

/// `%APPDATA%\Squirrel`: settings.json and history.json.
/// SQUIRREL_CONFIG_DIR overrides it, for tests or a portable copy kept with its settings.
pub fn dir() -> PathBuf {
    std::env::var_os("SQUIRREL_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::config_dir().expect("config dir").join(APP))
}

pub fn file() -> PathBuf {
    dir().join("settings.json")
}

impl Settings {
    /// Reads the settings, falling back to defaults if the file is missing or broken.
    pub fn load(path: &Path) -> Settings {
        if !path.exists() {
            return Settings::default(); // first run
        }
        fs::read_to_string(path)
            .map_err(|e| e.to_string())
            // Notepad and PowerShell can save UTF-8 with a byte-order mark, which JSON parsers reject.
            .and_then(|s| {
                serde_json::from_str(s.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
            })
            .unwrap_or_else(|e| {
                eprintln!("Couldn't read {}, using defaults: {e}", path.display());
                Settings::default()
            })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)
    }

    /// Checks what the settings window can't prevent by construction. Errors are shown to people as-is.
    pub fn validate(&self) -> Result<(), String> {
        if self
            .hotkey
            .parse::<global_hotkey::hotkey::HotKey>()
            .is_err()
        {
            return Err("That shortcut isn't valid. Click it and press a new one.".into());
        }
        if self.upload {
            if self.server.trim().is_empty() {
                return Err("Enter the server to upload to.".into());
            }
            check_server(self.server.trim())?;
        }
        Ok(())
    }
}

/// Screenshots can hold anything on screen, so never send them unencrypted to another machine.
pub fn check_server(server: &str) -> Result<&str, String> {
    let server = server.trim_end_matches('/');
    let local = ["http://localhost", "http://127.0.0.1", "http://[::1]"]
        .iter()
        .any(|p| {
            server
                .strip_prefix(p)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
        });
    if server.starts_with("https://") || local {
        Ok(server)
    } else {
        Err("The server must start with https:// (plain http only works for localhost).".into())
    }
}

/// "control+shift+KeyS" becomes "Ctrl + Shift + S", for showing a hotkey to people.
pub fn hotkey_label(hotkey: &str) -> String {
    hotkey
        .split('+')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "control" | "ctrl" => "Ctrl".to_string(),
            "shift" => "Shift".into(),
            "alt" | "option" => "Alt".into(),
            "super" | "meta" | "cmd" | "command" => "Win".into(),
            _ => {
                let p = part.trim();
                p.strip_prefix("Key")
                    .or_else(|| p.strip_prefix("Digit"))
                    .unwrap_or(p)
                    .to_uppercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploading_is_off_by_default() {
        let s = Settings::default();
        assert!(!s.upload);
        assert!(s.validate().is_ok());
        // Settings files from 0.1 have no "upload" field: they load with uploading off.
        let old: Settings = serde_json::from_str(r#"{"server":"https://x.example"}"#).unwrap();
        assert!(!old.upload);
    }

    #[test]
    fn round_trip() {
        let path = std::env::temp_dir().join("squirrel-settings-test.json");
        let s = Settings {
            upload: true,
            upload_key: "k".into(),
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn reads_files_with_a_byte_order_mark() {
        let path = std::env::temp_dir().join("squirrel-settings-bom-test.json");
        fs::write(&path, "\u{feff}{\"upload\": true}").unwrap();
        assert!(Settings::load(&path).upload);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn validation() {
        let on = |server: &str| Settings {
            upload: true,
            server: server.into(),
            ..Default::default()
        };
        assert!(on("https://example.com").validate().is_ok());
        assert!(on("http://localhost:3000").validate().is_ok());
        assert!(on("http://example.com").validate().is_err());
        assert!(on("").validate().is_err());
        // An insecure server is fine while uploading is off: it's never used.
        assert!(
            Settings {
                upload: false,
                ..on("http://example.com")
            }
            .validate()
            .is_ok()
        );
        assert!(
            Settings {
                hotkey: "nonsense".into(),
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn only_https_or_localhost() {
        assert_eq!(
            check_server("https://example.com/"),
            Ok("https://example.com")
        );
        assert!(check_server("http://localhost:3000").is_ok());
        assert!(check_server("http://127.0.0.1").is_ok());
        assert!(check_server("http://example.com").is_err());
        assert!(check_server("http://localhost.evil.com").is_err());
        assert!(check_server("ftp://x").is_err());
    }

    #[test]
    fn hotkey_labels() {
        assert_eq!(hotkey_label("control+shift+KeyS"), "Ctrl + Shift + S");
        assert_eq!(hotkey_label("alt+Digit1"), "Alt + 1");
        assert_eq!(hotkey_label("F12"), "F12");
    }
}
