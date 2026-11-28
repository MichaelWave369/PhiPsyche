# Operation Resonance — opt-in semantic discovery preview

The Rust example uses Ollama's [embedding API](https://github.com/ollama/ollama/blob/main/docs/api.md#generate-embeddings) at fixed loopback 127.0.0.1:11434, with proxy and redirect disabled, no implicit truncation and bounded response size. Install a local embedding model (for example nomic-embed-text). The operator must verify that Ollama and its chosen model are genuinely local; a tag filter cannot guarantee the behavior of another process.

```sh
ollama pull nomic-embed-text
cargo run --example resonance -- compare-local nomic-embed-text journal.jsonl 1,3,6 0.5 "What is freedom?"
cargo run --example resonance -- benchmark nomic-embed-text 0.5
```

The compare-local command explicitly sends the query and **only selected non-dream user input fields** to the local provider. Up to 32 unique journal line IDs. It excludes generated output, dream seeds, nested excerpts and unrelated records. No model calls are made on invalid selection. Vectors exist in RAM only and are not saved. No automatic selection, context changes, archive access, memory transfer or desktop integration.

Cosine similarity is computed from validated finite nonzero vectors with consistent dimensions. Stable ties use original line IDs. Threshold is an operator-selected number from -1 to 1, not a calibrated probability. Up to nine results. The existing Garden lexical baseline is rebuilt on the same scoped entries and remapped to original IDs. Lexical results have their existing nonzero-overlap cutoff; semantic threshold is separately chosen. Neither score certifies truth or interpretation.

The nine-query synthetic smoke benchmark uses six positive and three negative authored cases, reports top-1 and hit@3 counts and negative abstentions separately for each method. It is not held-out evidence and does not establish model superiority. The fixture is public and intentionally small. Live embedding evaluation, model-version pinning, latency measurement, semantic clustering and desktop integration are future work. Unit tests exercise mocked embeddings, invalid scope and vectors, tie ordering, abstention and metric accounting.
