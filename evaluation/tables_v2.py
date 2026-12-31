"""Generate the bilingual tables from regression_v2.py JSON after candidate lock."""
from ast import literal_eval
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

from regression_v2 import BASE, EXPECTED, LOCKED, ROOT, VERSIONS


def weights(source):
    fields = re.findall(r"const (\w+): (?:f64|i32|\[f64; 12\])\s*=\s*([^;]+);", source)
    result = {name: literal_eval(text) for name, text in fields}
    if len(fields) != 35 or len(result) != 35:
        raise ValueError("expected two profiles and 33 scalars")
    return result


def coefficients(frozen):
    old = subprocess.check_output(["git", "-C", ROOT, "show", f"{BASE}:src/tonality/tuning.rs"])
    base = weights(old.decode())
    v1 = weights((ROOT / "evaluation/calibration/locked.rs").read_text(encoding="utf-8"))
    v2 = weights(frozen.decode())
    if base.keys() != v1.keys() or base.keys() != v2.keys():
        raise ValueError("parameter names changed")
    print("## 係数 / Coefficients\n")
    print("B = 基準 / baseline, v1 = 847817, v2 = 499867. B/5 は主音を 1 にそろえた値。")
    print("B/5 normalizes the baseline to a unit tonic. v1 is included only for comparison.\n")
    print("| 半音 / Semitones | Major B | B/5 | v1 | v2 | Minor B | B/5 | v1 | v2 |")
    print("| ---: |" + " ---: |" * 8)
    for i in range(12):
        cells = [str(i)]
        for name in ("LOOP_MAJOR", "LOOP_MINOR"):
            a = base[name][i]
            cells.extend(map(str, (a, a / 5, v1[name][i], v2[name][i])))
        print("| " + " | ".join(cells) + " |")
    print("\n| スカラー / Scalar | B | v1 | v2 | B = v2 |")
    print("| --- | ---: | ---: | ---: | :---: |")
    for name, value in base.items():
        if not isinstance(value, list):
            same = "=" if value == v2[name] else ""
            print(f"| `{name}` | {value} | {v1[name]} | {v2[name]} | {same} |")


def row(label, stats, shifted=False):
    def pair(key):
        a, b = (stats[v][key] for v in VERSIONS)
        return f"{a}→{b}"

    cells = [label, f"{stats['n']}/{stats['labelled']}", pair("tonic")]
    cells += [pair("key") if stats["labelled"] else "—", pair("unknown")]
    cells += [pair(key) if stats["labelled"] else "—" for key in ("relative", "parallel")]
    cells += [f"{stats['resolved_correct']}/{stats['resolved_wrong']}", str(stats["new_unknown"])]
    if shifted:
        cells.append(pair("tracked"))
    return "| " + " | ".join(cells) + " |"


def header(shifted=False):
    print("| 集団 / Group | N/L | T | K | U | R | P | U→✓/× | →U |" + (" Track |" if shifted else ""))
    print("| --- |" + " ---: |" * (9 if shifted else 8))


def tables(result):
    frozen = (ROOT / LOCKED).read_bytes().replace(b"\r\n", b"\n")
    if result["base"] != BASE or result["sha256"] != sha256(frozen).hexdigest():
        raise ValueError("wrong comparison")
    print("# ループ係数 v2 の実測表 / v2 measurement tables\n")
    print("[日本語](loop-calibration-v2.ja.md) · [English](loop-calibration-v2.md) · "
          "[固定記録 / Lock](calibration-lock-v2.md)\n")
    print("`regression_v2.py` → `tables_v2.py`. "
          f"Base `{BASE}` → lock `{result['lock']}`.\n")
    coefficients(frozen)
    print("\n## 読み方 / Key\n")
    print("件数は基準→v2。全例 N を主音正解 T・未判定 U・移調追従 Track の分母に使う。"
          "長短付き L は完全一致 K・平行調誤り R・同主調誤り P の分母。"
          "U→✓/× は基準で未判定だった例が正解／誤りになった件数。長短付きは完全一致で判定。"
          "→U は新たな未判定。短尺 S は 8 秒未満、長尺 Lg は 8 秒以上。各行には重複がある。\n")
    print("Counts run from baseline to v2. N covers tonic hits T, abstentions U and transposition "
          "tracking. L covers exact matches K and relative R and parallel P errors. "
          "U→✓/× splits resolved abstentions into correct/wrong using full keys when labelled. "
          "→U counts new abstentions. S is under 8 s, Lg is at least 8 s. Rows overlap.\n")
    for name, title in (("v2", "独立検証 / Independent validation"),
                        ("v1", "v1 回帰 / v1 regression"),
                        ("cc0", "CC0 回帰 / CC0 regression")):
        table = result[name]
        if table["all"]["n"] != EXPECTED[name][0]:
            raise ValueError("incomplete cohort")
        print(f"## {title}\n")
        header()
        families = sorted(k for k in table if k.startswith("family/") and k.count("/") == 1)
        for group in ["all", "major", "minor", "tonic-only",
                      "pedal", "relative", "parallel", "rival", *families]:
            for suffix, length in (("", ""), ("/short", " S"), ("/long", " Lg")):
                if group + suffix in table:
                    print(row(group.removeprefix("family/") + length, table[group + suffix]))
        print()
    print("## CC0 移調 / CC0 transposition\n")
    header(True)
    for steps in ("-2", "2"):
        for suffix, label in (("", ""), ("/short", " S"), ("/long", " Lg")):
            print(row(f"{int(steps):+d}{label}", result["shifted"][steps]["all" + suffix], True))


if __name__ == "__main__":
    tables(json.loads(Path(sys.argv[1]).read_text(encoding="utf-8")))
