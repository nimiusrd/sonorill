"""Trace v2 parallel errors by ID, using only temporary Rust builds."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from calibrate import replace_once
from mode_build import BASE, ESTIMATOR, corpus, extract, library, runner, training_corpus

NOTES = "C C# D D# E F F# G G# A A# B".split()

DRIVER = r"""
use plain::{Key, Mode, PITCH_CLASSES};
mod corpus;

fn trace(id: &str, root: usize, mode: Option<Mode>, rate: u32, pcm: &[f32]) {
    let a = plain::Tonality::from_loop(rate, 1, pcm).unwrap();
    let b = observed::Tonality::from_loop(rate, 1, pcm).unwrap();
    let result = a.key.map(|k| k.to_string()).unwrap_or_default();
    assert_eq!(result, b.key.map(|k| k.to_string()).unwrap_or_default(), "{id}");
    assert_eq!(a.confidence.to_bits(), b.confidence.to_bits(), "{id}");
    assert_eq!(a.chroma.map(f64::to_bits), b.chroma.map(f64::to_bits), "{id}");
    let tonic = PITCH_CLASSES[root];
    let target = mode.map_or_else(|| tonic.to_string(), |mode| Key { tonic, mode }.to_string());
    println!("end\t{id}\t{target}\t{result}\t{}", a.confidence);
}
"""

LEGACY = r"""
fn main() {
    use corpus::holdout_v2 as v2;
    for case in v2::cases().into_iter().filter(|c| (12..16).contains(&c.family)) {
        let (rate, pcm) = v2::render(case);
        let id = format!("{}/{}/{:?}/{}/{}", v2::family(case.family), case.tonic,
                         case.mode.unwrap(), if case.short {"short"} else {"long"}, case.layer);
        trace(&id, case.tonic, case.mode, rate, &pcm);
    }
}
"""


TRAINING = r"""
fn main() {
    for x in corpus::mode_corpus::cases(false) {
        let (rate, pcm) = x.render();
        trace(&x.id(), x.case.tonic, x.case.mode, rate, &pcm);
    }
}
"""


def instrument(code):
    """No reference labels or case IDs pass through the estimator."""
    for line, event in [
        ("let prominent = chroma.iter().filter(|&&x| x >= minimum).count();",
         r'println!("input\t{prominent}\t{minimum}\t{chroma:?}");'),
        ("if spread < 0.08 || prominent < 3 {",
         r'println!("reject\t{}", if spread < 0.08 {"spread"} else {"count"});'),
        ("if norm == 0.0 {", r'println!("reject\tnorm");'),
        ("let mut minor = correlations(&values, norm, min, bonus);",
         r'println!("profile\t{major:?}\t{minor:?}");'),
        ("minor[i] += parallel;", r'println!("refine\t{i}\t{change}\t{parallel}");'),
        ("signal.refine_loop(chroma, &mut major, &mut minor);",
         r'println!("refined\t{major:?}\t{minor:?}");'),
        ("minor[i] += support;", r'println!("vote\t{i}\t{support}");'),
        ("let mut winner = None;", r'println!("scored\t{major:?}\t{minor:?}");'),
        ("let mut margin = best - second;", r'println!("top\t{best}\t{second}");'),
        ("if best < 0.5 || margin < 0.01 {",
         r'println!("reject\t{}", if winner.is_none() {"no-triad"} else if best < 0.5 {"fit"} else {"gap"});'),
        ("let (root, mut mode) = winner?;", r'println!("before\t{root}\t{mode:?}");'),
        ("* (flat / tuning::COLOR_FLOOR).min(1.0);",
         r'println!("parts\t{}\t{}\t{}\t{}\t{}\t{}", bass(4) - bass(3), '
         r'support - (bass(4) - bass(3)), tuning::LEADING_WEIGHT * leading, '
         r'-conflict, (1.0 - mixed) * tuning::MODE_GAIN, independent);'),
        ("let support = audio.parallel_support(chroma, root);",
         r'println!("final\t{support}\t{gap}");'),
        ("let confidence = best * (margin / 0.2).min(1.0);",
         r'println!("margin\t{margin}");'),
    ]:
        code = replace_once(code, line, line + "\n" + event)
    contrast = "let triad = signal.triads.strength(root);"
    if contrast in code:
        # Also observe the true tonic if a different root wins or we abstain.
        # The estimator sees no labels. Select a bin only in the parser.
        marker = "let prominent = chroma.iter().filter(|&&x| x >= minimum).count();"
        code = replace_once(code, marker, marker + r"""
        if let Some(a) = audio {
            let all = std::array::from_fn::<_, 12, _>(|i| a.signal.triads.strength(i));
            println!("triads\t{all:?}");
        }""")
        code = replace_once(code, contrast, contrast + r'println!("contrast\t{triad}");')
    decision = "        if advantage >= 0.01 {"
    if "audio.triad_support(" in code:
        code = replace_once(code, decision, r'println!("challenge\t{advantage}");' + decision)
    return code


def rank(scores, index, eligible=None):
    ranked = sorted(((x, i) for i, x in enumerate(scores) if eligible is None or i in eligible),
                    key=lambda item: -item[0])
    def key(pos):
        if len(ranked) <= pos:
            return None
        i = ranked[pos][1]
        return NOTES[i % 12] + (" minor" if i >= 12 else " major")

    return {
        "difference": scores[index] - scores[index + 12],
        "best": key(0), "second": key(1),
        "best_score": ranked[0][0] if ranked else None,
        "second_score": ranked[1][0] if len(ranked) > 1 else None,
        "gap": ranked[0][0] - ranked[1][0] if len(ranked) > 1 else None,
    }


def parse(events, ref, result, confidence):
    root = NOTES.index(ref.split()[0])
    n, minimum, dist = events["input"]
    n, minimum, dist = int(n), float(minimum), json.loads(dist)
    reject = events.get("reject", [None])[0]
    row = dict(target=ref, after=result or None, confidence=float(confidence), prominent=n,
               before=None, reject=reject, flip=None)
    if "triads" in events:
        row["target_contrast"] = json.loads(events["triads"][0])[root]
    if "profile" not in events:
        if not reject or result:
            raise ValueError("unexplained exit")
        return row
    scores = lambda name: json.loads(events[name][0]) + json.loads(events[name][1])
    raw = scores("profile")
    row["profile"] = rank(raw, root)
    if n > 3:
        changes = [float(events[f"refine/{i}"][0]) for i in range(12)]
        parallel = [float(events[f"refine/{i}"][1]) for i in range(12)]
        votes = [float(events[f"vote/{i}"][0]) for i in range(12)]
        # The two votes are interleaved in Rust. Separate their additive
        # effects, then check the reconstruction against the actual arrays.
        relative = changes + [-changes[(i + 3) % 12] for i in range(12)]
        seventh = [-x for x in parallel] + parallel
        mid = [x + y for x, y in zip(raw, relative, strict=True)]
        refined = scores("refined")
        actual = scores("scored")
        for i in range(24):
            if abs(mid[i] + seventh[i] - refined[i]) > 1e-14 or refined[i] + votes[i % 12] != actual[i]:
                raise ValueError("stage mismatch")
        row.update(relative=rank(mid, root), refined=rank(refined, root),
                   relative_delta=relative[root] - relative[root + 12],
                   seventh_delta=-2 * parallel[root], tonic_vote=votes[root])
    eligible = None if n > 3 else {
        i for i in range(24) if all(dist[(i + x) % 12] >= minimum for x in (0, 7, 4 if i < 12 else 3))
    }
    row["scored"] = rank(scores("scored"), root)
    row["selection"] = rank(scores("scored"), root, eligible)
    best, second = map(float, events["top"])
    for actual, field in ((best, "best_score"), (second, "second_score")):
        if (None if actual == -math.inf else actual) != row["selection"][field]:
            raise ValueError("score mismatch")
    if math.isfinite(second) and best - second != row["selection"]["gap"]:
        raise ValueError("gap mismatch")
    if reject:
        if result:
            raise ValueError("unexpected key")
        return row
    i, mode = events["before"]
    before = NOTES[int(i)] + " " + mode.lower()
    if row["selection"]["best"] != before or before.split()[0] != result.split()[0]:
        raise ValueError("winner mismatch or tonic changed")
    if before != result:
        row["flip"] = mode.lower() + "->" + result.split()[1]
    row["before"] = before
    if "challenge" in events:
        row["challenge"] = float(events["challenge"][0])
        if (row["challenge"] >= 0.01) != (before != result):
            raise ValueError("inconsistent alternate challenge")
    row["margin"] = float(events["margin"][0])
    if row["margin"] > best - second or row["confidence"] > min(1., best * min(1., (best - second) / .2)):
        raise ValueError("confidence increased")
    if not math.isfinite(row["margin"]):
        if second != -math.inf or row["margin"] != math.inf:
            raise ValueError("unexpected non-finite margin")
        # One eligible triad has no runner-up. Record an absent gap.
        row["margin"] = None
    if "final" in events:
        if "contrast" in events:
            row["contrast"] = float(events["contrast"][0])
        total, gap = map(float, events["final"])
        bass, sixth, leading, conflict, scale, independent = map(float, events.get("parts", [0] * 6))
        row["support"] = dict(bass=scale * bass, sixth=scale * sixth, leading=leading,
                              conflict=conflict, raw=independent + leading + conflict,
                              clamped=total, gap=gap)
    return row


def trace(work, tree, *, training=None):
    if training is None:
        corpus(work, legacy=True)
    else:
        training_corpus(work)
    rows = observe(work, tree, training or LEGACY)
    if training is None and len(rows) != 384:
        raise ValueError("wrong v2 panel")
    return rows


def observe(work, tree, driver):
    src = shutil.copytree(tree / "src", work / "observed/src")
    path = src / "tonality.rs"
    path.write_text(instrument(path.read_text(encoding="utf-8")), encoding="utf-8")
    libs = {"plain": library(work, tree, "plain"), "observed": library(work, src.parent, "observed")}
    binary = runner(work, DRIVER + driver, libs, "observe")
    with subprocess.Popen([binary], text=True, stdout=subprocess.PIPE) as process:
        try:
            rows = read_trace(process.stdout)
        except BaseException:
            process.kill()
            raise
        if process.wait():
            raise ValueError("trace failed")
    return rows


def read_trace(lines):
    rows, events = {}, {}
    for line in lines:
        name, *data = line.rstrip("\n").split("\t")
        if name == "end":
            identity, *output = data
            if identity in rows:
                raise ValueError("duplicate ID")
            rows[identity] = parse(events, *output)
            events = {}
        else:
            if name in ("refine", "vote"):
                name += "/" + data.pop(0)
            if name in events:
                raise ValueError("duplicate event")
            events[name] = data
    if events or not rows:
        raise ValueError("incomplete trace")
    return rows


def summary(rows):
    counts = Counter()
    for r in rows.values():
        mode = r["target"].partition(" ")[2] or "tonic"
        a, b = r["before"], r["after"]
        if r["reject"]:
            counts[mode + "/" + r["reject"]] += 1
        else:
            counts[mode + "/" + a.split()[1] + "->" + b.split()[1]] += 1
            if a != b:
                counts["saved"] += r["target"] == b
                counts["lost"] += r["target"] == a
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", default=BASE)
    parser.add_argument("--training", action="store_true")
    args = parser.parse_args()
    if args.training and args.revision != BASE:
        parser.error("only the baseline is observed on the training split")
    with TemporaryDirectory(prefix="sonorill-observe-") as tmp:
        root = Path(tmp)
        data = trace(root, extract(root / "engine", args.revision),
                     training=TRAINING if args.training else None)
        if args.training and len(data) != 14496:
            raise ValueError("wrong training set")
    print(json.dumps(summary(data), sort_keys=True), file=sys.stderr)
    print(json.dumps(data, sort_keys=True, indent=2, allow_nan=False))
