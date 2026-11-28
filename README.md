# Φ PhiPsyche

**Operation Lucid Mind · Awakening v0.1**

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
| /clear | Clear in-memory context and last result |
| /quit | Exit |

Chat is ephemeral by default. Journals are explicit plaintext exports, not encrypted or automatically reloaded; avoid sensitive data and shared paths. Existing file permissions are not changed. No autonomous tasks, shell execution, model-driven tool actions or automatic memory writes.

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
2. Dreaming: consented memory selection, source-labeled associative journal and evaluation of symbolic outputs.
3. Independence: direct GGUF backend, native desktop interface and reviewed adapters for PhiBuddy, PhiMemory9 and PhiOS. No existing databases are accessed by v0.1.

## Codex

Curiosity above certainty; awareness above reaction; integration above suppression; experience above dogma; imagination above conformity; discernment above belief; compassion above judgment; truth above comfort; sovereignty above control.

A mind to explore with, not a mind to obey.
