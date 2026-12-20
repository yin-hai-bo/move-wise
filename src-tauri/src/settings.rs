use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::Manager;

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    sound_enabled: bool,
    sound_volume: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            sound_volume: 100,
        }
    }
}

fn path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let root = app.path().local_data_dir().map_err(|e| e.to_string())?;
    Ok(settings_path(&root))
}

fn settings_path(root: &Path) -> PathBuf {
    root.join("yinhaibo").join("move-wise").join("settings.json")
}

fn read(path: &Path) -> Result<Settings, String> {
    match fs::read(path) {
        Ok(data) => {
            let mut settings: Settings = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            settings.sound_volume = settings.sound_volume.min(100);
            Ok(settings)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.to_string()),
    }
}

fn write(path: &Path, settings: &Settings) -> Result<(), String> {
    if settings.sound_volume > 100 {
        return Err("音量应在 0 到 100 之间。".into());
    }
    crate::saves::replace(path, &serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?)
}

#[tauri::command]
pub fn load_settings(app: tauri::AppHandle) -> Result<Settings, String> {
    read(&path(&app)?)
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, settings: Settings) -> Result<(), String> {
    write(&path(&app)?, &settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_independent_sound_preferences_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = settings_path(dir.path());
        assert_eq!(file, dir.path().join("yinhaibo/move-wise/settings.json"));
        assert_eq!(
            read(&file).unwrap(),
            Settings {
                sound_enabled: true,
                sound_volume: 100
            }
        );
        for (sound_enabled, sound_volume) in [(false, 37), (true, 0), (true, 100)] {
            let settings = Settings {
                sound_enabled,
                sound_volume,
            };
            write(&file, &settings).unwrap();
            assert_eq!(read(&file).unwrap(), settings);
            let json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            assert_eq!(
                json,
                serde_json::json!({"soundEnabled": sound_enabled, "soundVolume": sound_volume})
            );
        }
        assert!(
            write(
                &file,
                &Settings {
                    sound_enabled: false,
                    sound_volume: 101
                }
            )
            .is_err()
        );
        assert_eq!(read(&file).unwrap(), Settings::default());
        fs::write(&file, r#"{"soundEnabled":false}"#).unwrap();
        assert_eq!(
            read(&file).unwrap(),
            Settings {
                sound_enabled: false,
                sound_volume: 100
            }
        );
    }
}
