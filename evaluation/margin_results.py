"""Render #8 replication, paired regression, old errors and stability."""
import argparse
from collections import Counter
from statistics import median

from margin_metrics import panel, parallel_factors
from margin_tables import detail, intro, matched
from margin_trace import stage
from mode_metrics import stats
from mode_tables import header, line, panel as previous_panel, read, show_groups
from regression_v2 import Pair, VERSIONS


def check_observers(raw, old, new):
    if not raw.keys() == old.keys() == new.keys():
        raise ValueError("replication observer ID mismatch")
    for key, rows in zip(VERSIONS, (old, new), strict=True):
        matched(rows, raw, key)
    for i, a in old.items():
        b = dict(new[i])
        # Only a late decision and its downstream fields may change.
        for field in ("challenge", "flip", "margin", "after", "confidence"):
            b.pop(field, None)
        if b != {k: v for k, v in a.items() if k not in ("flip", "margin", "after", "confidence")}:
            raise ValueError("changed stage at " + i)
        if a["flip"] and b["before"] == new[i]["after"]:
            raise ValueError("cancelled earlier flip")


def onsets(trace, rows):
    header("Mode", "First wrong · 最初の逆転", "N", "Exact", "Parallel", "Other root", "U")
    for mode in ("major", "minor"):
        groups = {}
        for i, r in trace.items():
            if i.startswith("parallel-") and r["target"].endswith(mode):
                groups.setdefault(stage(r), []).append(i)
        for cause, ids in sorted(groups.items()):
            group = stats([Pair(i.split("/")[0], "/short/" in i, trace[i]["target"],
                                trace[i]["after"], rows[i]["candidate"][0]) for i in ids])
            new = group["candidate"]
            line(mode, cause, group["n"], new["key"], new["parallel"],
                 group["n"] - new["tonic"] - new["unknown"], new["unknown"])


def barriers(new, tracked):
    """Exploratory mutually exclusive barriers on residual major→minor errors."""
    print("\n### Why a parallel error remains · 残った同主短調誤りの内訳\n")
    print("Exploratory. Count the first applicable condition from Kept through Other. "
          "Kept = existing reversal. Skip = no final vote. Weak = q ≤ 0.5. Cap = gap > 0.1875 − 0.01. "
          "Other = insufficient advantage after attenuation. The last two columns cover all "
          "parallel errors with a vote, including weak evidence.\n")
    print("探索的な内訳。Kept から Other の最初に該当する条件を数えます。既存の反転を維持、最終補正なし、"
          "長三和音の根拠が弱い、上限でも反転不能、減衰後の票が足りないの順です。末尾2列は弱い例を含む最終補正対象全体です。")
    header("Group", "P", "Kept", "Skip", "Weak", "Cap", "Other", "Gap > 0.1775", "Median gap")
    single = {}
    for i, r in new.items():
        if i.startswith("parallel-") and "/M/" in i:
            factors = parallel_factors(int(i.split("/")[-1]))
            if "one" in factors and "sixth" in factors:
                single.setdefault(factors[3], []).append(r)
    for k, rows in [("v2 residual", tracked), *sorted(single.items())]:
        counts = Counter()
        gaps = []
        for r in rows:
            if r["after"] != r["target"].split()[0] + " minor":
                continue
            if "support" in r:
                gaps.append(r["support"]["gap"])
            if r["flip"]:
                counts["kept"] += 1
            elif "support" not in r:
                counts["skip"] += 1
            elif r["target_contrast"] <= 0.5:
                counts["weak"] += 1
            elif r["support"]["gap"] > 0.1875 - 0.01:
                counts["cap"] += 1
            else:
                counts["other"] += 1
        line(k, sum(counts.values()), *(counts[x] for x in ("kept", "skip", "weak", "cap", "other")),
             sum(x > 0.1875 - 0.01 for x in gaps), f"{median(gaps):.5f}" if gaps else "—")


def original(report):
    print("\n## v2 · Original major errors · 元の長調誤り\n")
    print("Residual = already minor before the final vote. Fixed = previously rescued by #7. "
          "Δ is major minus minor at the target root. q is signed triad contrast. "
          "Challenge is the rival’s lead including the original gap. A flip requires ≥0.01.\n")
    print("residual は最終補正前から短調、fixed は #7 で修正済み。Δ は正解主音での長調−短調、"
          "q は三和音の長短差。Challenge は元の点差を差し引いた反対モードの優位幅。反転条件は0.01以上。")
    old, new = (report["trace"][v] for v in VERSIONS)
    header("Group", "Length", "N", "Exact", "Parallel minor", "Other root", "U")
    for k in ("residual", "fixed"):
        for length in ("all", "short", "long"):
            rows = [new[i] for i in report["tracked"][k] if length == "all" or length in i]
            counts = Counter(Pair("", False, r["target"], None, None).outcome(r["after"]) for r in rows)
            line(k, length, len(rows), counts["exact"], counts["parallel"],
                 len(rows) - sum(counts[x] for x in ("exact", "parallel", "unknown")), counts["unknown"])
    print("\n<details>\n<summary>64 IDs · 64件の個別結果</summary>")
    header("ID", "Group", "Profile Δ", "Relative Δ", "Seventh Δ", "Best / second", "q",
           "Challenge", "Key")
    for k in ("residual", "fixed"):
        for i in report["tracked"][k]:
            a, b = old[i], new[i]
            top = a["selection"]
            challenge = b.get("challenge")
            line(i, k, *(f"{a[x]['difference']:+.6f}" for x in ("profile", "relative", "refined")),
                 f"{top['best']} / {top['second'] or '—'}", f"{a['target_contrast']:+.6f}",
                 "—" if challenge is None else f"{challenge:+.6f}", f"{a['after']}→{b['after']}")
    print("\n</details>")


def regression(report, old, new, full):
    raw = report["replication"]["rows"]
    check_observers(raw, old, new)
    intro("Paired results · 対応のある比較")
    print(f"\nBase `{report['base']}` → {report['selected']} `{report['lock']}`")
    if report["alerts"]:
        print("\nHold · 保留 — " + ", ".join(report["alerts"]))
    print("\n## Independent replication · 独立検証")
    detail(panel(raw, "candidate"), full)
    print("\n### Outcomes by baseline stage · 基準の段階別にみた結果\n")
    print("Each row groups the baseline outcome. Counts on the right are after the change. "
          "正解・別主音・未判定以外は最初に逆の長短が優勢になった段階で分類。右側は変更後の件数。")
    onsets(old, raw)
    barriers(new, [report["trace"]["candidate"][i] for i in report["tracked"]["residual"]])
    print("\n### Checks · 検査")
    header("Version", "Seam", "Gain", "−2", "+2", "Parallel flips", "Rescued", "Lost")
    for k in VERSIONS:
        s = report["stability"][k]
        line(k, *(s.get(x, 0) for x in ("seam", "gain_key", "-2", "+2", "parallel_flips",
                                      "parallel_saved", "parallel_lost")))
    header("Group", "N", "Changed modes", "Confidence ↓", "Same confidence", "Confidence ↑")
    for tag in ("all", "parallel", "relative", "harmonic", "mixed", "open"):
        group = [r for i, r in raw.items() if tag == "all" or i.startswith(tag + "-")]
        d = [r["candidate"][1] - r["baseline"][1] for r in group]
        line(tag, len(group), sum(r["baseline"][0] != r["candidate"][0] for r in group),
             sum(x < 0 for x in d), d.count(0), sum(x > 0 for x in d))
    print("\n## PR #7")
    prior = report["previous"]["rows"]
    show_groups(previous_panel(prior, "candidate"), full)
    print("\n### Single major third with flat sixth · 長3度1回＋短6度")
    onsets(report["previous_trace"], prior)
    for name in ("v1", "v2", "cc0"):
        print("\n## " + name.upper())
        if name in report:
            show_groups(report[name], full)
        else:
            print("\nMissing · 未実施")
    if "cc0" in report:
        header("Semitones", "Tracking /59", "Chroma /59", "Seams (baseline, candidate)")
        checks = report["cc0_checks"]
        for shift in ("0", "-2", "2"):
            line(shift, "→".join(map(str, report["tracking"].get(shift, []))) or "—",
                 checks["chroma/" + shift], ", ".join(str(checks[f"seams/{shift}/{v}"]) for v in VERSIONS))
        for shift, table in report["shifted"].items():
            print(f"\n### CC0 {int(shift):+d}")
            show_groups(table if full else {k: table[k] for k in ("all", "all/short", "all/long")}, full)
    original(report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report")
    parser.add_argument("baseline")
    parser.add_argument("candidate")
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    regression(read(args.report), read(args.baseline), read(args.candidate), args.full)
