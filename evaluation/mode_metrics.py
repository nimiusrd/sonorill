"""Matched outcomes and preregistered decision rules for parallel loop keys."""
from collections import Counter, defaultdict
from itertools import permutations

from regression_v2 import summarize, VERSIONS

CANDIDATES = ("final", "early", "both")
TRANSITIONS = tuple(a + b for a, b in permutations("CWU", 2))


def category(outcome):
    if outcome in ("exact", "tonic"):
        return "C"
    return "U" if outcome == "unknown" else "W"


def stats(rows):
    result = summarize(rows)
    counts = Counter(category(r.outcome(r.old)) + category(r.outcome(r.new)) for r in rows)
    result["transitions"] = {k: counts[k] for k in TRANSITIONS}
    return result


def groups(rows):
    """Include mode × length within each family and task, also for tonic-only controls."""
    buckets = defaultdict(list)
    for row in rows:
        task = row.family.split("-")[0]
        levels = ["all", "family/" + row.family]
        if task in ("parallel", "relative", "open", "mixed", "harmonic", "pedal", "rival"):
            levels.append(task)
        length = "short" if row.short else "long"
        for level in levels:
            for suffix in ("", "/" + row.mode):
                label = level + suffix
                buckets[label].append(row)
                buckets[label + "/" + length].append(row)
    return {k: stats(v) for k, v in buckets.items()}


def delta(row, field="key"):
    a, b = (row[v] for v in VERSIONS)
    return b[field] - a[field]


def guard(table, name, field, budget):
    """Allow at most budget basis points loss, without rounding a rate."""
    row = table[name]
    size = row["n" if field in ("tonic", "unknown") else "labelled"]
    if size == 0:
        raise ValueError("no eligible labels")
    signed = delta(row, field) * (-1 if field in ("unknown", "parallel", "relative") else 1)
    return 10000 * signed >= -budget * size


def fresh_gates(table):
    """Identical guards on the training split and the sealed replication."""
    sizes = {"all": (14496, 14400), "parallel": (13824, 13824),
             "relative": (384, 384), "harmonic": (192, 192), "open": (96, 0)}
    for name, (n, labelled) in sizes.items():
        row = table[name]
        if (row["n"], row["labelled"]) != (n, labelled):
            raise ValueError(f"wrong cohort {name}")
    failures = []
    for name in ("parallel", "parallel/major"):
        if delta(table[name]) <= 0:
            failures.append(name + " must improve")
    for name, field, budget in (
        ("parallel/minor", "key", 50), ("parallel/minor", "parallel", 25),
        ("parallel/short", "key", 25), ("relative", "key", 0),
        ("relative", "relative", 0), ("harmonic", "key", 0), ("open", "tonic", 0),
        ("all", "tonic", 25), ("all", "unknown", 25),
        ("parallel", "tonic", 25), ("parallel", "unknown", 25),
    ):
        if not guard(table, name, field, budget):
            failures.append(name + " " + field)
    families = [k for k in table if k.startswith("family/parallel-") and k.count("/") == 1]
    if len(families) != 6:
        raise ValueError("missing parallel families")
    if sum(delta(table[k + "/major"]) > 0 for k in families) < 4:
        failures.append("major gains in fewer than four families")
    if any(not guard(table, k, "key", 100) for k in families):
        failures.append("family loss")
    return failures


def select(tables):
    eligible = [k for k in CANDIDATES if not fresh_gates(tables[k])]
    if not eligible:
        return None

    def priority(k):
        table = tables[k]
        return (k == "both", -delta(table["parallel"]), -delta(table["parallel/major"]),
                CANDIDATES.index(k))

    return min(eligible, key=priority)


def legacy_gates(name, table):
    failures = []
    checks = [(scope, field, 50 if name != "cc0" else 0)
              for scope in ("all", "all/short") for field in ("tonic", "key", "unknown")]
    if name == "v2":
        checks.extend((scope, "key", 0) for scope in
                      ("relative", "parallel", "parallel/major", "parallel/minor", "parallel/short"))
    for scope, field, budget in checks:
        if not guard(table, scope, field, budget):
            failures.append(f"{name}/{scope} {field}")
    return failures
