"""Read-only diagnostics for #10. ID and target are joined after inference."""
import argparse
from collections import Counter
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from calibrate import replace_once
from margin_build import stage_corpus
from mode_build import ESTIMATOR, extract, library, runner
from mode_trace import DRIVER, NOTES, instrument, parse
from seventh_build import BASE, stage
from seventh_patch import MODULE, SPAN, sustained_edits

# The plain rlib and the observer receive the very same PCM slice.
PREVIOUS = """
fn main() {
    for x in corpus::margin_corpus::cases(true) {
        if x.case.family < 16 && x.case.mode == Some(Mode::Major) {
            let (rate, pcm) = x.render();
            trace(&x.id(), x.case.tonic, x.case.mode, rate, &pcm);
        }
    }
}
"""
MATCHED = """
fn main() {
    for x in corpus::seventh_corpus::cases(RESERVED) {
        let v = x.variant;
        if x.case.family < 16 && x.case.mode == Some(Mode::Major)
            && v / 30 % 2 == 0 && matches!(v / 3 % 5, 1 | 2) {
            let (rate, pcm) = x.render();
            trace(&x.id(), x.case.tonic, x.case.mode, rate, &pcm);
        }
    }
}
"""

PITCHES = r"""
    let unit = |p: &[f64; 12]| {
        let (t, n) = centered(p);
        t.map(|v| v / n)
    };
    let a = unit(&maj);
    let b = unit(&min);
    println!("terms\t{:?}\t{a:?}\t{b:?}", values.map(|v| v / norm));
"""
DETAIL = r"""
    if let Some(a) = audio {
        let s = &a.signal.sustained;
        let span = std::array::from_fn::<_, 12, _>(|i| s.contrast(i));
        println!("held\t{span:?}\t{:?}\t{:?}\t{}\t{}", s.hits, s.longest, s.windows, s.dense_share);
    }
"""


def observe_source(root):
    """Add a non-voting adjacent-window probe even to builds without it."""
    path = root / ESTIMATOR
    code = path.read_text(encoding="utf-8")
    module = root / MODULE
    extra = module.read_text(encoding="utf-8") if module.exists() else "use super::MIN_PEAK_SHARE;\n"
    if "struct Sustained" not in extra:
        if not module.exists():
            code = replace_once(code, "mod triads;", "mod rescore;\nmod triads;")
        for a, b in sustained_edits():
            code = replace_once(code, a, b)
        extra += SPAN
    # Count occurrences and longest runs in the dominant pass. Never join
    # the sparse and dense sequences or bridge a silent window.
    extra = replace_once(extra, "    level: f64,", """    level: f64,
    pub(super) hits: [u64; 12],
    pub(super) longest: [u64; 12],
    pub(super) windows: u64,
    pub(super) dense_share: f64,
    run: [u64; 12],""")
    extra = replace_once(extra, "self.level = self.level.max(weight);", """
        self.level = self.level.max(weight);
        self.windows += 1;""")
    extra = replace_once(extra, "self.previous[i] = current;", """
            self.previous[i] = current;
            self.run[i] = if current > 0. {
                self.hits[i] += 1;
                self.run[i] + 1
            } else { 0 };
            self.longest[i] = self.longest[i].max(self.run[i]);""")
    extra = replace_once(extra, "self.level = mix(self.level, dense.level);", """
        self.level = mix(self.level, dense.level);
        self.dense_share = weight;
        if weight >= 0.5 {
            self.hits = dense.hits;
            self.longest = dense.longest;
            self.windows = dense.windows;
        }""")
    module.write_text(extra, encoding="utf-8")
    if "rescore::major_margin" in code:
        start = "let advantage = if cycle && rival == Mode::Major && advantage < 0.01 {"
        code = replace_once(code, start, r'println!("prior\t{advantage}");' + start)
    code = instrument(code)
    for needle, event in (
        ("let prominent = chroma.iter().filter(|&&x| x >= minimum).count();", DETAIL),
        ("let mut minor = correlations(&values, norm, min, bonus);", PITCHES),
    ):
        code = replace_once(code, needle, needle + event)
    path.write_text(code, encoding="utf-8")


def decompose(events, ref, result, confidence):
    row = parse(events, ref, result, confidence)
    root = NOTES.index(ref.split()[0])
    held, hits, runs, windows, weight = events["held"]
    def thirds(data):
        bins = json.loads(data)
        return [bins[(root + i) % 12] for i in (3, 4)]

    row.update(span=json.loads(held)[root], hits=thirds(hits), longest=thirds(runs),
               windows=int(windows), dense_share=float(weight), thirds=thirds(events["input"][2]))
    if "profile" in row:
        x, major, minor = map(json.loads, events["terms"])
        pieces = [x[(root + i) % 12] * (a - b)
                  for i, (a, b) in enumerate(zip(major, minor, strict=True))]
        if len(pieces) != 12 or abs(sum(pieces) - row["profile"]["difference"]) > 1e-14:
            raise ValueError("normalized contributions do not sum to correlation difference")
        row["pitches"] = pieces
        total = sum(pieces) + row.get("relative_delta", 0.) + row.get("seventh_delta", 0.)
        if abs(total - row["scored"]["difference"]) > 1e-14:
            raise ValueError("score reconstruction failed")
    if "challenge" in row:
        # The final tests are alternatives, not additive votes. Express
        # both margins as major minus minor only at the selected tonic.
        sign = 1 if row["before"].endswith(" minor") else -1
        row["prior_margin"] = sign * float(events.get("prior", [row["challenge"]])[0])
        row["final_margin"] = sign * row["challenge"]
        if row["before"].split()[0] == ref.split()[0]:
            row["final_delta"] = row["final_margin"] - row["scored"]["difference"]
    return row


def collect(lines):
    items, events = {}, {}
    for line in lines:
        name, *fields = line.rstrip("\n").split("\t")
        if name == "end":
            identity, *target = fields
            if identity in items:
                raise ValueError("duplicate case")
            items[identity] = decompose(events, *target)
            events = {}
        else:
            if name in ("vote", "refine"):
                name += "/" + fields.pop(0)
            if name in events:
                raise ValueError("duplicate event")
            events[name] = fields
    if events or not items:
        raise ValueError("incomplete diagnostic")
    return items


def observed(work, tree, panel):
    if panel == "previous":
        stage_corpus(work, True)
        main, size = PREVIOUS, 6144
    elif panel in ("training", "replication"):
        reserved = panel == "replication"
        stage(work, reserved)
        main, size = MATCHED.replace("RESERVED", str(reserved).lower()), 4608
    else:
        raise ValueError("unknown panel")
    dest = work / "observed"
    shutil.copytree(tree / "src", dest / "src")
    observe_source(dest)
    libs = {k: library(work, t, k) for k, t in (("plain", tree), ("observed", dest))}
    binary = runner(work, DRIVER + main, libs, "observe")
    with subprocess.Popen([binary], text=True, stdout=subprocess.PIPE) as proc:
        try:
            rows = collect(proc.stdout)
        except BaseException:
            proc.kill()
            raise
        if proc.wait() or len(rows) != size:
            raise ValueError("trace failed or incomplete")
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=("previous", "training"))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-pitches-") as tmp:
        work = Path(tmp)
        rows = observed(work, extract(work / "baseline", BASE), args.panel)
    print(len(rows), Counter(r["reject"] for r in rows.values()), file=sys.stderr)
    print(json.dumps(rows, sort_keys=True, allow_nan=False))
