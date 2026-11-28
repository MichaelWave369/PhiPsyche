# Dreamscape desktop preview (v0.6 · Lucid Flow)

A bundled Tauri 2 interface for the existing PhiPsyche Rust core, not a published installer. No npm or external frontend server is needed. Install stable Rust, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (Windows: MSVC C++ build tools and WebView2; Linux: WebKitGTK 4.1 development libraries), and local Ollama. Then from the repository root:

```sh
ollama pull qwen3:4b
cargo run --manifest-path apps/dreamscape/src-tauri/Cargo.toml
```

Start Ollama locally if needed. A model change resets the workspace after confirmation. Inference uses the existing loopback provider; do not select cloud-backed models. The app runs each operation on a blocking worker and serializes workspace commands. Chat, Council and both dream modes now stream actual Ollama NDJSON response deltas through a per-run Tauri channel. Council stages are shown individually. Cancel requests are cooperative: the request is acknowledged while a worker is active, but a blocked HTTP read may not return until its existing timeout (up to 180 seconds per provider request). Partial results are discarded; cancellation after the completion gate is too late. Lineage proposals remain non-streaming. A Council may take several minutes. No installer, hardware or visual runtime validation is claimed.

Four tabs expose chat, seed or selected-memory dreams, lexical memory discovery and branching reinterpretation. Imported files are staged in RAM via the file picker. Choose up to three non-dream records before explicit restore or dream actions. The Garden graph shows the strongest lexical edges only; inspect entries and matching words before using them. Lineage proposals require explicit review and acceptance. No automatic memory ingestion, background inference, shell or network plugin is exposed.

The latest completed reflection can be exported to a new JSONL file. Existing paths are refused; use an absolute path for predictable location. The desktop does not append to existing journals; the CLI remains available for appending. Accepted lineages can be saved to new JSON files and reloaded. All files are plaintext and editable, not authenticated or encrypted; interrupted writes may leave partial files. Clear or close discards RAM data, not saved files. No data migration or ecosystem integration.

CI checks the original core and separately compiles/tests the desktop on Windows and Linux. Manual smoke checklist: launch, switch tabs, send a local-model reflection, import a journal, inspect a line, select and dream, approve/reject a lineage proposal, export/reload, reset and clear, and verify no unexpected remote traffic. These runtime checks are not implied by compilation.
