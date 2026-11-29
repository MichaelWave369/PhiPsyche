"""Fail-closed checks for a downloaded exact-commit Windows candidate."""
import hashlib
import json
import re
import sys
from pathlib import Path

NAMES = {"PhiPsyche.exe", "SHA256SUMS.txt", "LAUNCH-SMOKE.txt",
         "REAL-PROVIDER-SMOKE.json", "OLLAMA-PROVIDER-SMOKE.json", "BUILD-PROVENANCE.json", "README.md", "LICENSE"}
CHECKS = {"native_boot", "nine_tabs", "keyboard_navigation_and_summary",
          "offline_handoff_preview_and_rejection", "research_ancestry_and_rejection",
          "inventory", "provider_reset", "chat_channel_and_render", "dream_isolation",
          "council_channel_and_render", "clear"}

def require(ok, message):
    if not ok:
        raise ValueError(message)

def load(path):
    require(path.stat().st_size <= 65536, "receipt too large")
    def unique(pairs):
        result = {}
        for key, value in pairs:
            require(key not in result, "duplicate JSON field")
            result[key] = value
        return result
    return json.loads(path.read_text(encoding="utf-8-sig"), object_pairs_hook=unique)

def validate(folder, sha, run_id, version):
    require(re.fullmatch(r"[a-f0-9]{40}", sha) is not None, "invalid SHA")
    require(re.fullmatch(r"1\.0\.0-rc\.[1-9][0-9]*", version) is not None, "not a release candidate")
    require({p.name for p in folder.iterdir()} == NAMES, "unexpected artifact inventory")
    for p in folder.iterdir():
        require(p.is_file() and not p.is_symlink(), "not an ordinary file")
    exe = folder / "PhiPsyche.exe"
    require(0 < exe.stat().st_size <= 100 * 1024 * 1024, "invalid executable size")
    digest = hashlib.sha256(exe.read_bytes()).hexdigest()
    require((folder / "SHA256SUMS.txt").read_text().strip() == digest+"  PhiPsyche.exe", "checksum mismatch")
    p = load(folder / "BUILD-PROVENANCE.json")
    r = load(folder / "REAL-PROVIDER-SMOKE.json")
    o = load(folder / "OLLAMA-PROVIDER-SMOKE.json")
    require(p["schema"] == "phipsyche/release-candidate/v1" and p["source_sha"] == sha
            and str(p["run_id"]) == str(run_id) and p["version"] == version
            and p["executable_sha256"] == digest and p["stable"] is False and p["signed"] is False
            and p["windows_launch"] == "passed" and p["windows_real_cpu_provider"] == "passed"
            and p["windows_ollama_cpu_provider"] == "passed", "build provenance mismatch")
    require(r["schema"] == "phipsyche/desktop-provider-acceptance/v1" and r["passed"] is True
            and r["source_sha"] == sha and r["executable_sha256"] == digest
            and r["platform"] == "Windows x64 WebView2" and r["provider"] == "llama.cpp"
            and r["fixture"]["device"] == "CPU" and set(r["checks"]) == CHECKS, "runtime receipt mismatch")
    require(o["schema"] == "phipsyche/desktop-provider-acceptance/v1" and o["passed"] is True
            and o["source_sha"] == sha and o["executable_sha256"] == digest
            and o["platform"] == "Windows x64 WebView2" and o["provider"] == "Ollama"
            and o["model"] == "qwen3:0.6b" and set(o["checks"]) == CHECKS
            and o["fixture"]["device"] == "CPU" and o["fixture"]["reported_size_vram"] == 0
            and o["fixture"]["ollama_version"] == "0.40.19"
            and o["fixture"]["engine_sha256"] == "0114b9f103d783b96f14390cf7f11d0fa360040b3ee9941f370fdee503cca308"
            and re.fullmatch(r"7df6b6e09427[a-f0-9]{52}", o["fixture"]["model_digest"]) is not None,
            "Ollama runtime receipt mismatch")
    require("nine tabs, keyboard navigation" in (folder / "LAUNCH-SMOKE.txt").read_text(encoding="utf-8-sig"), "launch receipt missing")
    return digest

if __name__ == "__main__":
    print(validate(Path(sys.argv[1]), *sys.argv[2:5]))
