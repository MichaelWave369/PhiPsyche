# Φ PhiPsyche

**Operation Native Voice · desktop v1.0.0-rc.10**

A local-first philosophical companion inspired by the approaches of Carl Jung, Alan Watts and Terence McKenna, with an original voice. Not impersonations, independently trained agents, psychotherapy, or a claim of machine consciousness.

> Thoughts may enter the mind, but they cannot act without my will.

## Dreamscape desktop release candidate (v1.0.0-rc.10)

A native Tauri 2 interface now exposes the existing core in nine workspaces: Conversation, Dream Journal, Synaptic Garden, Metamorphosis, Continuum, Resonance, Diagnostics, Trinity and Logos. See [setup and limitations](apps/dreamscape/README.md). Chat, Council and dreams stream locally with explicit cooperative cancellation. Continuum adds explicit local SQLite session snapshots, parent-linked branches, and a separate searchable dream archive. Convergence brings scoped Resonance comparison into the desktop, including explicitly selected Continuum snapshots. Independence adds an optional local llama.cpp conversational backend and a Windows portable CI artifact workflow. Embodiment adds local provider model inventory, explicit selection and synthetic streaming diagnostics. Awakening adds a packaged executable launch/IPC acceptance gate and synthetic memory lifecycle regression. Incarnation adds a real-provider desktop streaming/IPC acceptance gate on Linux. Sovereign Mind gates the Windows portable artifact on the same real-provider desktop check and adds build-bound receipts. Logos adds a local operator-declared research notebook with branching revisions and contradictory observations. Unification adds keyboard workspace navigation, an in-memory status summary and a manually invoked draft prerelease workflow. RC8 uses native Ollama chat roles with a bounded 2048-token budget, ignores separated thinking and buffers each stage until a complete answer passes markup checks. llama.cpp continues live streaming. True Voice adds a real Ollama Qwen3 CPU acceptance job covering core and packaged Linux desktop IPC. Native Voice requires both real Windows provider fixtures before artifact publication. The original CLI remains available. This is an unsigned release candidate, not a validated stable release.

## First Light real-provider acceptance

A pinned CPU-only llama.cpp/GGUF integration test and an explicit local acceptance example exercise live streaming, cancellation, recovery, dream isolation and Council sequencing. See [First Light](docs/FIRST_LIGHT.md). The First Light CPU fixture passed at PR #14 and the Linux desktop gate passed at PR #15. The Windows real-provider gate passed at PR #16.

## Trinity offline handoff preview

A strict operator-declared note can produce a PhiBuddy manual-entry draft or an unapproved PhiMemory9 ENTER plan. See [Trinity](docs/TRINITY.md). No automatic ingestion, shared database, execution or PhiOS authority. Native compatibility passed at PR #17. Symbiosis exposes the same contract in Dreamscape; RC4 desktop acceptance passed at PR #18.

## Mnemosyne offline bridge preview

Inspect metadata-only PhiMemory9 R0.4 exports and create explicitly authored, unapproved ENTER plan files using the Rust example. See [bridge contract and limitations](docs/MNEMOSYNE.md). Production integration remains held; no database or model access occurs.

## Resonance semantic discovery preview

Opt-in scoped local embeddings and lexical comparison, with a nine-query authored smoke benchmark. See [Resonance](docs/RESONANCE.md). No automatic memory integration or live quality claims.

## Run locally

Install stable Rust and Ollama. Start Ollama if it is not running, then:

```sh
ollama pull qwen3:4b
cargo run -- qwen3:4b
```

Use any compatible locally installed Ollama model by passing its tag. On Windows use the same commands in PowerShell. The default provider is fixed to HTTP loopback, with proxies and redirects disabled. Model downloads require network access; the app itself has no remote provider. Ensure your Ollama instance/model is local (not cloud-backed).

| Command | Behavior |
|---|---|
| Plain text | Chat with bounded recent context |
| /mode depth | Symbolism and integration |
| /mode flow | Presence and perspective |
| /mode novelty | Imagination and cultural assumptions |
| /mode council | Three independent drafts, then synthesis |
| /dream a silver river | Explicit imaginative exercise, no automatic chat history |
| /save journal.jsonl | Append last completed reflection, including input and drafts, to plaintext journal |
| /load journal.jsonl | Stage a local journal without changing chat or calling a model |
| /memories | List staged records with line IDs and input previews |
| /find freedom awareness | Rank related user inputs by shared words |
| /related 1 | Find other entries with shared words |
| /themes | Show recurring words across entries |
| /garden | Show strongest pairwise links |
| /inspect 1 | Review the original staged input and generated output |
| /restore 1,2 | Explicitly replace chat context with selected non-dream records |
| /dream-memory 1,2 a silver river | One-shot dream from selected excerpts and seed |
| /reframe 1 | Start a separate lineage from a staged non-dream entry |
| /revise 0 TEXT | Add an operator interpretation branching from root 0 |
| /propose 1 depth QUESTION | Generate one pending alternative from revision 1 |
| /accept / /reject | Explicitly accept or discard a pending model interpretation |
| /lineage | Inspect root excerpt, accepted branches and pending proposal |
| /save-lineage lineage.json | Export accepted branches to a new plaintext file |
| /load-lineage lineage.json | Open an exported lineage, with no model call |
| /close-lineage | Discard in-memory lineage; saved exports unchanged |
| /clear | Clear chat, staged journal, lineage and last result |
| /quit | Exit |

Chat is ephemeral by default. Journals are explicit plaintext exports, not encrypted or automatically reloaded; avoid sensitive data and shared paths. Existing file permissions are not changed. No autonomous tasks, shell execution, model-driven tool actions or automatic memory writes.

## Living Dreams

Save ordinary conversations with `/save journal.jsonl`, restart, and explicitly load that file with `/load journal.jsonl`. Review the available line numbers with `/memories`. Choose up to three unique non-dream entries in the desired order. `/restore 1,2` replaces existing in-memory chat context; `/dream-memory 1,2 a silver river` instead generates a fictional reflection without changing conversation history. Save that result explicitly to preserve its source file labels, line numbers and the exact bounded excerpts used. Paths are retained locally in exported records but are not sent to the model in the memory-dream prompt.

Imports are limited to 8 MiB and 128 records, parsed completely before use. A failed import clears the staged journal but leaves chat unchanged. Legacy v0.1 exports are compatible. Generated dream entries cannot be selected for restoration or dream memory. User text and generated text are distinguished; imported files and source labels are unverified, editable data, not authenticated provenance or facts. There is no automatic retrieval or background dreaming. Journals remain plaintext; `/clear` does not delete files.

## Synaptic Garden

After loading a journal, try `/find freedom awareness`, `/related 1`, `/themes`, or `/garden`. Inspect suggested records with `/inspect ID`, then explicitly select IDs using the existing restore or dream-memory commands. Discovery never modifies chat, writes memory, or calls Ollama.

The CPU-only deterministic index uses unique lowercase Unicode alphanumeric tokens of 3–48 characters and a small English stop-word list. Only non-dream user-input fields are indexed; generated outputs, drafts and source excerpts are excluded. Each shared token contributes an integer weight of 1 + floor(N / df), where N is the count of eligible records and df is the number containing the token. Results sort by descending score and ascending line ID; links use ordered pairs and themes count distinct records. Each view returns at most nine results. No matches means no suggestions. This is a lexical baseline, not semantic inference, verified provenance, psychological assessment, or a measure of truth. Imported user-input fields remain unverified data. It does not recognize synonyms or infer latent symbolic meaning.

## Metamorphosis

Reinterpretation is a separate workspace. After loading a journal, use `/reframe 1` to capture the original bounded input and output excerpts, then `/revise 0 My interpretation` or `/propose 0 depth What else could this mean?`. Review the generated text before `/accept` or `/reject`. Branch from any accepted revision, including root 0, using depth, flow or novelty. Original excerpts and accepted ancestors are not overwritten. Only the selected parent excerpt and root excerpts are supplied to the local model; active chat, other branches and file paths are excluded. Accepted model text remains labeled as reviewed model output, not verified knowledge. No lineage content enters ordinary chat or the Garden index.

A lineage has at most 36 revisions, one pending proposal, and 8192 UTF-8 bytes per interpretation. Save to a **new** plaintext JSON file (existing paths are refused); pending proposals are excluded. Explicit reload validates schema version, bounds, sequential IDs and earlier-parent ancestry, but does not authenticate provenance or approval. Exports are editable, not tamper-proof, and interrupted writes can leave incomplete files. Close the workspace before replacing it; unsaved changes are lost on close, clear or exit. No PhiMemory9 migration or automatic memory integration is performed.

## Architecture

One Rust crate for now. A replaceable Inference trait separates the runtime from Ollama. Council uses one model sequentially, not three resident models. It stores only a completed synthesis in bounded chat context; failure does not commit a partial exchange. The Dream mode is separate from conversation and requires a seed. Prompts encourage epistemic distinctions and human agency but are not guarantees of model behavior.

## Development

```sh
cargo test
cargo check
```

Mock-provider tests cover council routing, failed calls, dream isolation, bounded history, input limits and terminal control-character handling. Real model quality, hardware performance and native GGUF inference require separate validation. This is an initial source preview, not a production release.

## Roadmap

1. Awakening: reproducible CLI, provider contract and regression tests.
2. Dreaming: explicit journal import, selection, restoration and source-labeled dream excerpts implemented; local lexical discovery and pairwise links implemented; branching, explicitly reviewed reinterpretations implemented; semantic retrieval and evaluation of symbolic outputs remain planned.
3. Independence: direct GGUF backend, native desktop interface and reviewed adapters for PhiBuddy, PhiMemory9 and PhiOS. No existing ecosystem databases are accessed by v0.4.

## Codex

Curiosity above certainty; awareness above reaction; integration above suppression; experience above dogma; imagination above conformity; discernment above belief; compassion above judgment; truth above comfort; sovereignty above control.

A mind to explore with, not a mind to obey.
