mod engine;
mod game;

use engine::Difficulty;
use game::{EngineReplies, GameService, GameSnapshot, PositionAnalysis, Side};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

struct GameState(Arc<Mutex<GameService>>);

fn dock_move_history(main: &WebviewWindow, panel: &WebviewWindow, make_room: bool) -> tauri::Result<()> {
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
    panel.set_position(PhysicalPosition::new(position.x + size.width as i32, position.y))?;
    panel.set_size(PhysicalSize::new(width, size.height / 2))
}

#[tauri::command]
fn set_move_history_visible(app: tauri::AppHandle, visible: bool) -> Result<(), String> {
    let panel = app.get_webview_window("move-history").ok_or("着法记录窗口不可用。")?;
    if !visible {
        return panel.hide().map_err(|error| error.to_string());
    }
    let main = app.get_webview_window("main").ok_or("主窗口不可用。")?;
    dock_move_history(&main, &panel, true)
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
async fn game_analyze(state: tauri::State<'_, GameState>, game_id: u64, revision: usize) -> Result<Vec<PositionAnalysis>, String> {
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let request = service
            .lock()
            .map_err(|_| "棋局状态不可用。")?
            .prepare_analysis(game_id, revision)?;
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
async fn game_save(app: tauri::AppHandle, state: tauri::State<'_, GameState>) -> Result<(), String> {
    let directory = app.path().app_data_dir().map_err(|error| error.to_string())?.join("saves");
    let service = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || service.lock().map_err(|_| "棋局状态不可用。")?.save_game(&directory))
        .await
        .map_err(|error| error.to_string())?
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
            let panel = WebviewWindowBuilder::new(app, "move-history", WebviewUrl::App("index.html".into()))
                .title("着法记录")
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
            panel.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = app_handle.emit_to("main", "move-history-close", ());
                }
            });
            let main_window = main.clone();
            main.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = main_window.emit_to("main", "app-close-requested", ());
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
                    if panel.is_visible().unwrap_or(false) && !main_window.is_minimized().unwrap_or(false) =>
                {
                    let _ = dock_move_history(&main_window, &panel, false);
                }
                WindowEvent::Destroyed => {
                    let _ = panel.destroy();
                }
                _ => {}
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            is_debug_build,
            set_move_history_visible,
            game_new,
            game_make_move,
            game_undo_move,
            game_engine_move,
            game_engine_candidates,
            game_choose_engine_move,
            game_analyze,
            game_save,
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
