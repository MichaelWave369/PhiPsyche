#!/usr/bin/env bash
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_OS:-}" == Linux ]]
work="$(mktemp -d)"
pid=""
cleanup(){
  if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -p acceptance-receipts "$work/engine" "$work/home" "$work/models" "$work/config" "$work/data" "$work/cache"
# Exact upstream release asset digest from GitHub release metadata.
curl --fail --location --retry 2 --connect-timeout 15 --max-time 600 \
  'https://github.com/ollama/ollama/releases/download/v0.40.19/ollama-linux-amd64.tar.zst' -o "$work/ollama.tar.zst"
echo "8eb99f9dd91c82f4c51a2c891415bfbdf07bd43f627d82514c47dfd613d2070f  $work/ollama.tar.zst" | sha256sum -c -
tar --zstd -xf "$work/ollama.tar.zst" -C "$work/engine"
rm "$work/ollama.tar.zst"
server="$work/engine/bin/ollama"
test -x "$server"
export HOME="$work/home" OLLAMA_MODELS="$work/models" OLLAMA_HOST=127.0.0.1:11434
export OLLAMA_NO_CLOUD=1 OLLAMA_NUM_PARALLEL=1 OLLAMA_MAX_LOADED_MODELS=1
export CUDA_VISIBLE_DEVICES=-1 ROCR_VISIBLE_DEVICES=-1 HIP_VISIBLE_DEVICES=-1 OLLAMA_VULKAN=0
export NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost
if curl --noproxy '*' --silent --max-time 2 http://127.0.0.1:11434/api/version >/dev/null; then
  echo "Ollama fixture port already occupied"; exit 1
fi
"$server" serve >"$work/server.log" 2>&1 &
pid=$!
ready=0
for _ in $(seq 1 120); do
  if ! kill -0 "$pid" 2>/dev/null; then tail -n 60 "$work/server.log"; exit 1; fi
  if curl --noproxy '*' --fail --silent --max-time 2 http://127.0.0.1:11434/api/version >"$work/version.json"; then ready=1; break; fi
  sleep 1
done
[[ "$ready" == 1 ]]
timeout 600 "$server" pull qwen3:0.6b
curl --noproxy '*' --fail --silent --max-time 10 http://127.0.0.1:11434/api/tags >"$work/tags.json"
python3 - "$work" <<'PY'
import json, re, sys
from pathlib import Path
p=Path(sys.argv[1])
v=json.loads((p/"version.json").read_text())
assert v["version"]=="0.40.19", "unexpected server version"
models=json.loads((p/"tags.json").read_text())["models"]
m=[x for x in models if x["name"]=="qwen3:0.6b"]
assert len(m)==1, "fixture model missing"
# The official public tag table exposes a 12-character digest prefix, not
# the full manifest hash. Fail on prefix drift and record the complete digest.
digest=m[0]["digest"].removeprefix("sha256:")
assert re.fullmatch(r"[a-f0-9]{64}",digest) and digest.startswith("7df6b6e09427"), "fixture model digest changed"
(p/"identity.json").write_text(json.dumps({"ollama_version":v["version"],"model_digest":digest,
    "expected_digest_prefix":"7df6b6e09427","engine_sha256":"8eb99f9dd91c82f4c51a2c891415bfbdf07bd43f627d82514c47dfd613d2070f"}))
PY
timeout 900 target/release/examples/provider_acceptance ollama qwen3:0.6b | tee acceptance-receipts/ollama-cpu.json
# The process list is metadata only, not prompt or answer contents.
curl --noproxy '*' --fail --silent --max-time 10 http://127.0.0.1:11434/api/ps >"$work/ps.json"
python3 - "$work" <<'PY'
import json,sys
from pathlib import Path
p=Path(sys.argv[1]); receipt=Path("acceptance-receipts/ollama-cpu.json")
r=json.loads(receipt.read_text())
assert r["passed"] is True and r["non_streaming_elapsed_ms"] is not None
assert [c["name"] for c in r["checks"]]==["chat","cancel_after_delta","dream_recovery","council"]
models=json.loads((p/"ps.json").read_text())["models"]
m=[x for x in models if x["name"]=="qwen3:0.6b"]
assert len(m)==1 and m[0]["size_vram"]==0, "CPU-only residency not established"
r["fixture"]=json.loads((p/"identity.json").read_text())
r["fixture"]["reported_size_vram"]=m[0]["size_vram"]
receipt.write_text(json.dumps(r,indent=2)+"\n")
PY
cp apps/dreamscape/src-tauri/target/release/phipsyche-desktop "$work/PhiPsyche"
set +e
(
  cd "$work"
  XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 timeout 900 dbus-run-session -- xvfb-run -a ./PhiPsyche --ollama-provider-smoke
)
code=$?
set -e
if [[ "$code" != 42 ]]; then
  echo "Ollama desktop acceptance returned $code, expected 42"
  tail -n 60 "$work/server.log"
  exit 1
fi
python3 - "$work" <<'PY'
import json,sys
from pathlib import Path
r={"schema":"phipsyche/desktop-provider-acceptance/v1","passed":True,"platform":"Linux Xvfb WebKitGTK",
   "provider":"Ollama","model":"qwen3:0.6b","fixture":json.loads((Path(sys.argv[1])/"identity.json").read_text()),
   "checks":["native_boot","nine_tabs","keyboard_navigation_and_summary","offline_handoff_preview_and_rejection","research_ancestry_and_rejection","inventory","provider_reset","chat_channel_and_render","dream_isolation","council_channel_and_render","clear"]}
Path("acceptance-receipts/desktop-ollama.json").write_text(json.dumps(r,indent=2)+"\n")
PY
