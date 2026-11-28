"""Run against pinned native PhiMemory9, synthetic disposable DB only."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from phimemory9 import MemoryEngine, MemoryError9
from phimemory9.governance import apply, fingerprint, load_plan, review, save_export, export_digest

binary = Path(sys.argv[1]).resolve()

def run(*args, ok=True):
    result = subprocess.run([str(binary), *map(str,args)], capture_output=True, text=True, encoding="utf-8")
    if (result.returncode == 0) != ok:
        raise AssertionError(result.stderr)
    return result

with tempfile.TemporaryDirectory() as tmp:
    p=Path(tmp)
    engine=MemoryEngine(p/"fixture.sqlite3")
    try:
        blob=engine.create_blob("synthetic")
        root=engine.enter(blob,"fixture first","fixture:root")
        child=engine.renew(root,"fixture revision","fixture reason")
        meta=p/"meta.json"
        save_export(engine,child,meta)
        inspected=json.loads(run("inspect",meta).stdout)
        assert [a["id"] for a in inspected["lineage"]] == [root,child]
        assert "content" not in inspected["lineage"][0]
        full=p/"full.json"
        save_export(engine,child,full,include_content=True,approved_sha256=export_digest(engine,child))
        run("inspect",full,ok=False)
        note=p/"note.txt"
        note.write_text("Synthetic operator interpretation",encoding="utf-8")
        plan=p/"plan.json"
        before=engine.verify()["memories"]
        run("plan",blob,"Fixture operator review",note,"fixture:phipsyche",plan)
        native=load_plan(plan)
        receipt=review(engine,native)
        assert receipt["sha256"]==fingerprint(native)
        assert engine.verify()["memories"]==before
        try:
            apply(engine,native,"0"*64)
        except MemoryError9:
            pass
        else:
            raise AssertionError("incorrect approval accepted")
        result=apply(engine,native,receipt["sha256"])
        assert engine.memory(result["result"]["memory_id"])["content"]=="Synthetic operator interpretation"
        try:
            apply(engine,native,receipt["sha256"])
        except MemoryError9:
            pass
        else:
            raise AssertionError("replay accepted")
        run("plan",blob,"Fixture operator review",note,"fixture:phipsyche",plan,ok=False)
        assert engine.verify()["ok"]
    finally:
        engine.close()
print("Native synthetic R0.4 bridge checks passed")
