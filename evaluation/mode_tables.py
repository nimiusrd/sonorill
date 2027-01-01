"""Render the paired results from local JSON logs, without re-running analysis."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
from statistics import mean
from struct import pack, unpack

from mode_metrics import CANDIDATES, TRANSITIONS, delta, fresh_gates, groups, select, stats
from mode_pairs import pairs
from mode_train import CONTROLS


def line(*fields):
    print("| " + " | ".join(map(str, fields)) + " |")


def header(*fields):
    print()
    line(*fields)
    line(*(["---"] * len(fields)))


def outcomes(r):
    return " ".join(map(str, (r["transitions"][k] for k in TRANSITIONS)))


def single_borrowed(identity):
    family, _, _, _, digit = identity.split("/")
    return family.startswith("parallel-") and int(digit) % 2 == 0 and int(digit) // 8 % 3 != 0


def panel(rows, name):
    matches = list(pairs(rows, name))
    table = groups(matches)
    subset = [r for identity, r in zip(rows, matches, strict=True) if single_borrowed(identity)]
    for k, v in groups(subset).items():
        if k.startswith("all"):
            table["single" + k[3:]] = v
    return table


def stages(cases):
    # For the true tonic, positive differences favor major. No scoring
    # took place for exits before correlation.
    header("Cohort", "N", "M>m profile / relative / seventh / tonic",
           "Mean M−m profile", "Δ relative", "Δ seventh", "Tonic vote")
    for label, rows in cases.items():
        scored = [r for r in rows if "relative" in r]
        if scored:
            signs = [sum(r[k]["difference"] > 0 for r in scored)
                     for k in ("profile", "relative", "refined", "scored")]
            line(label, len(scored), " / ".join(map(str, signs)),
                 f"{mean(r['profile']['difference'] for r in scored):+.6f}",
                 *(f"{mean(r[k] for r in scored):+.6f}"
                   for k in ("relative_delta", "seventh_delta", "tonic_vote")))
    header("Cohort", "N", "Bass", "Sixth", "Leading", "Conflict", "Clamped", "Gap", "Saved / lost")
    for label, rows in cases.items():
        judged = [r for r in rows if "support" in r]
        if judged:
            saved = sum(r["before"] != r["target"] == r["after"] for r in judged)
            lost = sum(r["before"] == r["target"] != r["after"] for r in judged)
            line(label, len(judged), *(f"{mean(r['support'][k] for r in judged):+.6f}"
                 for k in ("bass", "sixth", "leading", "conflict", "clamped", "gap")), f"{saved} / {lost}")


def training(trace, controls, candidates):
    if controls["base"] != candidates["base"] or set(trace) != set(controls["rows"]) or set(trace) != set(candidates["rows"]):
        raise ValueError("unmatched panels")
    for identity, r in trace.items():
        ref = [r["after"], unpack(">Q", pack(">d", r["confidence"]))[0]]
        for run in (controls, candidates):
            record = run["rows"][identity]
            if record["target"] != r["target"] or record["baseline"] != ref:
                raise ValueError(f"baseline mismatch at {identity}")
    tables = {k: panel(controls["rows"], k) for k in ("baseline", *CONTROLS)}
    options = {k: panel(candidates["rows"], k) for k in CANDIDATES}
    tables.update(options)
    if select(options) != candidates["selected"] or any(
            fresh_gates(v) != candidates["failures"][k] for k, v in options.items()):
        raise ValueError("selection mismatch")
    print("# Training · 調整用\n")
    print("T = tonic, K = exact key, U = unknown, P = parallel error, R = relative error. "
          "C = correct, W = decided error, U = unknown. M/m = major/minor. "
          "Single = one third with a borrowed sixth. All counts include abstentions.\n")
    print("件数は未判定込み。T は主音、K は完全一致、P は同主調誤り、R は平行調誤り。"
          "C は正解、W は判定済みの誤り、U は未判定。M/m は長調/短調。Single は3度1回と借用6度。\n")
    print("## Baseline stages · 基準の段階別内訳\n")
    print("First table uses loops reaching refinement. Second table uses final votes. "
          "Both report means. 主音票は長短共通。上は補正段に到達した例、下は最終補正を実行した例の平均。")
    stages({f"{m} {label}": [r for i, r in trace.items() if i.startswith("parallel-")
                             and r["target"].endswith(m) and test(r)]
            for m in ("major", "minor") for label, test in (
                ("all", lambda r: True),
                ("lost", lambda r: r["before"] == r["target"] != r["after"]),
                ("saved", lambda r: r["before"] != r["target"] == r["after"]),
                ("wrong throughout final", lambda r: r["before"] and r["before"] == r["after"] != r["target"]))})
    print("\n## Parallel · 同主調")
    header("Version", "T/13824", "K/13824", "M/6912", "m/6912", "U/13824", "P/13824",
           "m→M/6912", "Short K/6912", "Single M/2304", "Single m/2304", " ".join(TRANSITIONS))
    for name, t in tables.items():
        row = t["parallel"]
        values = row["candidate"]
        k = lambda key: t[key]["candidate"]["key"]
        line(name, values["tonic"], values["key"], k("parallel/major"), k("parallel/minor"),
             values["unknown"], values["parallel"], t["parallel/minor"]["candidate"]["parallel"],
             k("parallel/short"), k("single/major"), k("single/minor"), outcomes(row))
    print("\n## Selected parallel changes by factor · 選定案の同主調の因子別内訳")
    factors(candidates["rows"], candidates["selected"])
    print("\n## Controls · 対照課題")
    header("Version", "Relative K/384", "Relative R/384", "Harmonic K/192",
           "Open T/96", "All T/14496", "All U/14496")
    for name, t in tables.items():
        line(name, *(t[k]["candidate"][field] for k, field in (
            ("relative", "key"), ("relative", "relative"), ("harmonic", "key"),
            ("open", "tonic"), ("all", "tonic"), ("all", "unknown"))))
    print("\n## Selection · 選定")
    header("Version", "ΔK, ΔM per parallel family (00/02/04/06/08/10)", "Failed gates")
    for name, t in options.items():
        line(name, " / ".join(f"{delta(t[k]):+d}, {delta(t[k+'/major']):+d}" for k in sorted(t)
                              if k.startswith("family/parallel-") and k.count("/") == 1),
             ", ".join(fresh_gates(t)) or "—")
    print("\nSelected / 選定", select(options))
    print("\nOrdered predictions, SHA-256 / 生成順の推定結果の SHA-256\n")
    for data in (controls, candidates):
        print(f"- {data['action']} `{data['output']}`")


def factors(rows, name):
    header("Factor · 因子", "Level", "N / mode", "Major K", "Minor K",
           "CW CU WC WU UC UW (both modes)")
    buckets = defaultdict(list)
    for identity, pair in zip(rows, pairs(rows, name), strict=True):
        if not pair.family.startswith("parallel-"):
            continue
        j = int(identity.rsplit("/", 1)[1])
        for label, level in [
            ("Thirds · 回数", [1, 3][j % 2]),
            ("Gain · 強さ", [0.16, 0.37][j // 2 % 2]),
            ("Octave · 音域", j // 4 % 2),
            ("Sixth · 6度", [0, 0.17, 0.36][j // 8 % 3]),
            ("Flat seventh · 短7度", j // 24),
        ]:
            buckets[label, level].append(pair)
    for (label, level), cases in sorted(buckets.items()):
        modes = [stats([p for p in cases if p.mode == mode]) for mode in ("major", "minor")]
        line(label, level, modes[0]["n"], *(change(v, "key") for v in modes), outcomes(stats(cases)))


def change(row, metric):
    if row["labelled"] == 0 and metric in ("key", "parallel", "relative"):
        return "—"
    return f"{row['baseline'][metric]}→{row['candidate'][metric]}"


def show_groups(table, full=False):
    header("Group", "N", "L", "T", "K", "U", "P", "R", *TRANSITIONS)
    for name in sorted(table, key=lambda k: (k.split("/")[0] != "all", k.startswith("family/"),
                                              k.split("/")[0], k.count("/"), k)):
        row = table[name]
        if not full and name.startswith("family/") and name.count("/") > 1:
            if not (name.startswith("family/parallel-") and name.endswith(("/major", "/minor"))):
                continue
        line(name, row["n"], row["labelled"],
             *(change(row, k) for k in ("tonic", "key", "unknown", "parallel", "relative")),
             *(row["transitions"][k] for k in TRANSITIONS))


def diagnostic(trace):
    old, new = trace["baseline"], trace["candidate"]
    print("\n## V2 final vote · v2 同主調の最終補正\n")
    cohorts = {
        "M wrong before": [i for i, r in old.items() if r["target"].endswith(" major")
                           and r["before"] and r["before"].endswith(" minor") and r["after"] != r["target"]],
        "M→m": [i for i, r in old.items() if r["flip"] == "major->minor" and r["target"] == r["before"]],
        "m→M": [i for i, r in old.items() if r["flip"] == "minor->major" and r["target"] == r["before"]],
    }
    if list(map(len, cohorts.values())) != [33, 31, 36]:
        raise ValueError("unexpected v2 diagnostic cohorts")
    print("Positive favors major. Means at the correct tonic. The tonic vote adds equally to both modes. M = major, m = minor. "
          "M は長調、m は短調。正は長調寄り。正解主音での平均値。主音票は長短共通。")
    stages({f"{k} (v2)": [old[i] for i in ids] for k, ids in cohorts.items()})
    header("v2 cohort", "N", "K after", "P after", "U after", "Wrong tonic", "Sixth mean after")
    for label, ids in cohorts.items():
        result = [new[i] for i in ids]
        line(label, len(ids), sum(r["target"] == r["after"] for r in result),
             sum(r["after"] is not None and r["target"] != r["after"] and
                 r["target"].split()[0] == r["after"].split()[0] for r in result),
             sum(r["after"] is None for r in result),
             sum(r["after"] is not None and r["target"].split()[0] != r["after"].split()[0]
                 for r in result),
             f"{mean(r['support']['sixth'] for r in result):+.6f}")
    print("\n<details>\n<summary>64 original major errors by ID · 長調64件の内訳</summary>\n")
    print("ID = family/tonic index/mode/length/layer. Δ = M−m. "
          "R and ♭7 columns are additive changes in Δ. Gap is the selected lead. "
          "Contrast is the signed simultaneous triad strength. "
          "ID は系列/主音番号/長短/長さ/編成。Δ は長調−短調、R と ♭7 はその差への寄与。"
          "Gap は1位と2位の差、Contrast は同時発音の長短差。")
    header("ID", "Profile Δ", "R Δ", "♭7 Δ", "Gap", "Before", "6 v2", "Contrast", "6 new", "After")
    for identity in sorted(cohorts["M wrong before"] + cohorts["M→m"]):
        a, b = old[identity], new[identity]
        line(identity, *(f"{x:+.5f}" for x in (a["profile"]["difference"], a["relative_delta"],
                                              a["seventh_delta"], a["selection"]["gap"])),
             a["before"], f"{a['support']['sixth']:+.5f}", f"{b['contrast']:+.5f}",
             f"{b['support']['sixth']:+.5f}", b["after"])
    print("\n</details>")


def regression(report, full):
    print("# Paired results · 対応のある比較\n")
    if report["alerts"]:
        print("Hold · 保留 — " + ", ".join(report["alerts"]) + "\n")
    print("v2 → locked candidate. N = all, L = mode labels. T (tonic) and U (unknown) use N. "
          "K (exact), P (parallel error) and R (relative error) use L. "
          "C = correct for available label, W = decided error. CW means C→W. "
          "Short <8 s. Overlapping rows must not be added. Use --full for crossed family slices.\n")
    print("v2 → 固定候補。主音正解 T と未判定 U は全件 N、完全一致 K・同主調誤り P・平行調誤り R は長短付き L が分母。"
          "C はラベルの範囲での正解、W は判定済みの誤り。CW は C→W。短尺は8秒未満。行は重複するため合算不可。"
          "系列と長短調・長さの組合せは --full で出力します。")
    for key, title in [("fresh", "Replication · 独立検証"), ("v1", "v1"), ("v2", "v2"), ("cc0", "CC0")]:
        print("\n## " + title)
        if key == "cc0" and key not in report:
            print("\nIncomplete · 未完了")
            continue
        table = report[key]
        if key == "fresh":
            raw = report["replication"]["rows"]
            table = panel(raw, "candidate")
            if any(table[k] != v for k, v in report[key].items()):
                raise ValueError("replication summary mismatch")
            print("\nSingle = one third plus a borrowed sixth. Single は3度1回と借用6度。")
        show_groups(table, full)
        if key == "fresh":
            print("\n### Parallel by factor · 同主調の因子別内訳")
            factors(raw, "candidate")
            print("\n### Confidence across versions · 版をまたいだ確信度の比較")
            header("Key · キー", "Lower · 低下", "Same · 同じ", "Higher · 上昇")
            for same, label in [(True, "Same · 同一"), (False, "Changed · 変化")]:
                # Confidence is non-negative, so its unsigned IEEE bits have the same order.
                differences = [r["candidate"][1] - r["baseline"][1] for r in raw.values()
                               if (r["candidate"][0] == r["baseline"][0]) == same]
                line(label, sum(d < 0 for d in differences), differences.count(0),
                     sum(d > 0 for d in differences))
    for steps in ("-2", "2"):
        if steps not in report.get("shifted", {}) or steps not in report.get("tracking", {}):
            continue
        print(f"\n### CC0 {int(steps):+d}")
        a, b = report["tracking"][steps]
        print(f"\nTracking · 追従 {a}→{b} / 59")
        t = report["shifted"][steps]
        show_groups(t if full else {k: t[k] for k in ("all", "all/short", "all/long")}, full)
    diagnostic(report["trace"])


def read(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--training", nargs=3, metavar=("TRACE", "CONTROLS", "CANDIDATES"))
    action.add_argument("--regression")
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    if args.training:
        training(*map(read, args.training))
    else:
        regression(read(args.regression), args.full)
