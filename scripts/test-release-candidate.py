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
            p={"schema":"phipsyche/release-candidate/v1","source_sha":sha,"run_id":"123","version":"1.0.0-rc.6","executable_sha256":digest,"stable":False,"signed":False,"windows_launch":"passed","windows_real_cpu_provider":"passed"}
            r={"schema":"phipsyche/desktop-provider-acceptance/v1","passed":True,"source_sha":sha,"executable_sha256":digest,"platform":"Windows x64 WebView2","provider":"llama.cpp","fixture":{"device":"CPU"},"checks":sorted(mod.CHECKS)}
            (d/"BUILD-PROVENANCE.json").write_text(json.dumps(p))
            (d/"REAL-PROVIDER-SMOKE.json").write_text(json.dumps(r))
            self.assertEqual(mod.validate(d,sha,"123","1.0.0-rc.6"),digest)
            with self.assertRaises(ValueError): mod.validate(d,"b"*40,"123","1.0.0-rc.6")
            r["checks"].remove("keyboard_navigation_and_summary")
            (d/"REAL-PROVIDER-SMOKE.json").write_text(json.dumps(r))
            with self.assertRaises(ValueError): mod.validate(d,sha,"123","1.0.0-rc.6")
            r["checks"]=sorted(mod.CHECKS)
            (d/"REAL-PROVIDER-SMOKE.json").write_text(json.dumps(r))
            (d/"PhiPsyche.exe").write_text("tampered")
            with self.assertRaises(ValueError): mod.validate(d,sha,"123","1.0.0-rc.6")
if __name__=="__main__": unittest.main()
