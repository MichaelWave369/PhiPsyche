#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod workspace;
mod archive;
mod convergence;
mod symbiosis;
mod logos_adapter;
use convergence::{Discovery, Request};
use phipsyche::resonance::LocalEmbed;
use archive::{ArchiveAction, Store};
use tauri::Manager;
use phipsyche::backends::{Backend, Provider};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tauri::{State, ipc::Channel};
use phipsyche::streaming::{Event, RunControl};
use serde::Serialize;
use workspace::{Action, Workspace};

type Runtime = Arc<Mutex<Option<Workspace<Backend>>>>;
type Active = Arc<Mutex<Option<(String, Arc<RunControl>)>>>;

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Notice {
    Started,
    Update { event: Event },
}

#[tauri::command]
fn cancel(active: State<'_, Active>, run_id: String) -> Result<bool, String> {
    let guard = active.lock().map_err(|_| "Run registry unavailable".to_owned())?;
    Ok(guard.as_ref().filter(|(id, _)| id == &run_id).map(|(_, c)| c.cancel()).unwrap_or(false))
}

#[tauri::command]
async fn stream(state: State<'_, Runtime>, active: State<'_, Active>, run_id: String,
    action: Action, on_event: Channel<Notice>) -> Result<Value, String> {
    if run_id.is_empty() || run_id.len() > 80 { return Err("Invalid run ID".into()); }
    if !matches!(&action, Action::Reflect { .. } | Action::DreamMemory { .. }) {
        return Err("Unsupported streaming action".into());
    }
    let shared = Arc::clone(state.inner());
    let registry = Arc::clone(active.inner());
    let control = Arc::new(RunControl::default());
    {
        let mut guard = registry.lock().map_err(|_| "Run registry unavailable".to_owned())?;
        if guard.is_some() { return Err("Generation already active".into()); }
        *guard = Some((run_id.clone(), Arc::clone(&control)));
    }
    let cleanup = Arc::clone(&registry);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = shared.try_lock().map_err(|_| "Workspace busy or unavailable".to_owned())?;
        if guard.is_none() {
            let model = "qwen3:4b".to_owned();
            let backend = Backend::new(Provider::Ollama, &model).map_err(|e| e.to_string())?;
            *guard = Some(Workspace::new(backend, Backend::label(Provider::Ollama, &model)));
        }
        on_event.send(Notice::Started).map_err(|e| e.to_string())?;
        guard.as_mut().ok_or_else(|| "Workspace unavailable".to_owned())?
            .apply_stream(action, &control, &mut |event| {
                on_event.send(Notice::Update { event }).map_err(|e| e.to_string().into())
            }).map_err(|e| e.to_string())
    }).await;
    if let Ok(mut guard) = cleanup.lock() {
        if guard.as_ref().map(|(id, _)| id == &run_id).unwrap_or(false) { *guard = None; }
    }
    result.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn dispatch(state: State<'_, Runtime>, action: Action) -> Result<Value, String> {
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = shared.try_lock().map_err(|_| "Workspace busy or unavailable".to_owned())?;
        if let Action::Reset { model, provider } = &action {
            let backend = Backend::new(*provider, model).map_err(|e| e.to_string())?;
            *guard = Some(Workspace::new(backend, Backend::label(*provider, model)));
            return Ok(guard.as_ref().expect("initialized").view());
        }
        if guard.is_none() {
            let model = "qwen3:4b".to_owned();
            let backend = Backend::new(Provider::Ollama, &model).map_err(|e| e.to_string())?;
            *guard = Some(Workspace::new(backend, Backend::label(Provider::Ollama, &model)));
        }
        guard.as_mut().ok_or_else(|| "Workspace unavailable".to_owned())?
            .apply(action).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn archive_command(app: tauri::AppHandle, state: State<'_, Runtime>, action: ArchiveAction) -> Result<Value,String> {
    let dir=app.path().app_local_data_dir().map_err(|e|e.to_string())?;
    let shared=Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard=shared.try_lock().map_err(|_|"Workspace busy or unavailable".to_owned())?;
        if guard.is_none() {
            let model="qwen3:4b".to_owned();
            let backend=Backend::new(Provider::Ollama, &model).map_err(|e|e.to_string())?;
            *guard=Some(Workspace::new(backend,Backend::label(Provider::Ollama,&model)));
        }
        std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
        let mut store=Store::open(&dir.join("continuum.sqlite3")).map_err(|e|e.to_string())?;
        guard.as_mut().ok_or_else(||"Workspace unavailable".to_owned())?
            .archive(&mut store,action).map_err(|e|e.to_string())
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
async fn discover(app: tauri::AppHandle, state: State<'_, Runtime>, request: Request) -> Result<Value,String> {
    let dir=app.path().app_local_data_dir().map_err(|e|e.to_string())?;
    let shared=Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        // Serialize with generation and archive commands. No state writes.
        let guard=shared.try_lock().map_err(|_|"Workspace busy or unavailable".to_owned())?;
        let backend=LocalEmbed::new(&request.model).map_err(|e|e.to_string())?;
        match request.scope {
            Discovery::Journal { ids } => guard.as_ref().ok_or_else(||"No workspace".to_owned())?
                .compare_journal(&backend,&ids,&request.query,request.threshold).map_err(|e|e.to_string()),
            Discovery::Sessions { ids } => {
                let path=dir.join("continuum.sqlite3");
                if !path.is_file(){return Err("No saved archive".into());}
                let store=Store::open(&path).map_err(|e|e.to_string())?;
                convergence::session_compare(&backend,&store,&ids,&request.query,request.threshold).map_err(|e|e.to_string())
            }
        }
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
async fn provider_diagnostics(state: State<'_, Runtime>, provider: Provider, model: Option<String>) -> Result<Value,String> {
    let shared=Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard=shared.try_lock().map_err(|_|"Workspace busy or unavailable".to_owned())?;
        match model {
            None => serde_json::to_value(phipsyche::diagnostics::inventory(provider).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
            Some(model) => serde_json::to_value(phipsyche::diagnostics::smoke(provider,&model).map_err(|e|e.to_string())?).map_err(|e|e.to_string())
        }
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
async fn trinity_handoff(action: symbiosis::Action) -> Result<Value,String> {
    tauri::async_runtime::spawn_blocking(move || symbiosis::apply(action).map_err(|e|e.to_string()))
        .await.map_err(|e|e.to_string())?
}

#[tauri::command]
async fn logos_research(action: logos_adapter::Action) -> Result<Value,String> {
    tauri::async_runtime::spawn_blocking(move || logos_adapter::apply(action).map_err(|e|e.to_string()))
        .await.map_err(|e|e.to_string())?
}

// Only an explicit process argument enables this isolated launch check.
struct LaunchSmoke { enabled: bool, real_provider: bool, ollama: bool }

#[tauri::command]
fn launch_smoke_enabled(mode: State<'_, LaunchSmoke>) -> bool { mode.enabled }

#[tauri::command]
fn launch_smoke_real_provider(mode: State<'_, LaunchSmoke>) -> bool { mode.real_provider }

#[tauri::command]
fn launch_smoke_ollama(mode: State<'_, LaunchSmoke>) -> bool { mode.ollama }

#[tauri::command]
async fn finish_launch_smoke(app: tauri::AppHandle, mode: State<'_, LaunchSmoke>, passed: bool) -> Result<(),String> {
    if !mode.enabled { return Err("launch smoke not enabled".into()); }
    // A distinct exit code prevents an ordinary window close from counting as success.
    app.exit(if passed {42} else {43});
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let ollama = args.iter().any(|arg| arg == "--ollama-provider-smoke");
    let real_provider = ollama || args.iter().any(|arg| arg == "--real-provider-smoke");
    let enabled = real_provider || args.iter().any(|arg| arg == "--launch-smoke");
    tauri::Builder::default()
        .manage(LaunchSmoke { enabled, real_provider, ollama })
        .manage(Runtime::default())
        .manage(Active::default())
        .invoke_handler(tauri::generate_handler![dispatch, stream, cancel, archive_command, discover, provider_diagnostics, trinity_handoff, logos_research, launch_smoke_enabled, launch_smoke_real_provider, launch_smoke_ollama, finish_launch_smoke])
        .run(tauri::generate_context!())
        .expect("Dreamscape runtime failed");
}
