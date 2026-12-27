use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    folder_name: Option<String>,
    files: Vec<SelectedFile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SelectedFile {
    name: String,
    relative_path: String,
    data: Result<Vec<u8>, String>,
}

fn is_xqf(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xqf"))
}

fn folder_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut directories = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(folder) = directories.pop() {
        for entry in fs::read_dir(&folder).map_err(|e| format!("{}：{e}", folder.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                directories.push(entry.path());
            } else if kind.is_file() && is_xqf(&entry.path()) {
                files.push(entry.path());
            }
        }
    }
    Ok(files)
}

fn read_selection(paths: Vec<PathBuf>, folder: bool) -> Result<Option<Selection>, String> {
    if paths.is_empty() {
        return Ok(None);
    }
    let root = if folder { paths.first().cloned() } else { None };
    let files = match &root {
        Some(root) => folder_files(root)?,
        None => paths.into_iter().filter(|path| is_xqf(path)).collect(),
    };
    let mut selected = Vec::new();
    for path in files {
        let name = path.file_name().ok_or("无效文件名")?.to_string_lossy().into_owned();
        let relative_path = match &root {
            Some(root) => path
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/"),
            None => name.clone(),
        };
        selected.push(SelectedFile {
            name,
            relative_path,
            data: fs::read(&path).map_err(|e| e.to_string()),
        });
    }
    Ok(Some(Selection {
        folder_name: root.and_then(|root| root.file_name().map(|name| name.to_string_lossy().into_owned())),
        files: selected,
    }))
}

#[tauri::command]
pub async fn pick_xqf_files(window: tauri::WebviewWindow, folder: bool) -> Result<Option<Selection>, String> {
    #[cfg(windows)]
    {
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        tauri::async_runtime::spawn_blocking(move || {
            let paths = native_dialog(owner, folder).map_err(|e| e.to_string())?;
            read_selection(paths, folder)
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let dialog =
            rfd::AsyncFileDialog::new()
                .set_parent(&window)
                .set_title(if folder { "导入棋书文件夹" } else { "导入 XQF 棋谱" });
        let paths = if folder {
            dialog.pick_folder().await.into_iter().map(|file| file.path().to_owned()).collect()
        } else {
            dialog
                .add_filter("XQF 棋谱", &["xqf"])
                .pick_files()
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|file| file.path().to_owned())
                .collect()
        };
        read_selection(paths, folder)
    }
}

#[cfg(windows)]
fn native_dialog(owner: isize, folder: bool) -> windows::core::Result<Vec<PathBuf>> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::{
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND},
            System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize},
            UI::Shell::{
                Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
                FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
            },
        },
        core::{HRESULT, w},
    };

    // 对话框及 COM 接口在同一后台 STA 线程创建、使用并释放。
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
            if folder {
                options |= FOS_PICKFOLDERS;
                dialog.SetTitle(w!("导入棋书文件夹"))?;
            } else {
                options |= FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST;
                dialog.SetTitle(w!("导入 XQF 棋谱"))?;
                dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("XQF 棋谱"),
                    pszSpec: w!("*.xqf"),
                }])?;
            }
            dialog.SetOptions(options)?;
            dialog.SetOkButtonLabel(w!("导入"))?;
            if let Err(e) = dialog.Show(Some(HWND(owner as *mut _))) {
                return if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    Ok(Vec::new())
                } else {
                    Err(e)
                };
            }
            let items = dialog.GetResults()?;
            let mut paths = Vec::new();
            for index in 0..items.GetCount()? {
                let raw = items.GetItemAt(index)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = PathBuf::from(OsString::from_wide(raw.as_wide()));
                CoTaskMemFree(Some(raw.0.cast()));
                paths.push(path);
            }
            Ok(paths)
        })();
        CoUninitialize();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_selection_keeps_relative_chapter_paths_and_only_xqf_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("马炮争雄");
        fs::create_dir_all(root.join("第一章")).unwrap();
        fs::write(root.join("第一章/01.XQF"), b"first").unwrap();
        fs::write(root.join("02.xqf"), b"second").unwrap();
        fs::write(root.join("说明.txt"), b"ignored").unwrap();
        let mut selection = read_selection(vec![root], true).unwrap().unwrap();
        assert_eq!(selection.folder_name.as_deref(), Some("马炮争雄"));
        selection.files.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(selection.files.len(), 2);
        assert_eq!(selection.files[0].relative_path, "第一章/01.XQF");
        assert_eq!(selection.files[0].data.as_deref(), Ok(b"first".as_slice()));
        assert_eq!(selection.files[1].relative_path, "02.xqf");
    }

    #[test]
    fn multiple_files_preserve_read_errors_and_cancel_is_empty() {
        let temp = tempfile::tempdir().unwrap();
        let valid = temp.path().join("valid.xqf");
        fs::write(&valid, b"valid").unwrap();
        let selection = read_selection(vec![valid, temp.path().join("missing.XQF")], false)
            .unwrap()
            .unwrap();
        assert!(selection.folder_name.is_none());
        assert_eq!(selection.files[0].relative_path, "valid.xqf");
        assert!(selection.files[0].data.is_ok());
        assert!(selection.files[1].data.is_err());
        assert!(read_selection(vec![], true).unwrap().is_none());
    }
}
