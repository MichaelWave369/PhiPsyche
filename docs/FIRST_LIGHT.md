# Operation First Light — real-provider acceptance

The packaged Windows v1.0.0-rc.1 launch/IPC gate passed at PR #13 head 1e6e09516381f19df413c46373c14466b3bc0fe5 ([run](https://github.com/MichaelWave369/PhiPsyche/actions/runs/46171911259)). This increment adds a separate real CPU inference acceptance workflow, not a stable release.

The isolated Linux CI job downloads llama.cpp b10786 Ubuntu x64 (SHA-256 from [upstream attestation](https://github.com/ggml-org/llama.cpp/attestations/44990064)) and the 398 MB Qwen2.5-0.5B-Instruct Q4_K_M GGUF ([pinned model revision and checksum](https://huggingface.co/bartowski/Qwen2.5-0.5B-Instruct-GGUF/blob/03cf8f936993d74442d3fae691621dc5f16c9e9f/Qwen2.5-0.5B-Instruct-Q4_K_M.gguf)). Both files must match pinned SHA-256 before use. The small model is a structural smoke fixture, not a recommended philosophical companion. Downloads are public dependencies, not private data. CPU-only server binds 127.0.0.1:8080 and is terminated on exit. No weights or server binaries are distributed in the PhiPsyche artifact.

The example runs model inventory, fixed synthetic streaming diagnostics, chat, cancellation after a real nonempty delta with byte-identical prior history, a fresh isolated dream after cancellation, and the four-stage Council. Reports contain structural checks and elapsed/character metrics only, no generated text, private inputs, archive reads or writes. A successful receipt is uploaded only after all checks pass. This does not validate philosophical quality, model safety, actual GPU acceleration, native desktop real-provider IPC, or production integration.

For explicit local testing after starting your own trusted provider and verifying its configuration, use:

```powershell
cargo run --release --example provider_acceptance -- ollama qwen3:4b
cargo run --release --example provider_acceptance -- llama_cpp phipsyche-local
```

Choose a model actually advertised by the selected provider. The test can take several minutes, particularly Council, and uses existing cooperative cancellation. Compare cold and warm runs while recording quantization and hardware separately. The CI fixture does not run against Ollama; the local command supports it, but its live execution remains unverified. Stable release stays held pending actual CI results and real Windows operator acceptance.
