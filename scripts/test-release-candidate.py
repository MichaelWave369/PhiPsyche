import importlib.util
import json
import tempfile
import unittest
import hashlib
from pathlib import Path

spec = importlib.util.spec_from_file_location("candidate", Path(__file__).with_name("validate-release-candidate.py"))
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)

class ReleaseChecks(unittest.TestCase):
    def test_exact_receipts_and_tampering(self):
        with tempfile.TemporaryDirectory() as tmp:
            d=Path(tmp)
            for name in mod.NAMES:
                (d/name).write_text("fixture")
            sha="a"*40
            digest=hashlib.sha256(b"fixture").hexdigest()
            (d/"SHA256SUMS.txt").write_text(digest+"  PhiPsyche.exe\n")
            (d/"LAUNCH-SMOKE.txt").write_text("nine tabs, keyboard navigation")
            p={"schema":"phipsyche/release-candidate/v1","source_sha":sha,"run_id":"123","version":"1.0.0-rc.10","executable_sha256":digest,"stable":False,"signed":False,"windows_launch":"passed","windows_real_cpu_provider":"passed","windows_ollama_cpu_provider":"passed"}
            r={"schema":"phipsyche/desktop-provider-acceptance/v1","passed":True,"source_sha":sha,"executable_sha256":digest,"platform":"Windows x64 WebView2","provider":"llama.cpp","fixture":{"device":"CPU"},"checks":sorted(mod.CHECKS)}
            (d/"BUILD-PROVENANCE.json").write_text(json.dumps(p))
            (d/"REAL-PROVIDER-SMOKE.json").write_text(json.dumps(r))
            o=dict(r,provider="Ollama",model="qwen3:0.6b",fixture={"device":"CPU","reported_size_vram":0,"ollama_version":"0.40.19","engine_sha256":"0114b9f103d783b96f14390cf7f11d0fa360040b3ee9941f370fdee503cca308","model_digest":"7df6b6e09427"+"a"*52})
            (d/"OLLAMA-PROVIDER-SMOKE.json").write_text(json.dumps(o))
            self.assertEqual(mod.validate(d,sha,"123","1.0.0-rc.10"),digest)
            o["executable_sha256"]="0"*64
            (d/"OLLAMA-PROVIDER-SMOKE.json").write_text(json.dumps(o))
            with self.assertRaises(ValueError): mod.validate(d,sha,"123","1.0.0-rc.10")
            o["executable_sha256"]=digest
            (d/"OLLAMA-PROVIDER-SMOKE.json").write_text(json.dumps(o))
            with self.assertRaises(ValueError): mod.validate(d,"b"*40,"123","1.0.0-rc.10")
            r["checks"].remove("keyboard_navigation_and_summary")
            (d/"REAL-PROVIDER-SMOKE.json").write_text(json.dumps(r))
            with self.assertRaises(ValueError): mod.validate(d,sha,"123","1.0.0-rc.10")
            r["checks"]=sorted(mod.CHECKS)
            (d/"REAL-PROVIDER-SMOKE.json").write_text(json.dumps(r))
            (d/"PhiPsyche.exe").write_text("tampered")
            with self.assertRaises(ValueError): mod.validate(d,sha,"123","1.0.0-rc.10")
if __name__=="__main__": unittest.main()
