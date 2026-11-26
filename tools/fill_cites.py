# Fills each topic's "citations" from extracted/citations.json using the ids its sections cite.
import json, sys, pathlib
subj = pathlib.Path(sys.argv[1])
index = {c["id"]: c for c in json.load(open(subj / "extracted/citations.json"))}
for p in sorted((subj / "topics").glob("unit-*-topic-*.json")):
    if p.name.endswith(".scene.json"):
        continue
    t = json.load(open(p))
    ids = []
    for s in t["sections"]:
        for c in s.get("cites", []):
            if c not in ids:
                ids.append(c)
    missing = [i for i in ids if i not in index]
    t["citations"] = [index[i] for i in ids if i in index]
    json.dump(t, open(p, "w"), indent=2, ensure_ascii=False); open(p, "a").write("\n")
    print(p.name, len(t["citations"]), "citations", "MISSING " + str(missing) if missing else "")
