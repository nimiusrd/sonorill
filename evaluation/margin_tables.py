"""Generate the matched #8 tables from local JSON, without running estimators."""
import argparse
from struct import pack, unpack

from margin_build import BASE
from margin_metrics import decide, panel
from margin_patch import CANDIDATES
from margin_trace import stage
from margin_train import CONTROLS
from mode_tables import change, header, line, outcomes, read, show_groups


def intro(title):
    print("# " + title + "\n")
    print("T = tonic, U = unknown (denominator N). K = exact, P = parallel error, R = relative error "
          "(denominator L with mode labels). M/m = major/minor. C = correct for label, W = decided error. "
          "CW means C→W. Single = one third with a contrary sixth. Short <8 s. Rows overlap.\n")
    print("主音正解 T と未判定 U の分母は全件 N。完全一致 K・同主調誤り P・平行調誤り R の分母は長短付き L。"
          "M/m は長調/短調。C はラベルの範囲で正解、W は判定した誤り。CW は C→W。"
          "Single は3度1回と逆向きの6度、短尺は8秒未満。各行は重複します。")


def matched(trace, results, version):
    for identity, r in trace.items():
        expected = [r["after"], unpack(">Q", pack(">d", r["confidence"]))[0]]
        row = results[identity]
        if row["target"] != r["target"] or row[version] != expected:
            raise ValueError(f"trace mismatch at {identity}")


def by_stage(trace, versions):
    print("\nFirst wrong preference at the reference tonic, conditional on ending in the parallel key. "
          "The order is descriptive. Other includes wrong roots. U rows show the exit. "
          "Cells count exact matches after each intervention.\n")
    print("同主調誤りは、正解主音で最初に逆の長短が優勢になった段階に分類。"
          "加算順での記述です。other は別主音、unknown は未判定理由。各版の列は完全一致数。")
    header("Mode", "Baseline class · 基準の分類", "N", *versions)
    for mode in ("major", "minor"):
        classes = {}
        for identity, row in trace.items():
            if identity.startswith("parallel-") and row["target"].endswith(mode):
                classes.setdefault(stage(row), []).append(identity)
        for tag, ids in sorted(classes.items()):
            line(mode, tag, len(ids), *(sum(rows[i][key][0] == trace[i]["target"] for i in ids)
                                       for key, rows in versions.items()))


def comparisons(items):
    header("Version", "T", "K", "U", "M K", "m K", "M→m", "m→M", "Short K",
           "Single M K", "Single m K", "CW CU WC WU UC UW")
    for name, table in items.items():
        def n(group, field="key"):
            return table[group]["candidate"][field]

        line(name, n("parallel", "tonic"), n("parallel"), n("parallel", "unknown"),
             n("parallel/major"), n("parallel/minor"), n("parallel/major", "parallel"),
             n("parallel/minor", "parallel"), n("parallel/short"),
             n("single/major"), n("single/minor"), outcomes(table["parallel"]))


def training(trace, controls, candidates, full):
    runs = [controls, candidates]
    for data in runs:
        if data["base"] != BASE or trace.keys() != data["rows"].keys():
            raise ValueError("input ID mismatch")
        matched(trace, data["rows"], "baseline")
    c, a = (d["rows"] for d in runs)
    failures, selected = decide(a)
    if selected != candidates["selected"] or failures != candidates["failures"]:
        raise ValueError("decision mismatch")
    versions = {k: c for k in ("baseline", *CONTROLS)}
    versions.update({k: a for k in CANDIDATES})
    tables = {k: panel(v, k) for k, v in versions.items()}
    intro("Training · 調整用")
    print("\n## Parallel · 同主調\n")
    print("N=L=12,288. M, m, short 6,144 each · 各6,144件. Single M, m 1,536 each · 各1,536件.")
    comparisons(tables)
    print("\n## Other tasks · その他の課題")
    header("Version", "Relative K/384", "R/384", "Harmonic K/384", "Harmonic m K/192",
           "Mixed T/192", "Mixed flips", "Open T/96", "Open flips")
    for k, t in tables.items():
        def flips(task):
            return sum(r["baseline"][0] != r[k][0] for i, r in versions[k].items()
                       if i.startswith(task + "-") and r["baseline"][0] and r[k][0]
                       and r["baseline"][0].split()[0] == r[k][0].split()[0])

        line(k, t["relative"]["candidate"]["key"], t["relative"]["candidate"]["relative"],
             t["harmonic"]["candidate"]["key"], t["harmonic/minor"]["candidate"]["key"],
             t["mixed"]["candidate"]["tonic"], flips("mixed"),
             t["open"]["candidate"]["tonic"], flips("open"))
    print("\n## Stage and intervention · 段階と対照実験")
    by_stage(trace, versions)
    print("\n## Decision · 選定\n")
    header("Candidate", "Failed gates · 未達", "SHA-256 (src/tonality.rs)")
    for k in CANDIDATES:
        line(k, ", ".join(failures[k]) or "—", candidates["sources"][k])
    print(f"\nSelected · 選定結果 `{selected}`\n")
    for data in runs:
        print(f"- {data['action']} output SHA-256 `{data['output']}`")
    if selected:
        print("\n## Selected · 選定案の内訳")
        detail(tables[selected], full)


def detail(t, full):
    if full:
        show_groups(t, True)
        return
    tasks = ("all", "parallel", "single", "relative", "harmonic", "mixed", "open")
    keep = {k for k in t if k in tasks or k.startswith("family/") and k.count("/") == 1}
    keep.update(task + "/" + part for task in ("all", "parallel", "single", "relative", "harmonic")
                for part in ("short", "long", "major", "minor"))
    keep.update(k for k in t if k.startswith(("parallel/major/", "parallel/minor/",
                                              "single/major/", "single/minor/")))
    show_groups({k: t[k] for k in keep}, False)
    print("\n### Mode and articulation · 長短と発音条件")
    header("Group", "N / mode", "M K", "m K", "M→m", "m→M", "CW CU WC WU UC UW")
    rows = ["one", "three", "soft", "strong", "sixth", "no-sixth", "b7", "no-b7",
            "together", "broken", "single/together", "single/broken", "single/b7", "single/no-b7"]
    rows.extend(sorted(k for k in keep if k.startswith("family/") and k + "/major" in t))
    rows.extend(sorted(k for k in t if k.startswith("single/parallel-") and k.count("/") == 1))
    for k in rows:
        major, minor = t[k + "/major"], t[k + "/minor"]
        line(k, major["n"], change(major, "key"), change(minor, "key"),
             change(major, "parallel"), change(minor, "parallel"), outcomes(t[k]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--training", nargs=3, required=True, metavar=("TRACE", "CONTROLS", "CANDIDATES"))
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    training(*map(read, args.training), args.full)
