mod ai;
mod engine;
mod game;
mod manual_import;
mod manual_library;
mod pgn;
mod saves;
mod settings;

use engine::Difficulty;
use game::{EngineReplies, GameService, GameSnapshot, PositionAnalysis, Side};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

struct GameState(Arc<Mutex<GameService>>);

fn dock_study_panel(main: &WebviewWindow, panel: &WebviewWindow, make_room: bool) -> tauri::Result<()> {
    let mut position = main.outer_position()?;
    let size = main.outer_size()?;
    let scale = main.scale_factor()?;
    let mut width = (300.0 * scale).round() as u32;
    if let Some(monitor) = main.current_monitor()? {
        let area = monitor.work_area();
        let minimum_width = (140.0 * scale).round() as u32;
        width = width.min(area.size.width.saturating_sub(size.width).max(minimum_width));
        let x = (area.position.x + area.size.width as i32 - size.width as i32 - width as i32).max(area.position.x);
        if make_room && position.x > x {
            position.x = x;
            main.set_position(position)?;
        }
    }
    let half = size.height / 2;
    let (offset, height) = if panel.label() == "line-preview" {
        (half, size.height - half)
    } else {
        (0, half)
    };
    panel.set_position(PhysicalPosition::new(position.x + size.width as i32, position.y + offset as i32))?;
    // set_size takes the inner size, while docking aligns the outer edges.
    let outer = panel.outer_size()?;
    let inner = panel.inner_size()?;
    panel.set_size(PhysicalSize::new(
        width.saturating_sub(outer.width.saturating_sub(inner.width)),
        height.saturating_sub(outer.height.saturating_sub(inner.height)),
    ))
}

#[tauri::command]
fn set_study_panel_visible(app: tauri::AppHandle, label: &str, visible: bool) -> Result<(), String> {
    if !matches!(label, "move-history" | "line-preview") {
        return Err("无效的学习面板。".to_owned());
    }
    let panel = app.get_webview_window(label).ok_or("学习面板不可用。")?;
    if !visible {
        return panel.hide().map_err(|error| error.to_string());
    }
    let main = app.get_webview_window("main").ok_or("主窗口不可用。")?;
    dock_study_panel(&main, &panel, true)
        .and_then(|()| panel.show())
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn game_engine_candidates(state: tauri::State<'_, GameState>, game_id: u64, revision: usize) -> Result<EngineReplies, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let request = service.lock().map_err(|_| "棋局状态不可用。")?.prepare_search(game_id, revision)?;
        let evaluations = request.candidates();
        service
            .lock()
            .map_err(|_| "棋局状态不可用。")?
            .finish_candidates(request, evaluations)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn game_choose_engine_move(
    state: tauri::State<'_, GameState>,
    game_id: u64,
    revision: usize,
    movement: String,
) -> Result<GameSnapshot, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        service
            .lock()
            .map_err(|_| "棋局状态不可用。")?
            .choose_reply(game_id, revision, movement)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn practice_evaluate(state: tauri::State<'_, GameState>, moves: Vec<String>, movement: String) -> Result<PositionAnalysis, String> {
    let mut service = state.0.lock().map_err(|_| "棋局状态不可用。")?.practice_service();
    tauri::async_runtime::spawn_blocking(move || service.evaluate_practice(moves, movement))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn game_cancel_analysis(state: tauri::State<'_, GameState>, game_id: u64) -> Result<(), String> {
    state.0.lock().map_err(|_| "棋局状态不可用。")?.cancel_analysis(game_id);
    Ok(())
}

#[tauri::command]
async fn game_analyze(
    state: tauri::State<'_, GameState>,
    game_id: u64,
    revision: usize,
    review_deep: Option<bool>,
) -> Result<Vec<PositionAnalysis>, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let request = {
            let mut game = service.lock().map_err(|_| "棋局状态不可用。")?;
            match review_deep {
                None => game.prepare_analysis(game_id, revision)?,
                Some(_) => game.analysis_request(game_id, revision, review_deep)?,
            }
        };
        let evaluations = request.run();
        service
            .lock()
            .map_err(|_| "棋局状态不可用。")?
            .finish_analysis(request, evaluations)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn game_new(state: tauri::State<'_, GameState>, player_side: Side, difficulty: Difficulty) -> Result<GameSnapshot, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || service.lock().map_err(|_| "棋局状态不可用。")?.new_game(player_side, difficulty))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn game_engine_move(state: tauri::State<'_, GameState>, game_id: u64, revision: usize) -> Result<GameSnapshot, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let request = service.lock().map_err(|_| "棋局状态不可用。")?.prepare_search(game_id, revision)?;
        // Search outside the game lock so leaving the page can cancel it immediately.
        let result = request.run();
        service.lock().map_err(|_| "棋局状态不可用。")?.finish_search(request, result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn game_save(
    app: tauri::AppHandle,
    state: tauri::State<'_, GameState>,
    game_id: u64,
    name: Option<String>,
) -> Result<game::SaveStatus, String> {
    let dir = if name.is_some() {
        saves::directory(&app)?
    } else {
        Default::default()
    };
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || service.lock().map_err(|_| "棋局状态不可用。")?.save_game(&dir, game_id, name))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_status(state: tauri::State<'_, GameState>) -> Result<game::SaveStatus, String> {
    Ok(state.0.lock().map_err(|_| "棋局状态不可用。")?.status())
}

#[tauri::command]
async fn game_preview_save(
    app: tauri::AppHandle,
    state: tauri::State<'_, GameState>,
    file: String,
    modified: u64,
) -> Result<GameSnapshot, String> {
    let dir = saves::directory(&app)?;
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let path = saves::checked_save_path(&dir, &file, modified)?;
        service.lock().map_err(|_| "棋局状态不可用。")?.preview_save(&path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_load(app: tauri::AppHandle, state: tauri::State<'_, GameState>, file: Option<String>) -> Result<Option<game::Loaded>, String> {
    let path = if let Some(file) = file {
        if std::path::Path::new(&file).file_name() != Some(file.as_ref()) {
            return Err("无效文件名".into());
        }
        saves::directory(&app)?.join(file)
    } else {
        let Some(selected) = rfd::AsyncFileDialog::new().add_filter("中国象棋棋谱", &["pgn"]).pick_file().await else {
            return Ok(None);
        };
        selected.path().to_owned()
    };
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || service.lock().map_err(|_| "棋局状态不可用。")?.load(path).map(Some))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_continue_from(
    state: tauri::State<'_, GameState>,
    game_id: u64,
    ply: usize,
    side: Side,
    difficulty: Difficulty,
) -> Result<game::Loaded, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        service
            .lock()
            .map_err(|_| "棋局状态不可用。")?
            .branch(game_id, ply, side, difficulty)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_end(state: tauri::State<'_, GameState>, game_id: u64) -> Result<(), String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        service.lock().map_err(|_| "棋局状态不可用。")?.end_game(game_id);
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn game_undo_move(state: tauri::State<'_, GameState>, game_id: u64, revision: usize) -> Result<GameSnapshot, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || service.lock().map_err(|_| "棋局状态不可用。")?.undo_move(game_id, revision))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn game_make_move(state: tauri::State<'_, GameState>, game_id: u64, revision: usize, movement: String) -> Result<GameSnapshot, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        service
            .lock()
            .map_err(|_| "棋局状态不可用。")?
            .make_move(game_id, revision, movement)
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn is_debug_build() -> bool {
    cfg!(debug_assertions)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let mut engine = app.path().resource_dir()?.join("pikafish/pikafish.exe");
            if cfg!(debug_assertions) && !engine.is_file() {
                engine = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/pikafish/pikafish.exe");
            }
            app.manage(GameState(Arc::new(Mutex::new(GameService::new(engine)))));
            let main = app.get_webview_window("main").expect("main window");
            let mut panels = Vec::new();
            for (label, title) in [("move-history", "着法记录"), ("line-preview", "参考变化预演")] {
                let panel = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
                    .title(title)
                    .decorations(false)
                    .resizable(false)
                    .skip_taskbar(true)
                    .focused(false)
                    .visible(false)
                    .inner_size(300.0, 390.0);
                #[cfg(target_os = "windows")]
                let panel = panel.owner(&main)?;
                let panel = panel.build()?;
                let app_handle = app.handle().clone();
                let close_event = format!("{label}-close");
                panel.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = app_handle.emit_to("main", &close_event, ());
                    }
                });
                panels.push(panel);
            }
            let main_window = main.clone();
            main.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = main_window.emit_to("main", "app-close-requested", ());
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
                    if !main_window.is_minimized().unwrap_or(false) =>
                {
                    for panel in panels.iter().filter(|panel| panel.is_visible().unwrap_or(false)) {
                        let _ = dock_study_panel(&main_window, panel, false);
                    }
                }
                WindowEvent::Destroyed => {
                    for panel in &panels {
                        let _ = panel.destroy();
                    }
                }
                _ => {}
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            is_debug_build,
            settings::load_settings,
            settings::save_settings,
            settings::piece_fonts,
            ai::ai_config,
            ai::ai_save_config,
            ai::ai_test,
            ai::ai_explain,
            set_study_panel_visible,
            game_new,
            game_make_move,
            game_undo_move,
            game_engine_move,
            game_engine_candidates,
            game_choose_engine_move,
            game_analyze,
            game_cancel_analysis,
            practice_evaluate,
            manual_import::pick_xqf_files,
            manual_library::manual_library_load,
            manual_library::manual_library_select_directory,
            manual_library::manual_library_import,
            game_save,
            game_status,
            game_load,
            game_preview_save,
            game_continue_from,
            saves::game_list_saves,
            saves::game_delete_save,
            saves::select_directory,
            game_end
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Ok(mut service) = app.state::<GameState>().0.lock() {
                    service.shutdown();
                }
            }
        });
}
