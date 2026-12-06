mod engine;
mod game;

use engine::Difficulty;
use game::{EngineReplies, GameService, GameSnapshot, PositionAnalysis, Side};
use std::sync::{Arc, Mutex};
use tauri::Manager;

struct GameState(Arc<Mutex<GameService>>);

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
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            is_debug_build,
            game_new,
            game_make_move,
            game_undo_move,
            game_engine_move,
            game_engine_candidates,
            game_choose_engine_move,
            game_analyze,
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
