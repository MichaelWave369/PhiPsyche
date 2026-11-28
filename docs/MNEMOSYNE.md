# Operation Mnemosyne · offline compatibility preview

The bridge targets the existing [PhiMemory9 R0.4 governed plan and privacy export contract](https://github.com/MichaelWave369/PhiMemory9/blob/d897308cb0af166bda9c897eac6ed03d8958577d/docs/GOVERNED_PLANS_R04.md), not the newer Living Memory v1 production integration (HELD). No direct database reads, calls to a model, automatic imports, networking, approval, or mutation.

From PhiPsyche checkout:

```sh
cargo run --example mnemosyne -- inspect metadata.json
cargo run --example mnemosyne -- plan BLOB_ID "Operator reason" note.txt "operator:note" proposed.json
```

Use only a separately prepared operator-authored text file for a plan; review its complete contents and target before exporting. The tool cannot certify authorship. It does not read chat, dreams, lineages or the Continuum archive. The output is a plaintext, unapproved ENTER plan, refuses existing files, and can contain private text. Interrupted writes can leave incomplete files. Source reference is an operator-provided attribution label, not verified identity. No canonical digest is claimed by PhiPsyche.

In a separate PhiMemory9 terminal, using only a disposable synthetic database during this preview:

```sh
phi-memory9 plan-review --db ./lab.sqlite3 --plan ./proposed.json
```

Only the native operator can decide whether to apply the exact reviewed digest with PhiMemory9's own CLI. The fixture test exercises this approval and replay path on a temporary synthetic DB. This is not production authorization.

Metadata inspection accepts only strict metadata_only exports with ordered root-to-tip lineage, bounded records, IDs and fingerprints. Full-content exports are rejected, even if marked approved. IDs and hashes may still reveal information by correlation; metadata is not anonymous or authenticated. Inspection never creates a PhiPsyche memory or transfers data to a model.

The separate Linux compatibility CI pins the native public PhiMemory9 source and checks real native export, plan validation, explicit fixture approval and replay refusal. Core CI retains Windows/Linux unit tests. No desktop bridge, semantic search, live transport, production Living Memory consent mapping, or private-store access is implemented.
