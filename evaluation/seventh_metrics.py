"""Fixed cohorts and selection for issue #10. All accuracy denominators include abstentions."""
from collections import defaultdict

from margin_metrics import invariant_failures
from mode_metrics import delta, groups, guard, stats
from mode_pairs import pairs
from mode_trace import NOTES
from seventh_build import SIZE
from seventh_patch import CANDIDATES, factors

SEVENTHS = ("absent", "quiet", "loud")
SIXTHS = ("none", "flat-quiet", "flat-loud", "natural-quiet", "natural-loud")


def decode(v):
    if not 0 <= v < 120:
        raise ValueError("bad parallel variant")
    return (SEVENTHS[v % 3], SIXTHS[v // 3 % 5], ("soft", "strong")[v // 15 % 2],
            ("one", "three")[v // 30 % 2], ("together", "broken")[v // 60])


def check_grid(rows, reserved):
    expected = (("parallel", 8, 120), ("relative", 4, 2), ("harmonic", 2, 8),
                ("mixed", 2, 8), ("open", 2, 8))
    family = int(reserved)
    count = 0
    for name, size, variants in expected:
        for _ in range(size):
            for root, note in enumerate(NOTES):
                modes = {"root": note} if name in ("mixed", "open") else {
                    "M": note + " major", "m": note + " minor"}
                for mode, target in modes.items():
                    for length in ("short", "long"):
                        for v in range(variants):
                            i = f"{name}-{family:02}/{root}/{mode}/{length}/{v}"
                            if i not in rows or rows[i]["target"] != target:
                                raise ValueError("missing input or unexpected label at " + i)
                            count += 1
            family += 2
    if len(rows) != count or count != SIZE:
        raise ValueError("unexpected grid size")


def panel(rows, name, *, details=False):
    matched = list(pairs(rows, name))
    table = groups(matched)
    extra = defaultdict(list)
    for identity, pair in zip(rows, matched, strict=True):
        v = int(identity.rsplit("/", 1)[1])
        if pair.family.startswith("open-"):
            extra["fifth-only" if v >= 4 else "no-third"].append(pair)
        if not pair.family.startswith("parallel-"):
            continue
        seventh, sixth, level, count, onset = decode(v)
        tags = ["no-b7" if seventh == "absent" else "with-b7"]
        if details:
            tags += ["seventh/" + seventh, "sixth/" + sixth, onset, level, count]
        if count == "one" and sixth.startswith("flat"):
            primary = "paired" if seventh == "absent" else "target"
            tags += [primary, primary + "/" + pair.family]
            if details:
                tags += [primary + "/" + k for k in (seventh, sixth, level, onset)]
        for tag in tags:
            extra[tag].append(pair)
            label = tag + "/" + pair.mode
            extra[label].append(pair)
            if tag in ("target", "paired", "no-b7", "with-b7"):
                extra[label + ("/short" if pair.short else "/long")].append(pair)
    table.update({k: stats(v) for k, v in extra.items()})
    return table


def invariants(rows, name):
    errors = invariant_failures(rows, name)
    for i, r in rows.items():
        old, new = r["baseline"][0], r[name][0]
        if old == new:
            continue
        if not old or not new or not old.endswith(" minor") or not new.endswith(" major"):
            return errors + ["unexpected reversal at " + i]
        if i.startswith(("mixed-", "open-")):
            return errors + ["unlabelled control changed at " + i]
    return errors


def gates(table):
    sizes = {"all": (SIZE, 47232), "parallel": (46080, 46080), "target/major": (3072, 3072),
             "paired/major": (1536, 1536), "no-b7": (15360, 15360), "relative": (384, 384),
             "harmonic": (768, 768), "mixed": (384, 0), "no-third": (192, 0), "fifth-only": (192, 0)}
    for name, size in sizes.items():
        if (table[name]["n"], table[name]["labelled"]) != size:
            raise ValueError("unexpected size of " + name)
    errors = []
    for k in ("target/major", "parallel/major", "parallel"):
        if delta(table[k]) <= 0:
            errors.append(k + " must improve")
    for k in ("paired/major", "no-b7", "no-b7/major", "parallel/minor", "parallel/short",
              "parallel/long", "all/short", "relative", "harmonic", "harmonic/minor"):
        if not guard(table, k, "key", 0):
            errors.append(k + " exact loss")
    for k, metric in (("relative", "relative"), ("parallel/minor", "parallel")):
        if not guard(table, k, metric, 0):
            errors.append(k + " " + metric)
    for field in ("tonic", "unknown"):
        if delta(table["all"], field):
            errors.append("changed " + field)
    families = [k for k in table if k.startswith("family/parallel-") and k.count("/") == 1]
    if len(families) != 8 or any(table[k]["n"] != 5760 for k in families):
        raise ValueError("unexpected families")
    for prefix in ("family/", "target/"):
        if sum(delta(table[prefix + k[7:] + "/major"]) > 0 for k in families) < 5:
            errors.append(prefix + "gains in fewer than five families")
    if any(delta(table[k]) < 0 for k in families):
        errors.append("parallel family loss")
    return errors


def select(tables, failures):
    def priority(k):
        t = tables[k]
        profile, vote = factors(k)
        return (-delta(t["target/major"]), -delta(t["parallel"]),
                t["all"]["transitions"]["CW"], vote in ("span", "either"),
                bool(profile and vote), CANDIDATES.index(k))

    return min((k for k in CANDIDATES if not failures[k]), key=priority, default=None)


def decide(rows):
    check_grid(rows, False)
    tables = {k: panel(rows, k) for k in CANDIDATES}
    failures = {k: gates(t) + invariants(rows, k) for k, t in tables.items()}
    return failures, select(tables, failures)
