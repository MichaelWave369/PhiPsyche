#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod workspace;
use phipsyche::Ollama;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tauri::State;
use workspace::{Action, Workspace};

type Runtime = Arc<Mutex<Option<Workspace<Ollama>>>>;

#[tauri::command]
async fn dispatch(state: State<'_, Runtime>, action: Action) -> Result<Value, String> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = shared.try_lock().map_err(|_| "Workspace busy or unavailable".to_owned())?;
        if let Action::Reset { model } = &action {
            let backend = Ollama::new(model.clone()).map_err(|e| e.to_string())?;
            *guard = Some(Workspace::new(backend, model.clone()));
            return Ok(guard.as_ref().expect("initialized").view());
        }
        if guard.is_none() {
            let model = "qwen3:4b".to_owned();
            let backend = Ollama::new(model.clone()).map_err(|e| e.to_string())?;
            *guard = Some(Workspace::new(backend, model));
        }
        guard.as_mut().ok_or_else(|| "Workspace unavailable".to_owned())?
            .apply(action).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .manage(Runtime::default())
        .invoke_handler(tauri::generate_handler![dispatch])
        .run(tauri::generate_context!())
        .expect("Dreamscape runtime failed");
}
