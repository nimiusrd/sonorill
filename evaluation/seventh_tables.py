"""Generate bilingual tables from the #10 paired measurements, without rendering PCM."""
import argparse
from collections import Counter
from hashlib import sha256
from statistics import mean, median

from margin_metrics import panel as panel9
from margin_tables import matched
from mode_metrics import category, delta, stats
from mode_tables import change, header, line, outcomes, panel as panel7, read, show_groups
from regression_v2 import Pair, VERSIONS
from seventh_build import BASE
from seventh_lock import PLAN, SELECTED, SOURCES
from seventh_metrics import check_grid, decode, gates, invariants, panel, select
from seventh_patch import CANDIDATES


def intro(title):
    print(f"# {title}\n")
    print("N includes abstentions, L includes all cases with a mode label. T = correct tonic, "
          "U = unknown (both /N). K = exact key, P = parallel error, R = relative error (all /L). "
          "C = correct for the label, W = decided error. CW is C→W. M/m = major/minor. "
          "Short <8 s. Rows overlap.\n")
    print("未判定を含む全件 N、長短ラベル付き全件 L。T は主音正解、U は未判定（分母 N）。"
          "K は完全一致、P は同主調誤り、R は平行調誤り（分母 L）。C はラベルの範囲で正解、W は判定した誤り。"
          "CW は C→W。M/m は長調/短調。短尺は8秒未満。各行は重複します。\n")
    print("Target = one major third + flat sixth + flat seventh. Paired = same without the seventh. "
          "For minor slices replace the third only. Target は長3度1回＋短6度＋短7度、paired は対応する短7度なし。"
          "短調側は3度を短3度に置換。")


def short_table(t, full=False):
    if full:
        show_groups(t, True)
        return
    tasks = ("all", "parallel", "harmonic", "relative", "mixed", "open", "target", "paired",
             "no-b7", "with-b7", "no-third", "fifth-only")
    keep = {k for k in t if k.split("/")[0] in tasks and k.count("/") <= 1 and "parallel-" not in k}
    keep.update(k for k in t if k.startswith(("target/major/", "paired/major/", "parallel/major/",
                                             "parallel/minor/")))
    show_groups({k: t[k] for k in keep})


def directions(t):
    print("\n### Factors and directions · 条件と誤判定の方向")
    header("Slice", "N / mode", "Major K", "Minor K", "M→m", "m→M", "CW CU WC WU UC UW")
    for name in ("parallel", "no-b7", "target", "paired", "relative", "harmonic", "one", "three",
                 "strong", "soft", "together", "broken", "seventh/absent", "seventh/quiet",
                 "seventh/loud", "sixth/none", "sixth/flat-quiet", "sixth/flat-loud",
                 "sixth/natural-quiet", "sixth/natural-loud", "target/quiet", "target/loud",
                 "target/strong", "target/soft", "target/together", "target/broken",
                 "target/flat-quiet", "target/flat-loud"):
        a, b = (t[name + "/" + mode] for mode in ("major", "minor"))
        if a["n"] != b["n"]:
            raise ValueError("unbalanced modes")
        line(name, a["n"], change(a, "key"), change(b, "key"), change(a, "parallel"),
             change(b, "parallel"), outcomes(t[name]))


def families(rows, name, table):
    print("\n### Families · 系列別の遷移\n")
    print("Row to column order C, W, U. Target rows include major only. "
          "基準→候補を C、W、U の順で行列表示。target 行は長調のみ。")
    header("Family", "N", "T", "K", "U", "M→m", "m→M", "CC CW CU", "WC WW WU", "UC UW UU")
    counts = {}
    for identity, r in rows.items():
        f, _, mode, length, digit = identity.split("/")
        p = Pair(f, length == "short", r["target"], r["baseline"][0], r[name][0])
        transition = category(p.outcome(p.old)) + category(p.outcome(p.new))
        keys = ["family/" + f]
        if f.startswith("parallel-") and mode == "M":
            seventh, sixth, _, count, _ = decode(int(digit))
            if count == "one" and sixth.startswith("flat") and seventh != "absent":
                keys.append("target/" + f + "/major")
        for k in keys:
            counts.setdefault(k, Counter())[transition] += 1
    for k, matrix in sorted(counts.items()):
        row = table[k]
        if sum(matrix.values()) != row["n"]:
            raise ValueError("incomplete transition matrix")
        def arrow(mode):
            group = k + "/" + mode
            if k.startswith("target/"):
                return change(row, "parallel") if mode == "major" else "—"
            return change(table[group], "parallel") if group in table else "—"
        line(k, row["n"], change(row, "tonic"), change(row, "key"), change(row, "unknown"),
             arrow("major"), arrow("minor"),
             *(" ".join(str(matrix[i + j]) for j in "CWU") for i in "CWU"))


def paired(rows, name):
    print("\n### Adding only a flat seventh · 短7度だけを追加\n")
    print("Within each version, compare the same 1,536 major controls to the two levels. "
          "Transitions here mean absent → present. 同じ1,536件を各版内で比較。この表だけは短7度なし→ありの遷移。")
    header("Version", "Level", "N", "T", "K", "U", "M→m", "CW CU WC WU UC UW")
    for version in ("baseline", name):
        for step, label in enumerate(("quiet", "loud"), 1):
            cases = []
            for i, r in rows.items():
                f, _, mode, length, digit = i.split("/")
                if not f.startswith("parallel-") or mode != "M":
                    continue
                seventh, sixth, _, count, _ = decode(int(digit))
                if count != "one" or seventh != "absent" or not sixth.startswith("flat"):
                    continue
                other = rows[i.rsplit("/", 1)[0] + "/" + str(int(digit) + step)]
                if other["target"] != r["target"]:
                    raise ValueError("unmatched target")
                cases.append(Pair(f, length == "short", r["target"], r[version][0], other[version][0]))
            if len(cases) != 1536:
                raise ValueError("missing seventh partner")
            t = stats(cases)
            line(version, label, t["n"], *(change(t, k) for k in ("tonic", "key", "unknown", "parallel")),
                 outcomes(t))


def components(groups):
    print("\n### At the reference tonic · 正解主音での成分\n")
    print("Means on cases reaching the final comparison at that tonic. Each pitch is a centered, "
          "normalized correlation contribution. The b7 column is distinct from the −2p vote. "
          "Final Δ is the last comparison minus the scored gap signed toward major, even when it "
          "does not pass +0.01 for the rival. The comparisons are alternatives.\n")
    print("正解主音で最終比較まで進んだ件の平均。各音は中心化・正規化後の相関寄与。b7 と短7度票 −2p は別。"
          "Final Δ は長調を正にした最後の比較値と補正前の長短差の差。反転に届かなかった試行も含み、各票は合算しません。")
    samples = {k: [r for r in values if "final_delta" in r] for k, values in groups.items()}
    header("Slice", "N", "1", "b2", "2", "b3", "3", "4", "#4", "5", "b6", "6", "b7", "7")
    for k, values in samples.items():
        if values:
            line(k, len(values), *(f"{mean(v):+.6f}" for v in zip(*(r["pitches"] for r in values), strict=True)))
    header("Slice", "N", "Correlation", "Relative", "−2p", "Before", "Final Δ", "Final M−m")
    for k, values in samples.items():
        if values:
            line(k, len(values), f"{mean(r['profile']['difference'] for r in values):+.6f}",
                 *(f"{mean(r[x] for r in values):+.6f}" for x in ("relative_delta", "seventh_delta")),
                 f"{mean(r['scored']['difference'] for r in values):+.6f}",
                 *(f"{mean(r[x] for r in values):+.6f}" for x in ("final_delta", "final_margin")))


def matched_slices(trace, version):
    return {version + "/" + level: [r for k, r in trace.items()
                                    if decode(int(k.rsplit("/", 1)[1]))[0] == level]
            for level in ("absent", "quiet", "loud")}


def verified_rows(run, names):
    # JSON keys are sorted for storage. Restore renderer order both for
    # the raw TSV digest and the first failing ID in any guard.
    def position(i):
        family, root, mode, length, variant = i.split("/")
        return int(family.split("-")[-1]), mode, int(root), length == "long", int(variant)

    records = run["rows"]
    checksum = sha256()
    ordered = {}
    for i in sorted(records, key=position):
        row = records[i]
        fields = [i, row["target"]]
        for name in ("baseline", *names):
            key, confidence = row[name]
            fields.extend((key or "", str(confidence)))
        checksum.update(("\t".join(fields) + "\n").encode())
        ordered[i] = row
    if checksum.hexdigest() != run["output"]:
        raise ValueError("paired output digest mismatch")
    return ordered


def check_scope(rows, trace, *, previous=False):
    """Ensure that no diagnostic silently drops even a single paired case."""
    expected = set()
    for i in rows:
        if i.startswith("parallel-") and "/M/" in i:
            if previous:
                expected.add(i)
            else:
                _, sixth, _, count, _ = decode(int(i.rsplit("/", 1)[1]))
                if count == "one" and sixth.startswith("flat"):
                    expected.add(i)
    if len(expected) != (6144 if previous else 4608) or trace.keys() != expected:
        raise ValueError("incomplete or out-of-scope diagnostic")


def training(run, trace, full):
    if run["base"] != BASE or run["sources"][SELECTED] != SOURCES:
        raise ValueError("wrong training builds")
    rows = verified_rows(run, CANDIDATES)
    check_grid(rows, False)
    check_scope(rows, trace)
    matched(trace, rows, "baseline")
    tables = {k: panel(rows, k) for k in ("baseline", *CANDIDATES)}
    failures = {k: gates(tables[k]) + invariants(rows, k) for k in CANDIDATES}
    selected = select(tables, failures)
    if failures != run["failures"] or selected != run["selected"]:
        raise ValueError("selection differs from log")
    intro("Training · 調整用")
    print(f"\nReference · 基準 `{BASE}` · output SHA-256 `{run['output']}`")
    print("\n## Paired alternatives · 同一入力での比較")
    header("Build", "Target/3072", "Paired/1536", "M/23040", "m/23040", "Parallel/46080",
           "Short/23040", "M→m", "m→M", "CW CU WC WU UC UW")
    for name, t in tables.items():
        line(name, *(t[k]["candidate"]["key"] for k in ("target/major", "paired/major",
             "parallel/major", "parallel/minor", "parallel", "parallel/short")),
             *(t["parallel/" + m]["candidate"]["parallel"] for m in ("major", "minor")),
             outcomes(t["parallel"]))
    header("Build", "No b7/15360", "Relative/384", "Harmonic/768", "Harmonic m/384",
           "Mixed changes", "No-third changes", "Fifth-only changes", "Failed conditions · 未達")
    for name, t in tables.items():
        def changed(prefix, lo, hi):
            return sum(r[name][0] != r["baseline"][0] for i, r in rows.items()
                       if i.startswith(prefix) and lo <= int(i.rsplit("/", 1)[1]) < hi)
        line(name, *(t[k]["candidate"]["key"] for k in ("no-b7", "relative", "harmonic", "harmonic/minor")),
             changed("mixed-", 0, 8), changed("open-", 0, 4), changed("open-", 4, 8),
             ", ".join(failures.get(name, [])) or "—")
    components(matched_slices(trace, "baseline"))
    print(f"\n## Selected · 選定結果 `{selected}`")
    if selected:
        table = panel(rows, selected, details=True)
        short_table(table, full)
        directions(table)
        families(rows, selected, table)
        paired(rows, selected)


def ceiling(old, new, ids):
    """Diagnostic upper bound with the chosen profiles and relative votes held fixed."""
    errors = [i for i in ids if old[i]["after"] == old[i]["target"].split()[0] + " minor"]
    available = [i for i in errors if "support" in old[i] and old[i]["before"] == old[i]["after"]]
    # −gap is M−m when minor won. Remove the whole −2p, once.
    possible = [i for i in available if -old[i]["support"]["gap"] - old[i]["seventh_delta"] >= .01]
    corrected = {i for i in errors if new[i]["after"] == old[i]["target"]}
    if not corrected.issubset(possible):
        raise ValueError("a recovered error exceeded the seventh-only bound")
    return (len(errors), len(available), len(available) - len(possible), len(possible),
            sum(old[i]["span"] > .5 for i in possible), len(corrected))


def ceilings(report):
    print("\n### Seventh-only bound · 短7度だけを戻す場合の上限\n")
    print("For parallel-minor errors reaching the comparison without an earlier reversal, "
          "even a full refund requires −gap + 2p ≥ 0.01. This bound ignores eligibility and attenuation. "
          "Peak and span use > 1/2. This diagnostic does not select a build.\n")
    print("同主短調の誤りのうち既存の反転がなく比較まで進んだ例で、短7度票を全額取り除いても "
          "−gap + 2p が 0.01 に届かなければ反転できません。上限は適格条件と減衰を無視。"
          "強は長短差が1/2超。集計は固定後の診断専用です。")
    header("Slice", "M→m", "Compared", "Below threshold", "Upper bound", "Within bound and span strong", "Corrected")
    for panel, label in (("pr9", "#9"), ("replication", "Independent")):
        a, b = (report[panel]["trace"][v] for v in VERSIONS)
        ids = (report["tracked9"]["minor"] if panel == "pr9" else
               [i for i in a if decode(int(i.rsplit("/", 1)[1]))[0] != "absent"])
        line(label, *ceiling(a, b, ids))
        for strong in (False, True):
            subset = [i for i in ids if (a[i]["target_contrast"] > .5) == strong]
            line(label + (" peak strong" if strong else " peak weak"), *ceiling(a, b, subset))


def previous(report, full):
    data = report["pr9"]
    a, b = (data["trace"][v] for v in VERSIONS)
    ids = report["tracked9"]
    wrong, unknown = ids["minor"], ids["unknown"]
    print("\n## PR #9 · 768")
    header("Group", "N", "Exact", "Parallel minor", "Other tonic", "U")
    for key, items in (("Minor", wrong), ("Unknown", unknown), ("<3 notes", [i for i in unknown if a[i]["reject"] == "count"]),
                       ("No triad", [i for i in unknown if a[i]["reject"] == "no-triad"])):
        k = sum(b[i]["after"] == a[i]["target"] for i in items)
        m = sum(b[i]["after"] == a[i]["target"].split()[0] + " minor" for i in items)
        u = sum(b[i]["after"] is None for i in items)
        line(key, len(items), k, m, len(items) - k - m - u, u)
    print("\nStrong means contrast > 1/2. Hits and runs give mean window counts in the dominant pass, "
          "ordered as minor third / major third. 強は長短差が1/2超。窓数と最長連続窓数は重みの大きい側での平均、短3度/長3度の順。")
    header("Peak", "Span", "N", "Hits m/M", "Longest m/M", "Median gap", "Gap > 0.1775", "Recovered")
    cohorts = {}
    for peak in (False, True):
        for span in (False, True):
            keys = [i for i in wrong if (a[i]["target_contrast"] > .5) == peak and (a[i]["span"] > .5) == span]
            if not keys:
                continue
            values = [a[i] for i in keys]
            tags = ["strong" if x else "weak" for x in (peak, span)]
            cohorts["/".join(tags)] = values
            line(*tags, len(keys), *("/".join(f"{mean(r[f][j] for r in values):.2f}" for j in (0, 1))
                 for f in ("hits", "longest")), f"{median(r['support']['gap'] for r in values):.5f}",
                 sum(r["support"]["gap"] > .1775 for r in values), sum(b[i]["after"] == b[i]["target"] for i in keys))
    print("\n### Remaining within the bound · 上限内で残った誤り\n")
    print("The full return of 2p would reach +0.01 on these #9 cases, but the actual comparison "
          "does not. #9 で 2p を全て戻せば +0.01 に届くが、実際の比較では届かなかった ID。")
    header("ID", "Minor third", "Major third", "Span", "−gap + 2p", "Actual M−m")
    for i in sorted(wrong):
        x, y = a[i], b[i]
        if x["before"] != x["after"] or "support" not in x or y["after"] == x["target"]:
            continue
        limit = -x["support"]["gap"] - x["seventh_delta"]
        if limit >= .01:
            line(i, *(f"{v:.6f}" for v in x["thirds"]), f"{x['span']:.6f}",
                 f"{limit:+.6f}", f"{y['final_margin']:+.6f}")
    components({"#9": [a[i] for i in wrong], **cohorts, "new": [b[i] for i in wrong]})
    if full:
        header("ID", "Ref", "Old", "New", "Reason", "Peak", "Span", "Final Δ")
        for i in sorted(wrong + unknown):
            line(i, a[i]["target"], a[i]["after"] or "U", b[i]["after"] or "U", a[i]["reject"] or "—",
                 a[i]["target_contrast"], a[i]["span"], b[i].get("final_delta", "—"))


def confidence(rows):
    print("\n### Direction and confidence · 長短変更と確信度\n")
    print("Direction counts predictions even for tonic-only labels and wrong tonics. "
          "Confidence counts cover every input. 長短の変更は主音のみのラベルや主音違いも含む予測の変化。確信度は全入力を集計。")
    header("Task", "N", "M→m", "m→M", "Tonic or U change", "Confidence ↓", "Unchanged", "Confidence ↑")
    counts = {}
    for i, r in rows.items():
        a, x = r["baseline"]
        b, y = r["candidate"]
        kind = i.split("-")[0]
        tags = ["all", kind]
        if kind == "open":
            tags.append("no-third" if int(i.rsplit("/", 1)[1]) < 4 else "fifth-only")
        for tag in tags:
            c = counts.setdefault(tag, Counter())
            c["n"] += 1
            if (a and a.split()[0]) != (b and b.split()[0]):
                c["tonic"] += 1
            elif a != b:
                c[a.split()[1]] += 1
            c[(y > x) - (y < x)] += 1
    for k, c in sorted(counts.items()):
        line(k, *(c[t] for t in ("n", "major", "minor", "tonic", -1, 0, 1)))


def report_tables(report, full):
    from seventh_regression import compare_traces, follow9
    if (report["base"], report["plan"], report["selected"]) != (BASE, PLAN, SELECTED):
        raise ValueError("wrong comparison")
    for p in ("pr9", "replication"):
        d = report[p]
        check_scope(d["rows"], d["trace"]["baseline"], previous=p == "pr9")
        compare_traces(d["rows"], *(d["trace"][v] for v in VERSIONS))
    if follow9(*(report["pr9"]["trace"][v] for v in VERSIONS)) != report["tracked9"]:
        raise ValueError("wrong #9 tracking")
    run = report["replication"]
    rows = verified_rows(run, ("candidate",))
    check_grid(rows, True)
    table = panel(rows, "candidate", details=True)
    if not set(gates(table) + invariants(rows, "candidate")).issubset(report["alerts"]):
        raise ValueError("unreported failure on replication")
    intro("Independent replication and regression · 独立検証と回帰")
    print(f"\n`{BASE}` → {report['selected']} `{report['lock']}` · output SHA-256 `{run['output']}`")
    print("\nM→m and m→M count parallel errors by reference mode except in the prediction-change "
          "table. M→m、m→M は予測変更の表を除き正解ラベルから見た同主調誤り。")
    if report["alerts"]:
        print("\nHold · 保留 — " + ", ".join(report["alerts"]))
    print("\n## Independent · 独立検証")
    short_table(table, full)
    directions(table)
    families(rows, "candidate", table)
    paired(rows, "candidate")
    samples = {}
    for v in VERSIONS:
        samples.update(matched_slices(run["trace"][v], v))
    components(samples)
    confidence(rows)
    print("\n### Stability · 安定性\n")
    print("Seam, gain and tracking use all 48,000 cases. The last three columns compare each "
          "version with its own final mode challenges disabled on the parallel panel. "
          "切れ目・音量・移調の分母は48,000件。最後の3列は同主調で各版の最終比較を全て無効にした場合との差。")
    header("Version", "Seam", "Gain", "−2", "+2", "Parallel flips", "Saved", "Lost")
    for v in VERSIONS:
        s = report["stability"][v]
        line(v, *(s.get(k, 0) for k in ("seam", "gain_key", "-2", "+2", "parallel_flips",
                                      "parallel_saved", "parallel_lost")))
    ceilings(report)
    previous(report, full)
    for k, fn in [("pr9", panel9), ("pr7", panel7)]:
        print("\n### " + k.upper() + " · " + ("13,344" if k == "pr9" else "14,496"))
        t = fn(verified_rows(report[k], ("candidate",)), "candidate")
        show_groups(t if full else {g: r for g, r in t.items() if
                    (g.split("/")[0] in ("parallel", "relative", "all", "single") and g.count("/") <= 1)
                    or g in ("single/b7/major", "single/no-b7/major")})
    for k in ("v1", "v2", "cc0"):
        if k in report:
            print("\n## " + k.upper())
            show_groups(report[k] if full else {g: r for g, r in report[k].items()
                        if g.count("/") == 0 or g in ("all/short", "all/long", "family/microlag",
                                                     "parallel/minor", "parallel/major", "parallel/short")})
    if "cc0" in report:
        checks = report["cc0_checks"]
        print("\n## CC0 stability · CC0 の安定性")
        header("Semitones", "Tracking /59", "Chroma /59", "Seams (baseline, candidate)")
        for shift in ("0", "-2", "2"):
            line(shift, "→".join(map(str, report["tracking"].get(shift, []))) or "—",
                 checks["chroma/" + shift], ", ".join(str(checks[f"seams/{shift}/{v}"]) for v in VERSIONS))
    print("\n## 64 IDs · 旧64件の個別結果")
    header("ID", "Fixed by", "Target", "#5", "#7", "#9", "New")
    for i, r in sorted(report["tracked"].items()):
        line(i, r["group"], r["target"], *r["keys"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report")
    parser.add_argument("--training", metavar="TRACE", help="include the training diagnostic")
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    data = read(args.report)
    if args.training:
        training(data, read(args.training), args.full)
    else:
        report_tables(data, args.full)
