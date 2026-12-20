use crate::pgn::{Record, parse};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tauri::Manager;
use tempfile::NamedTempFile;

fn config(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("save-directory.json"))
}

pub fn directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    match fs::read(config(app)?) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(app.path().document_dir().map_err(|e| e.to_string())?.join("MoveWise/Saves")),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub async fn select_directory(app: tauri::AppHandle, reset: bool) -> Result<PathBuf, String> {
    let file = config(&app)?;
    if reset {
        if file.exists() {
            fs::remove_file(file).map_err(|e| e.to_string())?;
        }
    } else if let Some(folder) = rfd::AsyncFileDialog::new().set_title("选择存盘目录").pick_folder().await {
        let data = serde_json::to_vec(folder.path()).map_err(|e| e.to_string())?;
        replace(&file, &data)?;
    }
    directory(&app)
}

fn temporary(dir: &Path, data: &[u8]) -> std::io::Result<NamedTempFile> {
    fs::create_dir_all(dir)?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    Ok(tmp)
}

pub(crate) fn replace(path: &Path, data: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or("无效目录")?;
    temporary(dir, data)
        .and_then(|tmp| tmp.persist(path).map_err(|e| e.error))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn write(dir: &Path, path: Option<&Path>, record: &mut Record) -> Result<PathBuf, String> {
    if let Some(path) = path {
        replace(path, record.encode().as_bytes())?;
        return Ok(path.to_owned());
    }
    let base = record.name.trim().to_string();
    let stem = base.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(
                stem.get(3..),
                Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            );
    if reserved || base.is_empty() || base.ends_with('.') || base.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c)) {
        return Err("请输入有效棋局名称，不能含路径分隔符或文件名保留字符。".into());
    }
    for i in 1u64.. {
        record.name = if i == 1 { base.clone() } else { format!("{base} ({i})") };
        let path = dir.join(format!("{}.pgn", record.name));
        if path.exists() {
            continue;
        }
        let tmp = temporary(dir, record.encode().as_bytes()).map_err(|e| e.to_string())?;
        match tmp.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    unreachable!()
}

pub fn read(path: &Path) -> Result<Record, String> {
    if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("pgn")) {
        return Err("请选择 PGN 文件。".into());
    }
    let mut record = parse(&fs::read_to_string(path).map_err(|e| format!("无法读取 UTF-8 棋谱：{e}"))?)?;
    if record.name.is_empty() {
        record.name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    }
    Ok(record)
}

#[derive(Serialize)]
pub struct Library {
    directory: PathBuf,
    files: Vec<Entry>,
}
#[derive(Serialize)]
struct Entry {
    file: String,
    modified: u64,
    name: String,
    plies: usize,
    detail: String,
}

fn modified_ms(metadata: &fs::Metadata) -> Option<u64> {
    Some(metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
}

pub fn checked_save_path(dir: &Path, file: &str, modified: u64) -> Result<PathBuf, String> {
    let name = Path::new(file);
    if name.file_name() != Some(file.as_ref()) || file.contains(':') || !name.extension().is_some_and(|s| s.eq_ignore_ascii_case("pgn")) {
        return Err("无效的存档文件名。".into());
    }
    let path = dir.join(name);
    let metadata = path.symlink_metadata().map_err(|e| format!("无法访问存档：{e}"))?;
    if !metadata.is_file() || modified_ms(&metadata) != Some(modified) {
        return Err("存档已变化，请重新打开存档列表后再试。".into());
    }
    Ok(path)
}

#[tauri::command]
pub async fn game_delete_save(app: tauri::AppHandle, folder: PathBuf, file: String, modified: u64) -> Result<(), String> {
    let dir = directory(&app)?;
    if dir != folder {
        return Err("存盘目录已变化，请重新打开存档列表。".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let path = checked_save_path(&dir, &file, modified)?;
        trash::delete(path).map_err(|e| format!("无法将存档移入回收站：{e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn game_list_saves(app: tauri::AppHandle) -> Result<Library, String> {
    let directory = directory(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut files = vec![];
        if directory.try_exists().map_err(|e| e.to_string())? {
            for item in fs::read_dir(&directory).map_err(|e| e.to_string())?.flatten() {
                let path = item.path();
                if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("pgn")) || !path.is_file() {
                    continue;
                }
                let modified = item.metadata().ok().and_then(|m| modified_ms(&m)).unwrap_or(0);
                let file = item.file_name().to_string_lossy().into_owned();
                let (name, plies, detail) = match read(&path) {
                    Ok(r) => {
                        let side = match r.side {
                            Some(crate::game::Side::Red) => "执红",
                            Some(_) => "执黑",
                            None => "外部棋谱",
                        };
                        let level = r
                            .difficulty
                            .and_then(|d| serde_json::to_value(d).ok())
                            .and_then(|v| v.as_str().map(str::to_owned))
                            .unwrap_or_default();
                        use crate::game::GameResult::*;
                        let result = match r.result {
                            Ongoing => "进行中",
                            RedWin => "红胜",
                            BlackWin => "黑胜",
                            Draw => "和棋",
                        };
                        (r.name, r.moves.len(), format!("{side} {level} · {result}"))
                    }
                    Err(e) => (file.clone(), 0, e),
                };
                files.push(Entry {
                    file,
                    modified,
                    name,
                    plies,
                    detail,
                });
            }
            files.sort_by_key(|e| std::cmp::Reverse(e.modified));
        }
        Ok(Library { directory, files })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deletion_requires_an_unchanged_regular_pgn_in_the_save_directory() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let path = dir.join("练习.PGN");
        fs::write(&path, "1. 炮二平五 *").unwrap();
        let modified = modified_ms(&path.metadata().unwrap()).unwrap();
        assert_eq!(checked_save_path(dir, "练习.PGN", modified).unwrap(), path);
        assert!(checked_save_path(dir, "练习.PGN", modified + 1).is_err());
        fs::create_dir(dir.join("folder.pgn")).unwrap();
        fs::write(dir.join("other.txt"), "").unwrap();
        for file in [
            "./练习.PGN",
            "../练习.PGN",
            path.to_str().unwrap(),
            "folder.pgn",
            "other.txt",
            "missing.pgn",
            "x:y.pgn",
        ] {
            assert!(checked_save_path(dir, file, modified).is_err());
        }
        assert!(path.exists());
    }

    #[test]
    fn rejects_paths_and_device_names_before_creating_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut record = parse("1. 炮二平五 *").unwrap();
        for name in [
            "",
            " .. ",
            "C:open",
            "../test",
            r"dir\file",
            "a\nb",
            "CON",
            "com1.old",
            "LPT9",
            "文件.",
        ] {
            record.name = name.into();
            assert!(write(dir.path(), None, &mut record).is_err());
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
