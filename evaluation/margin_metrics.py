"""Issue #8. All denominators include abstentions. Never select on old panels."""
from collections import defaultdict

from margin_build import SIZE
from margin_patch import CANDIDATES
from mode_metrics import delta, groups, guard, stats
from mode_pairs import pairs


def parallel_factors(v):
    if not 0 <= v < 32:
        raise ValueError("unknown parallel cell")
    return (("three" if v & 1 else "one"), ("strong" if v & 2 else "soft"),
            ("sixth" if v & 4 else "no-sixth"), ("b7" if v & 8 else "no-b7"),
            ("broken" if v & 16 else "together"))


def panel(rows, name):
    matched = list(pairs(rows, name))
    table = groups(matched)
    buckets = defaultdict(list)
    for identity, pair in zip(rows, matched, strict=True):
        if pair.family.startswith("parallel-"):
            tags = list(parallel_factors(int(identity.split("/")[-1])))
            if "one" in tags and "sixth" in tags:
                tags.extend(["single", "single/" + tags[4], "single/" + tags[3],
                             "single/" + pair.family])
            for tag in tags:
                for label in (tag, tag + "/" + pair.mode):
                    buckets[label].append(pair)
                    buckets[label + ("/short" if pair.short else "/long")].append(pair)
    table.update({k: stats(v) for k, v in buckets.items()})
    return table


def invariant_failures(rows, name):
    """The same positive f64 bits order by magnitude for valid confidences."""
    for identity, row in rows.items():
        a, x = row["baseline"]
        b, y = row[name]
        if (a and a.split()[0]) != (b and b.split()[0]):
            return ["tonic/availability changed at " + identity]
        if not 0 <= y <= x <= 0x3FF0000000000000 or (a == b and x != y):
            return ["confidence changed outside budget at " + identity]
    return []


def gates(table):
    sizes = {"all": (SIZE, 13056), "parallel": (12288, 12288),
             "single/major": (1536, 1536), "single/minor": (1536, 1536),
             "relative": (384, 384), "harmonic": (384, 384),
             "open": (96, 0), "mixed": (192, 0)}
    for name, expected in sizes.items():
        r = table[name]
        if (r["n"], r["labelled"]) != expected:
            raise ValueError(f"unexpected cohort {name}")
    failures = []
    for name in ("single/major", "parallel/major", "parallel"):
        if delta(table[name]) <= 0:
            failures.append(name + " must improve")
    for name, field, budget in (
        ("parallel/minor", "key", 50), ("parallel/minor", "parallel", 25),
        ("parallel/short", "key", 25), ("all/short", "key", 25),
        ("relative", "key", 0), ("relative", "relative", 0),
        ("harmonic", "key", 0), ("harmonic/minor", "key", 0),
    ):
        if not guard(table, name, field, budget):
            failures.append(name + " " + field)
    for name in ("all", "parallel", "single/major", "mixed", "open"):
        for field in ("tonic", "unknown"):
            if delta(table[name], field):
                failures.append(name + " " + field)
    families = [k for k in table if k.startswith("family/parallel-") and k.count("/") == 1]
    if len(families) != 8 or any(table[k]["n"] != 1536 for k in families):
        raise ValueError("missing parallel families")
    if sum(delta(table[k + "/major"]) > 0 for k in families) < 5:
        failures.append("fewer than five parallel families improve major")
    if any(not guard(table, k, "key", 100) for k in families):
        failures.append("parallel family loss")
    return failures


def decide(rows):
    tables = {k: panel(rows, k) for k in CANDIDATES}
    failures = {k: gates(t) + invariant_failures(rows, k) for k, t in tables.items()}

    def priority(k):
        table = tables[k]
        return (-delta(table["single/major"]), -delta(table["parallel"]),
                table["parallel"]["transitions"]["CW"], CANDIDATES.index(k))

    return failures, min((k for k in CANDIDATES if not failures[k]), key=priority, default=None)
