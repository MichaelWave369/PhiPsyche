"""Pinned native CLI + native governance compatibility, disposable synthetic databases only."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from phimemory9 import MemoryEngine, MemoryError9
from phimemory9.governance import load_plan, review, apply

trinity, buddy = map(lambda p: str(Path(p).resolve()), sys.argv[1:3])
def run(binary, *args, ok=True):
    p = subprocess.run([binary, *map(str,args)], capture_output=True, text=True, encoding="utf-8", timeout=60)
    assert (p.returncode == 0) == ok, p.stderr
    return p.stdout

with tempfile.TemporaryDirectory() as tmp:
    p=Path(tmp)
    note=p/"note.txt"
    content="Synthetic operator note: prefer uncertainty over unsupported claims."
    source="fixture:trinity"
    note.write_text(content,encoding="utf-8")
    packet=p/"packet.json"
    run(trinity,"prepare",note,source,packet)
    run(trinity,"prepare",note,source,packet,ok=False)
    draft=json.loads(run(trinity,"buddy-draft",packet))
    assert draft["status"]=="unapproved_manual_entry"
    db=p/"buddy.sqlite3"
    assert json.loads(run(buddy,"--db",db,"memory","list"))==[]
    # Only this fixture explicitly invokes the native consumer; the bridge never does.
    saved=json.loads(run(buddy,"--db",db,"memory","add","--text="+draft["text"],"--source-ref="+draft["source_ref"]))
    assert saved["content"]==content and saved["source_kind"]=="user_explicit" and saved["source_ref"]==source
    assert len(json.loads(run(buddy,"--db",db,"memory","search","uncertainty")))==1
    engine=MemoryEngine(p/"memory9.sqlite3")
    try:
        blob=engine.create_blob("synthetic")
        count=engine.verify()["memories"]
        plan=p/"enter.json"
        run(trinity,"memory-plan",packet,blob,"Synthetic explicit review",plan)
        native=load_plan(plan)
        receipt=review(engine,native)
        assert engine.verify()["memories"]==count
        try:
            apply(engine,native,"0"*64)
        except MemoryError9:
            pass
        else:
            raise AssertionError("wrong approval accepted")
        result=apply(engine,native,receipt["sha256"])
        assert engine.memory(result["result"]["memory_id"])["content"]==content
        try:
            apply(engine,native,receipt["sha256"])
        except MemoryError9:
            pass
        else:
            raise AssertionError("replay accepted")
        assert engine.verify()["ok"]
    finally:
        engine.close()
    run(buddy,"--db",db,"memory","forget",saved["id"])
    assert json.loads(run(buddy,"--db",db,"memory","list"))==[]
print("Native Trinity synthetic handoff checks passed")
