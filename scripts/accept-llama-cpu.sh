#!/usr/bin/env bash
set -euo pipefail
# Verified artifacts, isolated ephemeral runner; no private input or service credentials.
work="$(mktemp -d)"
pid=""
cleanup() {
  if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -p acceptance-receipts
curl --fail --location --retry 2 --connect-timeout 15 --max-time 300 \
  'https://github.com/ggml-org/llama.cpp/releases/download/b10786/llama-b10786-bin-ubuntu-x64.tar.gz' -o "$work/llama.tar.gz"
echo "79c0a6d479cc306bcac6aa891c3d97e0c32d817e898e32a5947bfe0dd22439ef  $work/llama.tar.gz" | sha256sum -c -
curl --fail --location --retry 2 --connect-timeout 15 --max-time 300 \
  'https://huggingface.co/bartowski/Qwen2.5-0.5B-Instruct-GGUF/resolve/03cf8f936993d74442d3fae691621dc5f16c9e9f/Qwen2.5-0.5B-Instruct-Q4_K_M.gguf' -o "$work/model.gguf"
echo "6eb923e7d26e9cea28811e1a8e852009b21242fb157b26149d3b188f3a8c8653  $work/model.gguf" | sha256sum -c -
tar -xzf "$work/llama.tar.gz" -C "$work"
server="$(find "$work" -type f -name llama-server -print -quit)"
test -n "$server" && test -x "$server"
export LD_LIBRARY_PATH="$(dirname "$server")"
# CPU only, fixed loopback, a disposable model alias.
"$server" -m "$work/model.gguf" --host 127.0.0.1 --port 8080 --alias phipsyche-fixture -c 8192 -ngl 0 -t 4 --parallel 1 >"$work/server.log" 2>&1 &
pid=$!
ready=0
for _ in $(seq 1 120); do
  if ! kill -0 "$pid" 2>/dev/null; then tail -n 80 "$work/server.log"; exit 1; fi
  if curl --noproxy '*' --fail --silent --max-time 2 http://127.0.0.1:8080/health >/dev/null; then ready=1; break; fi
  sleep 1
done
if [[ "$ready" != 1 ]]; then tail -n 80 "$work/server.log"; exit 1; fi
timeout 900 target/release/examples/provider_acceptance llama_cpp phipsyche-fixture | tee acceptance-receipts/llama-cpu.json
if [[ "${PHIPSYCHE_DESKTOP_ACCEPTANCE:-0}" == 1 ]]; then
  cp apps/dreamscape/src-tauri/target/release/phipsyche-desktop "$work/PhiPsyche"
  mkdir -p "$work/config" "$work/data" "$work/cache"
  # Test packaged assets from an unrelated working directory. No user app data.
  set +e
  (
    cd "$work"
    XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" \
      WEBKIT_DISABLE_DMABUF_RENDERER=1 timeout 900 dbus-run-session -- xvfb-run -a ./PhiPsyche --real-provider-smoke
  )
  code=$?
  set -e
  if [[ "$code" != 42 ]]; then
    echo "Real-provider desktop acceptance returned $code, expected 42"
    tail -n 80 "$work/server.log"
    exit 1
  fi
  printf '%s\n' '{"schema":"phipsyche/desktop-provider-acceptance/v1","passed":true,"platform":"Linux Xvfb WebKitGTK","provider":"llama.cpp","model":"phipsyche-fixture","checks":["native_boot","nine_tabs","keyboard_navigation_and_summary","offline_handoff_preview_and_rejection","research_ancestry_and_rejection","inventory","provider_reset","chat_channel_and_render","dream_isolation","council_channel_and_render","clear"]}' > acceptance-receipts/desktop-cpu.json
fi
python3 - <<'PY'
import json
from pathlib import Path
p = Path("acceptance-receipts/llama-cpu.json")
r = json.loads(p.read_text())
assert r["passed"] is True
assert [c["name"] for c in r["checks"]] == ["chat","cancel_after_delta","dream_recovery","council"]
r["fixture"] = {
    "llama_release": "b10786",
    "llama_sha256": "79c0a6d479cc306bcac6aa891c3d97e0c32d817e898e32a5947bfe0dd22439ef",
    "model_revision": "03cf8f936993d74442d3fae691621dc5f16c9e9f",
    "model_sha256": "6eb923e7d26e9cea28811e1a8e852009b21242fb157b26149d3b188f3a8c8653",
    "device": "CPU", "threads": 4, "context": 8192
}
p.write_text(json.dumps(r,indent=2)+"\n")
PY
