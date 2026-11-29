# Dreamscape desktop preview (v1.0.0-rc.7 · First Contact)

A bundled Tauri 2 interface for the existing PhiPsyche Rust core, not a published installer. No npm or external frontend server is needed. Install stable Rust, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (Windows: MSVC C++ build tools and WebView2; Linux: WebKitGTK 4.1 development libraries), and local Ollama. Then from the repository root:

```sh
ollama pull qwen3:4b
cargo run --manifest-path apps/dreamscape/src-tauri/Cargo.toml
```

Start Ollama locally if needed. A model change resets the workspace after confirmation. Inference uses the existing loopback provider; do not select cloud-backed models. The app runs each operation on a blocking worker and serializes workspace commands. Chat, Council and both dream modes now stream actual Ollama NDJSON response deltas through a per-run Tauri channel. Council stages are shown individually. Cancel requests are cooperative: the request is acknowledged while a worker is active, but a blocked HTTP read may not return until its existing timeout (up to 180 seconds per provider request). Partial results are discarded; cancellation after the completion gate is too late. Lineage proposals remain non-streaming. A Council may take several minutes. No installer, hardware or visual runtime validation is claimed.

Four tabs expose chat, seed or selected-memory dreams, lexical memory discovery and branching reinterpretation. Imported files are staged in RAM via the file picker. Choose up to three non-dream records before explicit restore or dream actions. The Garden graph shows the strongest lexical edges only; inspect entries and matching words before using them. Lineage proposals require explicit review and acceptance. No automatic memory ingestion, background inference, shell or network plugin is exposed.

The latest completed reflection can be exported to a new JSONL file. Existing paths are refused; use an absolute path for predictable location. The desktop does not append to existing journals; the CLI remains available for appending. Accepted lineages can be saved to new JSON files and reloaded. All files are plaintext and editable, not authenticated or encrypted; interrupted writes may leave partial files. Clear or close discards RAM data, not saved files. No data migration or ecosystem integration.

CI checks the original core and separately compiles/tests the desktop on Windows and Linux. Manual smoke checklist: launch, switch tabs, send a local-model reflection, import a journal, inspect a line, select and dream, approve/reject a lineage proposal, export/reload, reset and clear, and verify no unexpected remote traffic. These runtime checks are not implied by compilation.

## Continuum archive

The Continuum tab explicitly saves up to six completed context exchanges as an immutable session snapshot, optionally linking a previous saved snapshot as parent. Opening a snapshot replaces chat context only, retains the currently selected inference model, and clears the latest-reflection slot. It does not restore an unlimited transcript, staged journal or lineage. Dream records are separate and inspection-only; source excerpts are retained. Search session titles or dream titles and serialized dream content (literal substring, SQLite ASCII case folding). No inference is performed by archive commands.

The database is `continuum.sqlite3` under Tauri's OS-specific app-local-data directory for labs.phi369.phipsyche. It is created on first archive operation. SQLite schema version 1, transactions, foreign keys and secure_delete are enabled; 256 snapshots and 256 dreams maximum. Delete is explicit; deleting a parent detaches its surviving children. Deletion is not guaranteed forensic erasure and does not clear active context, exports, filesystem backups, or other copies. Database contents are unencrypted. No automatic saves, session autosync, external migration or PhiMemory9 access. This is a bounded snapshot archive, not full conversation recording. Native runtime and real Ollama smoke testing remain required.

## Convergence

The Resonance tab compares semantic and lexical discovery over either 1–32 explicitly specified staged journal lines or 1–5 explicitly specified saved Continuum snapshot IDs (up to 30 exchanges). The latter includes all user-input fields in those snapshots, including duplicates across branches; it preserves snapshot ID and exchange ordinal for inspection. Invalid or missing IDs fail before embedding. No generated responses, dreams, unrelated records or archive writes are part of the comparison. The query and selected user inputs are sent only to the configured loopback Ollama endpoint after confirmation; verify that its model is genuinely local. Install an embedding model separately, e.g. `ollama pull nomic-embed-text`.

Ranked lists and a query-centered graph show returned results, with click/keyboard inspection of exact source inputs. Graph positions are layout only, not vector geometry. Similarity thresholds are not calibrated probabilities. Results and vectors are ephemeral; clearing the workspace, replacing the journal or deleting a snapshot clears visible comparison results. Semantic requests use the existing 180-second HTTP timeout, not streaming cancellation. This is a desktop integration preview, not an installer or validated real-model benchmark. Native launch and visual runtime checks remain outstanding.

## Independence

The desktop supports two explicit conversational providers: Ollama (127.0.0.1:11434) and a separately installed llama.cpp server (127.0.0.1:8080). No URL override, subprocess launching, remote inference, model downloading or implicit provider fallback is added. Install a trusted llama.cpp build and a compatible instruction/chat GGUF model separately. From PowerShell (example paths):

```powershell
.\llama-server.exe -m "C:\Models\model.gguf" --host 127.0.0.1 --port 8080 --alias phipsyche-local -c 8192 -ngl 0
```

For a CUDA-enabled build, try `-ngl 99` instead of `-ngl 0` if the model and KV cache fit GPU memory; measure actual speed/VRAM, and reduce offload if necessary. No hardware benchmark has been performed. Choose llama.cpp and alias phipsyche-local in Dreamscape, then Apply & reset. Verify the selected service is local and not forwarding requests. The HTTP adapter uses the chat-completions SSE format, separates system/user messages, rejects tool-call deltas and incomplete streams, and preserves the existing transactional cancellation gate. Cancellation remains cooperative and bounded by the request timeout. The existing CLI and Resonance embeddings still require Ollama. Archive model labels include the conversational provider; old snapshots stay readable.

Windows CI now builds a release executable after both desktop test jobs pass and uploads a portable preview artifact with README, license and SHA-256 checksum. Download from the workflow run after it succeeds, extract and verify the executable hash. WebView2 and a local inference provider are required; no Rust compiler is required to launch the resulting executable. The artifact is unsigned, not an installer, not a GitHub Release, and is not bundled with llama.cpp or model weights. No native launch or actual provider smoke test has been executed in CI. Direct in-process GGUF inference remains future work.

## Embodiment diagnostics

Use the Diagnostics tab to explicitly query Ollama's /api/tags or llama.cpp's /v1/models on their fixed loopback ports. Inventory requests have an eight-second timeout and bounded response/model counts. An advertised model is not proof of successful loading or local execution. Copying a model ID into provider settings does not activate it; Apply & reset is still explicit. No filesystem model scan, GGUF download, subprocess launch or cloud provider is added.

The synthetic streaming test first checks the advertised model ID and then sends one fixed prompt through the selected conversational backend. It never reads active chat, journals, archives or lineage; only elapsed milliseconds, first nonempty delta latency, character count, delta count and end-to-end characters/s are returned. No response text or measurements are automatically saved. These are wall-clock measures, not tokens/s, GPU telemetry or hardware utilization. The test may include cold model loading and is not cancellable in this preview. Local endpoint configuration must be independently verified. A cloud-labeled model is refused but labels cannot prove offline behavior.

### Windows acceptance (manual; not yet executed)
1. Download the successful Dreamscape CI Windows artifact and extract it. In PowerShell run `Get-FileHash .\PhiPsyche.exe -Algorithm SHA256` and compare with SHA256SUMS.txt.
2. Ensure WebView2 is installed. Launch the executable; verify all seven tabs render and no unexpected remote traffic occurs.
3. Start your local provider separately. Check Diagnostics inventory and run the synthetic streaming test on a selected model. Repeat after warm-up; record model/quantization, context, CPU/GPU offload and actual hardware telemetry separately.
4. Copy the model into settings, explicitly apply, send a chat and Council reflection, cancel a generation, verify no partial record.
5. Import a disposable synthetic journal, inspect/select and dream, approve/reject a lineage proposal, save/open/delete a Continuum snapshot and compare selected inputs with Resonance (requires Ollama embeddings).
6. Close/relaunch; confirm explicitly saved records persist and unsaved chat does not. Report observed failures with OS, provider version and exact build SHA.

CI tests diagnostics parsing, a real loopback HTTP inventory fixture and synthetic mock inference; it does not prove the packaged UI launches, real GGUF inference or hardware acceleration. This remains an unsigned CI preview rather than a public GitHub Release.

## Awakening release candidate

The release-mode Windows job now explicitly enables Tauri's custom protocol and launches a copy of the packaged executable from a separate directory with `--launch-smoke`. The bundled frontend checks a fresh RAM workspace through real IPC, visits all seven tabs and verifies selection/visibility, then clears via IPC. Exit code 42 indicates success; ordinary exit, explicit failure or timeout fails the packaging job. No provider request or archive open occurs during this check. The smoke mode is opt-in; a normal launch does not exit automatically. The uploaded artifact includes a launch receipt only if the check passes.

A desktop adapter lifecycle regression uses synthetic inference and a disposable SQLite file to test completed Council retention, cancellation, selected-memory dream isolation, proposal rejection, explicit save, reopen, and deletion. This is not real model or personal-store validation. The prior manual Windows checklist still applies, including visual appearance, actual local provider generation, CPU/GPU measurements and real operator workflows. This candidate is not a signed installer or a public stable release. Direct GGUF loading, PhiBuddy/PhiOS integrations and production memory interoperability remain deferred.

## First Light

See [real-provider acceptance](../../docs/FIRST_LIGHT.md) for the isolated CPU CI fixture and opt-in local test commands. These complement the packaged launch gate; they do not replace manual Windows acceptance.

## Incarnation: real-provider desktop gate

The pinned First Light CPU fixture passed at PR #14 head 890a828cbcf64d712749562b2a681b2817714427 ([CI](https://github.com/MichaelWave369/PhiPsyche/actions/runs/46174145907)). RC2 extends that workflow to compile a packaged Linux executable and launch a copy from a disposable directory under Xvfb and WebKitGTK. The separate opt-in `--real-provider-smoke` flag runs the seven-tab launch check, queries the actual fixture inventory, resets to the fixed llama.cpp alias, and checks Chat, Dream and Council through actual Tauri streaming channels. It compares every accumulated stage/delta to the final backend record, checks rendered text, verifies dream isolation and clears the RAM workspace. Exit code 42 is required. A separate structural receipt is uploaded only after success; no private records or generated text are published.

The normal app does not run this test automatically. The test assumes a separately started, trusted fixed fixture provider; CI provisions and cleans it up. No model weights are packaged. Linux virtual-display runtime acceptance is not Windows real-provider acceptance, physical display validation, live Ollama or GPU testing. The existing Windows launch gate and CPU cancellation/recovery checks remain intact. Stable release is still held pending new CI and real Windows operator acceptance.

## Sovereign Mind: Windows real-provider acceptance

RC2 passed the Linux packaged real-provider gate at PR #15 head 2b392297a6f1c308a0c2e62b4ced7bf2e416752f ([CI](https://github.com/MichaelWave369/PhiPsyche/actions/runs/46182325415)). RC3 extends the exact Windows packaging job to start a checksum-pinned CPU-only llama.cpp b10786 Windows x64 fixture and the same pinned Qwen2.5-0.5B-Instruct GGUF model. The script is restricted to Windows GitHub Actions runners. The server binds loopback, uses four threads, 8192 context and zero GPU offload. The script refuses an occupied port, verifies both downloads before execution, launches a copy of the packaged executable with --real-provider-smoke, requires exit 42, and stops its own processes on exit. No model weights or provider binary are included in the portable artifact.

The Windows artifact upload is gated on both native boot and real-provider acceptance. REAL-PROVIDER-SMOKE.json records structural checks, fixture hashes and the tested executable SHA-256; BUILD-PROVENANCE.json binds the exact source and workflow run to that same executable. These are CI-generated receipts, not cryptographic signatures or independent attestations. New Windows CI is pending. The current RC is not a stable public release; GPU, live Ollama, physical-display and human acceptance remain outstanding.

For the operator's eventual Windows acceptance, use the Diagnostics tab with a trusted locally installed model, record cold and warm results and compare CPU-only versus CUDA offload under the same model, context and prompt settings. Report model revision/quantization, provider version, device/driver, VRAM and elapsed/first-delta metrics. Do not treat character rate as token throughput. No personal journal is needed for initial acceptance.

## Symbiosis: Trinity workspace

Trinity native consumer compatibility passed at PR #17 ([CI](https://github.com/MichaelWave369/PhiPsyche/actions/runs/46188924979)). The eighth desktop workspace exposes the existing offline handoff contract. Separately type a note and source label, or explicitly choose a bounded UTF-8 JSON packet. Review the normalized packet and manual PhiBuddy note, then optionally export to an absolute new path. Preview a PhiMemory9 ENTER plan with an explicit blob ID and reason before exporting it; edits invalidate the relevant preview. Export uses create-new writes and revalidates the exact staged payload. Clearing the handoff or workspace discards the visible staged note and plan; existing files remain. No automatic copying from chat, archive or dreams, subprocess, consumer database, inference call or native approval. The desktop adapter is stateless; the frontend stages the exact reviewed content. Source claims are not verified; exports are plaintext, and interrupted writes may leave partial files.

Both packaged launch tests now require eight tabs and a synthetic packet/plan preview, rejection of an authority-bearing packet and clearing the handoff. Three new adapter regression tests exercise parsing, bounds and create-new outputs. RC4 CI pending; real GPU, live Ollama and human acceptance remain outstanding. PhiGenesis and PhiOS integration are still held, with no upstream changes.

## Logos: research notebook

RC4 passed all five workflows at PR #18. The ninth workspace records explicit hypotheses, alternatives, predictions, falsifiers, method/baseline/budget descriptions and operator confidence with rationale. Each revision can include one declared observation (supporting, contradictory or ambiguous) with a required source label. Branch from any earlier revision; previous revisions are preserved within the staged dossier, not authenticated. Choose Use as new draft to reuse fields, excluding the prior observation. A dossier is bounded to 36 revisions and 512 KiB compact JSON, with 2048-byte required text fields and 1024-byte source labels. Export committed revisions only to a new absolute path or inspect an existing UTF-8 dossier; no automatic writes. Clear/reset discards RAM. The dossier is plaintext, editable, unverified and conveys zero authority. Confidence is subjective, not a probability; source references are not independently checked. No experiment, model, archive, network or native PhiGenesis import is invoked. PhiGenesis main at 1b30cfaa50fa1579943d76a99a0f01aa639593d8 uses finite, seeded, accounted experiments and held-out evaluation; Logos is only a manual research handoff preparation surface, not a native schema or execution integration. Packaged gates exercise all nine tabs, research branching/contradictory observation display, rejection of elevated authority and clearing. RC5 CI pending.

## Unification

RC5 passed all five CI workflows at PR #19 and on the merged main commit. RC6 adds accessible tab roles, arrow-key wrap, Home/End and a count-only status summary. Navigation stays available during local work; mutation controls remain disabled. The packaged launch gates now exercise keyboard focus, wrap, summary and busy-state navigation. Summary counts describe only the current bounded RAM context and staged records, not the complete saved archive or unsaved draft contents. No data transfer is initiated by navigation.

A manually dispatched release-candidate workflow checks all five exact-main push workflows and the corresponding Windows artifact, validates its receipts and executable hash, and prepares a **draft prerelease** for human review. It does not rebuild, publish a stable release, sign code, or automatically publish anything on merge. See [release procedure](../../docs/RELEASE_CANDIDATE.md). RC6 CI and release workflow execution remain pending.

## First Contact: Ollama answer-only generation

RC6 was launched on the operator's physical Windows machine, but a Council using qwen3:4b returned an empty model response. The exact provider payload was not captured. A plausible cause is thinking-only output exhausting the previous 768-token limit. RC7 sends explicit `think:false` on both Ollama generation paths and raises the bounded prediction budget to 2048 tokens; context remains 8192. Ollama's [thinking documentation](https://docs.ollama.com/capabilities/thinking) describes separate thinking and response fields and model-dependent thinking controls. No raw thinking is displayed or persisted; a thinking-only or length-limited empty completion yields an actionable error, including the failed stage for streaming generation. No automatic retry or partial Council commit. Three new regression tests cover both request shapes, thinking-only and real-answer handling. Actual Qwen3/Ollama validation on the operator's PC remains required; existing llama.cpp CPU CI does not establish it. If the provider cannot suppress thinking, choose an installed non-thinking model or update Ollama. Run Diagnostics before Council, then Companion, then Council. The release candidate has changed, so do not publish RC6 as the corrected build.
