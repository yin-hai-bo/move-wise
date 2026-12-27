use crate::saves::replace;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::Manager;

const FILENAME: &str = "movewise-books.json";
static LIBRARY_LOCK: Mutex<()> = Mutex::new(());

#[derive(Deserialize, Serialize)]
struct Book {
    name: String,
    // Keep each game's nested move tree intact and avoid the IPC/JSON recursion limit.
    games: Vec<Box<RawValue>>,
}

#[derive(Deserialize, Serialize)]
struct Data {
    version: u32,
    books: Vec<Book>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            version: 1,
            books: Vec::new(),
        }
    }
}

#[derive(Serialize)]
pub struct Library {
    directory: PathBuf,
    books: String,
}

#[derive(Serialize)]
pub struct SavedBook {
    book: String,
    added: usize,
    duplicates: usize,
}

fn config(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("book-directory.json"))
}

fn default_directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().document_dir().map_err(|e| e.to_string())?.join("MoveWise/Books"))
}

fn directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    match fs::read(config(app)?) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == ErrorKind::NotFound => default_directory(app),
        Err(e) => Err(e.to_string()),
    }
}

fn validate_books(books: &[Book]) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Game {
        chapter: String,
        title: String,
        result: String,
        fen: String,
        moves: Option<String>,
        tree: Option<Box<RawValue>>,
    }
    let mut names = HashSet::new();
    for book in books {
        if book.name.trim().is_empty() || !names.insert(&book.name) {
            return Err("棋书名称为空或重复。".into());
        }
        for game in &book.games {
            let game: Game = serde_json::from_str(game.get()).map_err(|e| format!("无效棋谱数据：{e}"))?;
            if game.chapter.is_empty()
                || game.title.is_empty()
                || !matches!(game.result.as_str(), "*" | "1-0" | "0-1" | "1/2-1/2")
                || (game.moves.is_some() == game.tree.is_some())
                || (game.tree.as_ref().is_some_and(|tree| !tree.get().starts_with('{')))
                || (game.tree.is_some() && game.fen.is_empty())
            {
                return Err("棋谱信息不完整。".into());
            }
        }
    }
    Ok(())
}

fn read(dir: &Path) -> Result<Data, String> {
    match fs::read_to_string(dir.join(FILENAME)) {
        Ok(text) => {
            let data: Data = serde_json::from_str(&text).map_err(|e| format!("无法读取棋书库：{e}"))?;
            if data.version != 1 {
                return Err("暂不支持此棋书库文件版本。".into());
            }
            validate_books(&data.books)?;
            Ok(data)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Data::default()),
        Err(e) => Err(format!("无法读取棋书库：{e}")),
    }
}

fn write(dir: &Path, data: &Data) -> Result<(), String> {
    replace(&dir.join(FILENAME), &serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?)
}

fn merge(data: &mut Data, incoming: Book) -> (usize, usize, usize) {
    let index = data.books.iter().position(|book| book.name == incoming.name).unwrap_or_else(|| {
        data.books.push(Book {
            name: incoming.name,
            games: Vec::new(),
        });
        data.books.len() - 1
    });
    let book = &mut data.books[index];
    let original = book.games.len();
    let count = incoming.games.len();
    let mut seen: HashSet<String> = book.games.iter().map(|game| game.get().to_owned()).collect();
    for game in incoming.games {
        if seen.insert(game.get().to_owned()) {
            book.games.push(game);
        }
    }
    let added = book.games.len() - original;
    (index, added, count - added)
}

fn snapshot(directory: PathBuf, data: &Data) -> Result<Library, String> {
    Ok(Library {
        directory,
        books: serde_json::to_string(&data.books).map_err(|e| e.to_string())?,
    })
}

#[tauri::command]
pub fn manual_library_load(app: tauri::AppHandle) -> Result<Library, String> {
    let _lock = LIBRARY_LOCK.lock().map_err(|_| "棋书库不可用。")?;
    let dir = directory(&app)?;
    let data = read(&dir)?;
    snapshot(dir, &data)
}

#[tauri::command]
pub async fn manual_library_select_directory(app: tauri::AppHandle, window: tauri::WebviewWindow, reset: bool) -> Result<Library, String> {
    let selected = if reset {
        Some(default_directory(&app)?)
    } else {
        rfd::AsyncFileDialog::new()
            .set_parent(&window)
            .set_title("选择棋书库存储目录")
            .pick_folder()
            .await
            .map(|folder| folder.path().to_owned())
    };
    let _lock = LIBRARY_LOCK.lock().map_err(|_| "棋书库不可用。")?;
    let Some(dir) = selected else {
        let dir = directory(&app)?;
        return snapshot(dir.clone(), &read(&dir)?);
    };
    let data = read(&dir)?;
    let file = config(&app)?;
    if reset {
        match fs::remove_file(file) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    } else {
        replace(&file, &serde_json::to_vec(&dir).map_err(|e| e.to_string())?)?;
    }
    snapshot(dir, &data)
}

#[tauri::command]
pub fn manual_library_import(app: tauri::AppHandle, folder: PathBuf, book: String) -> Result<SavedBook, String> {
    let _lock = LIBRARY_LOCK.lock().map_err(|_| "棋书库不可用。")?;
    let dir = directory(&app)?;
    if dir != folder {
        return Err("棋书库目录已更改，请重新打开棋书库。".into());
    }
    let mut data = read(&dir)?;
    let incoming: Book = serde_json::from_str(&book).map_err(|e| e.to_string())?;
    validate_books(std::slice::from_ref(&incoming))?;
    if incoming.games.is_empty() {
        return Err("没有可导入的棋谱。".into());
    }
    let (index, added, duplicates) = merge(&mut data, incoming);
    if added > 0 {
        write(&dir, &data)?;
    }
    Ok(SavedBook {
        book: serde_json::to_string(&data.books[index]).map_err(|e| e.to_string())?,
        added,
        duplicates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(name: &str, titles: &[&str]) -> Book {
        Book {
            name: name.into(),
            games: titles
                .iter()
                .map(|title| {
                    RawValue::from_string(
                        serde_json::json!({"chapter":"第一章","title":title,"result":"*","fen":"","moves":"h2e2 {原始评注}"}).to_string(),
                    )
                    .unwrap()
                })
                .collect(),
        }
    }

    #[test]
    fn library_roundtrip_and_repeated_import_preserve_existing_books() {
        let temp = tempfile::tempdir().unwrap();
        let mut data = read(temp.path()).unwrap();
        assert!(data.books.is_empty());
        assert_eq!(merge(&mut data, book("马炮争雄", &["第一局", "第二局"])), (0, 2, 0));
        write(temp.path(), &data).unwrap();
        let mut reopened = read(temp.path()).unwrap();
        assert_eq!(merge(&mut reopened, book("马炮争雄", &["第一局", "第三局"])), (0, 1, 1));
        assert_eq!(merge(&mut reopened, book("其他棋书", &["第一局"])), (1, 1, 0));
        write(temp.path(), &reopened).unwrap();
        let final_data = read(temp.path()).unwrap();
        assert_eq!(final_data.books.len(), 2);
        assert_eq!(final_data.books[0].games.len(), 3);
        assert!(final_data.books[0].games[0].get().contains("原始评注"));
    }

    #[test]
    fn backup_file_can_be_copied_and_read_in_another_directory() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let mut data = Data::default();
        merge(&mut data, book("个人棋书", &["一局"]));
        write(first.path(), &data).unwrap();
        assert!(read(second.path()).unwrap().books.is_empty());
        fs::copy(first.path().join(FILENAME), second.path().join(FILENAME)).unwrap();
        let backup = read(second.path()).unwrap();
        assert_eq!(backup.books[0].games[0].get(), data.books[0].games[0].get());
        assert_eq!(read(first.path()).unwrap().books.len(), 1);
    }

    #[test]
    fn long_nested_move_trees_survive_disk_roundtrip_without_depth_limit() {
        let temp = tempfile::tempdir().unwrap();
        let mut tree = r#"{"movement":"h2e2","comment":"末着","children":[]}"#.to_string();
        for _ in 0..180 {
            tree = format!(r#"{{"movement":"h2e2","comment":"","children":[{tree}]}}"#);
        }
        let raw = RawValue::from_string(format!(r#"{{"chapter":"第一章","title":"长变化","result":"*","fen":"rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C5C1/9/RNBAKABNR w - - 0 1","tree":{{"movement":"","comment":"开局评注","children":[{tree}]}}}}"#)).unwrap();
        let mut data = Data::default();
        merge(
            &mut data,
            Book {
                name: "长谱".into(),
                games: vec![raw],
            },
        );
        write(temp.path(), &data).unwrap();
        let reopened = read(temp.path()).unwrap();
        assert_eq!(reopened.books[0].games[0].get(), data.books[0].games[0].get());
        assert!(snapshot(temp.path().to_owned(), &reopened).unwrap().books.contains("末着"));
    }

    #[test]
    fn refuses_corrupt_or_unknown_library_format_without_changing_the_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(FILENAME);
        for text in [
            r#"{"version":2,"books":[]}"#,
            r#"{"version":1,"books":[{"name":"无效","games":[null]}]}"#,
            "invalid json",
        ] {
            fs::write(&path, text).unwrap();
            assert!(read(temp.path()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }
}
