# Φ PhiPsyche

**Operation Synaptic Garden · v0.3**

A local-first philosophical companion inspired by the approaches of Carl Jung, Alan Watts and Terence McKenna, with an original voice. Not impersonations, independently trained agents, psychotherapy, or a claim of machine consciousness.

> Thoughts may enter the mind, but they cannot act without my will.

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
| /clear | Clear chat, staged journal and last result |
| /quit | Exit |

Chat is ephemeral by default. Journals are explicit plaintext exports, not encrypted or automatically reloaded; avoid sensitive data and shared paths. Existing file permissions are not changed. No autonomous tasks, shell execution, model-driven tool actions or automatic memory writes.

## Living Dreams

Save ordinary conversations with `/save journal.jsonl`, restart, and explicitly load that file with `/load journal.jsonl`. Review the available line numbers with `/memories`. Choose up to three unique non-dream entries in the desired order. `/restore 1,2` replaces existing in-memory chat context; `/dream-memory 1,2 a silver river` instead generates a fictional reflection without changing conversation history. Save that result explicitly to preserve its source file labels, line numbers and the exact bounded excerpts used. Paths are retained locally in exported records but are not sent to the model in the memory-dream prompt.

Imports are limited to 8 MiB and 128 records, parsed completely before use. A failed import clears the staged journal but leaves chat unchanged. Legacy v0.1 exports are compatible. Generated dream entries cannot be selected for restoration or dream memory. User text and generated text are distinguished; imported files and source labels are unverified, editable data, not authenticated provenance or facts. There is no automatic retrieval or background dreaming. Journals remain plaintext; `/clear` does not delete files.

## Synaptic Garden

After loading a journal, try `/find freedom awareness`, `/related 1`, `/themes`, or `/garden`. Inspect suggested records with `/inspect ID`, then explicitly select IDs using the existing restore or dream-memory commands. Discovery never modifies chat, writes memory, or calls Ollama.

The CPU-only deterministic index uses unique lowercase Unicode alphanumeric tokens of 3–48 characters and a small English stop-word list. Only non-dream user-input fields are indexed; generated outputs, drafts and source excerpts are excluded. Each shared token contributes an integer weight of 1 + floor(N / df), where N is the count of eligible records and df is the number containing the token. Results sort by descending score and ascending line ID; links use ordered pairs and themes count distinct records. Each view returns at most nine results. No matches means no suggestions. This is a lexical baseline, not semantic inference, verified provenance, psychological assessment, or a measure of truth. Imported user-input fields remain unverified data. It does not recognize synonyms or infer latent symbolic meaning.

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
2. Dreaming: explicit journal import, selection, restoration and source-labeled dream excerpts implemented; local lexical discovery and pairwise links implemented; semantic retrieval and evaluation of symbolic outputs remain planned.
3. Independence: direct GGUF backend, native desktop interface and reviewed adapters for PhiBuddy, PhiMemory9 and PhiOS. No existing ecosystem databases are accessed by v0.3.

## Codex

Curiosity above certainty; awareness above reaction; integration above suppression; experience above dogma; imagination above conformity; discernment above belief; compassion above judgment; truth above comfort; sovereignty above control.

A mind to explore with, not a mind to obey.
