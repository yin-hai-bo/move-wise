use crate::{engine::Difficulty, game::Side};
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
    piece_font: String,
    player_side: Side,
    difficulty: Difficulty,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            sound_volume: 100,
            piece_font: String::new(),
            player_side: Side::Red,
            difficulty: Difficulty::Beginner,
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

#[tauri::command]
pub async fn piece_fonts() -> Result<Vec<String>, String> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(|| installed_fonts().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    Ok(Vec::new())
}

#[cfg(windows)]
fn installed_fonts() -> windows::core::Result<Vec<String>> {
    use windows::{
        Win32::Graphics::DirectWrite::*,
        core::{BOOL, w},
    };

    // DirectWrite owns the font interfaces. GetString needs space for the terminating NUL.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut collection = None;
        factory.GetSystemFontCollection(&mut collection, true)?;
        let collection = collection.ok_or_else(windows::core::Error::empty)?;
        let mut fonts = Vec::new();
        for i in 0..collection.GetFontFamilyCount() {
            let Ok(family) = collection.GetFontFamily(i) else { continue };
            let Ok(font) = family.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL) else {
                continue;
            };
            if !"帥仕相俥傌炮兵將士象車馬砲卒"
                .chars()
                .all(|c| font.HasCharacter(c as u32).is_ok_and(|found| found.as_bool()))
            {
                continue;
            }
            let names = family.GetFamilyNames()?;
            let mut index = 0;
            let mut found = BOOL::default();
            names.FindLocaleName(w!("zh-cn"), &mut index, &mut found)?;
            if !found.as_bool() {
                index = 0;
            }
            let len = names.GetStringLength(index)? as usize;
            let mut name = vec![0; len + 1];
            names.GetString(index, &mut name)?;
            fonts.push(String::from_utf16_lossy(&name[..len]));
        }
        fonts.sort();
        fonts.dedup();
        Ok(fonts)
    }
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
                sound_volume: 100,
                piece_font: String::new(),
                player_side: Side::Red,
                difficulty: Difficulty::Beginner,
            }
        );
        for (sound_enabled, sound_volume) in [(false, 37), (true, 0), (true, 100)] {
            let settings = Settings {
                sound_enabled,
                sound_volume,
                piece_font: "宋体".into(),
                player_side: Side::Black,
                difficulty: Difficulty::Challenge,
            };
            write(&file, &settings).unwrap();
            assert_eq!(read(&file).unwrap(), settings);
            let json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            assert_eq!(
                json,
                serde_json::json!({"soundEnabled": sound_enabled, "soundVolume": sound_volume, "pieceFont": "宋体", "playerSide": "black", "difficulty": "挑战"})
            );
        }
        assert!(
            write(
                &file,
                &Settings {
                    sound_enabled: false,
                    sound_volume: 101,
                    ..Settings::default()
                }
            )
            .is_err()
        );
        assert_eq!(read(&file).unwrap().piece_font, "宋体");
        fs::write(&file, r#"{"soundEnabled":false}"#).unwrap();
        assert_eq!(
            read(&file).unwrap(),
            Settings {
                sound_enabled: false,
                ..Settings::default()
            }
        );
    }

    #[cfg(windows)]
    #[test]
    fn piece_fonts_are_unique_and_exclude_latin_only_fonts() {
        let fonts = installed_fonts().unwrap();
        assert!(fonts.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(fonts.iter().all(|font| !font.is_empty() && font != "Arial"));
    }
}
