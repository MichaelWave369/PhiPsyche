# Operation Trinity — offline operator note handoff

Reviewed interfaces: PhiBuddy commit 5832141379174938bdd4d5487c698e228ccb9537 (native memory add/list/search/forget), PhiMemory9 commit d897308cb0af166bda9c897eac6ed03d8958577d (R0.4 reviewed ENTER plans), PhiOS commit 1b8ad4beae527279a38a8ae103c24b08c1152d0f (capability is not authority). PhiOS integration is HELD, not an app registration or launch contract.

Trinity prepares a strict offline operator-declared note packet from a separately authored text file and explicit source label. No conversation extraction, dream promotion, model call, database access, subprocess, network or automatic import. Source label and authorship are declared, not independently authenticated; the schema conveys zero authority. Limits match the narrower consumer (4096 Unicode characters content, 1024 source label, 32 KiB packet); the native PhiMemory9 plan also enforces its 16 KiB serialized limit. Existing output paths are refused. Files are plaintext.

```powershell
cargo run --example trinity -- prepare note.txt "operator:reflection" handoff.json
cargo run --example trinity -- inspect handoff.json
cargo run --example trinity -- buddy-draft handoff.json
cargo run --example trinity -- memory-plan handoff.json BLOB_ID "Explicit review reason" enter.json
```

The Buddy draft is data, not an executable command. Review its exact text and source label, then enter them manually using PhiBuddy's native Memory UI or memory add command (private CLI arguments may be exposed in process listings/history). Never paste an unreviewed command from a note. For PhiMemory9, choose the database and blob independently, then use native plan-review and explicit matching apply-plan approval. There is no shared database, distributed transaction, cross-store identity or deletion sync. The two consumers can each store copies; delete each separately. No automatic retrieval or prompt injection. PhiBuddy may accept duplicate manual notes; PhiMemory9 native plan replay remains refused. The packet does not grant any approval, and its contents are not a verified claim or evidence.

The new CI fixture checks the actual pinned native PhiBuddy CLI and native PhiMemory9 Python governance against disposable synthetic stores, including explicit add/search/delete, wrong approval rejection and replay refusal. This is compatibility testing, not a production integration. No changes to either upstream repository or PhiOS. Existing Mnemosyne workflow remains separate. RC3 Windows real-provider acceptance passed at PR #16 ([run](https://github.com/MichaelWave369/PhiPsyche/actions/runs/46186850969)); no personal hardware or GPU acceptance yet.
