"""How old the newest frame is for each viewer, and how much went into and out of the relay."""
import json, pathlib, sys
d = pathlib.Path(sys.argv[1]); b = dict(l.split() for l in (d / "bytes").read_text().splitlines())
slow, fast = (int((d / n).read_text()) for n in ("slow", "fast"))
res = {"MB_into_relay": round(int(b["into_relay"]) / 1e6, 2), "MB_out_of_relay": round(int(b["out_of_relay"]) / 1e6, 2), "viewers": {}}
for f in sorted(d.glob("v*.csv"), key=lambda p: int(p.stem[1:])):
    shown, newest = [], -1
    rows = sorted(tuple(map(int, l.split(","))) for l in f.read_text().split())
    for t, g, i, c in rows:
        if c > newest: newest = c; shown.append((t, c))
    # just before each new frame the old one is at its oldest
    worst = lambda a, z: round(max(((t2 - c1) / 1e6 for (t1, c1), (t2, _) in zip(shown, shown[1:]) if a <= t2 <= z), default=0), 2)
    res["viewers"][f.stem] = {"frames": len(rows), "shown": len(shown), "worst_age_s": worst(rows[0][0] + 1e6, 1e18), "worst_age_while_slow_s": worst(slow, fast)}
(d / "summary.json").write_text(json.dumps(res, indent=1)); print(json.dumps(res))
