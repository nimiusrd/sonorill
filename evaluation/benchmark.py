"""Offline evaluation of the actual Sonorill analyzer and ranking API. Python 3.12+."""

import argparse
from collections import Counter, defaultdict
from contextlib import closing
import hashlib
import io
import json
from math import comb
from pathlib import Path
import random
import shutil
from statistics import mean, median
import subprocess
import wave
import zipfile


METRICS = "energy brightness bass density rhythm dynamics complexity contrast".split()
# Timing and duplicate note reports in marl/GuitarSet issues 5 and 4.
FLAGGED = {"04_BN3-154-E_comp", "04_Jazz1-200-B_comp", "02_Funk2-119-G_comp"}


def analyze(items):
    """Stream (label, WAV path or bytes) pairs. Labels stay on this side of the pipe."""
    labels, reports = [], []
    order = defaultdict(list)
    command = ["cargo", "run", "--release", "--frozen", "--quiet", "--example", "evaluate"]
    with subprocess.Popen(command, cwd=Path(__file__).resolve().parents[1],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        with closing(child.stdin):
            for label, audio in items:
                if isinstance(audio, Path):
                    child.stdin.write(f"{audio.stat().st_size}\n".encode())
                    with audio.open("rb") as source:
                        shutil.copyfileobj(source, child.stdin)
                else:
                    child.stdin.write(f"{len(audio)}\n".encode())
                    child.stdin.write(audio)
                child.stdin.flush()
                report = json.loads(child.stdout.readline())
                if not all(0 <= v <= 1 for v in report["metrics"]):
                    raise ValueError("invalid metric")
                reports.append(report)
                labels.append(label)
        for _ in labels:
            for profile, ranking in json.loads(child.stdout.readline()).items():
                order[profile].append(ranking)
        if child.wait():
            raise RuntimeError("Sonorill evaluation failed")
    return labels, reports, order


def retrieval(queries, n, relevant):
    """Each query yields a ranked list of booleans. Missing hits count as misses."""
    queries = list(queries)
    positions = [[i for i, hit in enumerate(row, 1) if hit] for row in queries]
    first = [p[0] if p else float("inf") for p in positions]
    return {
        "queries": len(first), "candidates": n, "relevant": relevant,
        "top1": sum(r == 1 for r in first), "hit5": sum(r <= 5 for r in first),
        "precision5": mean(sum(r <= 5 for r in p) / 5 for p in positions),
        "mrr": mean(1 / r for r in first),
        "map": mean(sum(k / r for k, r in enumerate(p, 1)) / relevant for p in positions),
        "random_top1": relevant / n,
        "random_hit5": 1 - comb(n - relevant, 5) / comb(n, 5),
    }


def agreement(pairs, field, same):
    known = [(a[field], b[field]) for a, b in pairs if None not in (a[field], b[field])]
    return {"available": len(known), "agree": sum(same(a, b) for a, b in known)}


def local_items(root, counts):
    """Do not persist file names, clips or per-recording features."""
    seen = set()
    paths = sorted(p for p in root.rglob("*") if p.is_file() and p.suffix.lower() == ".wav")
    random.Random(42).shuffle(paths)
    for path in paths:
        counts["files"] += 1
        with wave.open(str(path), "rb") as w:
            rate, length = w.getframerate(), w.getnframes()
            if length < 60 * rate:
                counts["short"] += 1
                continue
            clips = []
            for percent in (20, 65):
                w.setpos(length * percent // 100)
                data = w.readframes(20 * rate)
                if len(data) != 20 * rate * w.getnchannels() * w.getsampwidth():
                    raise ValueError("truncated clip")
                buf = io.BytesIO()
                with wave.open(buf, "wb") as clip:
                    clip.setparams(w.getparams())
                    clip.writeframes(data)
                clips.append(buf.getvalue())
        # Remove exact duplicates of the pair before assigning anonymous IDs.
        identity = tuple(hashlib.sha256(c).digest() for c in clips)
        if identity in seen:
            counts["duplicates"] += 1
            continue
        seen.add(identity)
        number = len(seen)
        for part, clip in enumerate(clips):
            yield (number, part), clip
        yield (number, 2), path


def local(root):
    counts = Counter()
    labels, reports, rankings = analyze(local_items(root, counts))
    pairs = list(zip(reports[::3], reports[1::3], strict=True))
    full = reports[2::3]
    n = len(pairs)
    if n < 5:
        raise ValueError("need at least five distinct WAVs of 60 seconds or longer")
    result = {
        "input": dict(counts), "pairs": n,
        "full": {
            "seconds": sum(r["frames"] / r["rate"] for r in full),
            "bpm": sum(r["bpm"] is not None for r in full),
            "key": sum(r["key"] is not None for r in full),
        },
        "bpm": agreement(pairs, "bpm", lambda a, b: max(a, b) / min(a, b) <= 1.04),
        "key": agreement(pairs, "key", lambda a, b: a == b),
        "median_absolute_change": {
            name: median(abs(a["metrics"][i] - b["metrics"][i]) for a, b in pairs)
            for i, name in enumerate(METRICS)
        },
    }
    for name, order in rankings.items():
        rows = [[labels[j][0] == labels[i][0] for j in order[i] if labels[j][1] == 1]
                for i in range(0, len(labels), 3)]
        result[name] = retrieval(rows, n, 1)
    return result


def key_name(key):
    tonic, mode = key.split(":")
    sharp = {"Db": "C#", "Eb": "D#", "Gb": "F#", "Ab": "G#", "Bb": "A#"}
    return f"{sharp.get(tonic, tonic)} {mode}"


def beat_matches(reference, detections):
    """Maximum one-to-one matches on two sorted timelines, including time zero."""
    i = matches = 0
    for beat in detections:
        while i < len(reference) and reference[i] < beat - 0.070:
            i += 1
        if i < len(reference) and reference[i] <= beat + 0.070:
            matches += 1
            i += 1
    return matches


def compare(report, jams):
    if abs(report["frames"] / report["rate"] - jams["file_metadata"]["duration"]) > 0.01:
        raise ValueError("audio duration does not match annotation")
    data = defaultdict(list)
    for annotation in jams["annotations"]:
        if annotation["namespace"] in {"tempo", "key_mode", "beat_position", "note_midi"}:
            data[annotation["namespace"]].extend(annotation["data"])
    (tempo,) = data["tempo"]
    (key,) = data["key_mode"]
    expected = key_name(key["value"])
    bpm = report["bpm"] or 0
    reference = tempo["value"]
    grid = [b["time"] for b in data["beat_position"]]
    beats = [i / report["rate"] for i in report["beats"]]
    matched = beat_matches(grid, beats)
    # This is a duration proxy, not the energy distribution of a recording.
    notes = [0.0] * 12
    for n in data["note_midi"]:
        notes[round(n["value"]) % 12] += n["duration"]
    length = sum(notes)
    overlap = sum(min(n / length, c) for n, c in zip(notes, report["chroma"]))
    return {
        "bpm": report["bpm"] is not None,
        "strict": abs(bpm - reference) <= 0.04 * reference,
        "half": abs(bpm - 0.5 * reference) <= 0.02 * reference,
        "double": abs(bpm - 2 * reference) <= 0.08 * reference,
        "beats": len(beats), "grid": len(grid), "matched": matched,
        "f1": 2 * matched / (len(grid) + len(beats)),
        "key": report["key"] is not None,
        "correct": report["key"] == expected,
        "tonic": (report["key"] or "").split(" ")[0] == expected.split(" ")[0],
        "chroma": overlap,
        "mode": expected.split()[1],
    }


def summary(rows):
    keys = ["bpm", "strict", "half", "double", "beats", "grid", "matched",
            "key", "correct", "tonic"]
    counts = {k: sum(r[k] for r in rows) for k in keys}
    return {"n": len(rows), **counts, "macro_f1": mean(r["f1"] for r in rows),
            "chroma_overlap": mean(r["chroma"] for r in rows)}


def cross_player(labels, order):
    """Keep all ten other performances of a lead sheet, then exclude them for style."""
    lead_rows, style_rows = [], []
    for (player, lead, _), ranking in zip(labels, order, strict=True):
        others = [labels[i][1] for i in ranking if labels[i][0] != player]
        lead_rows.append([other == lead for other in others])
        style_rows.append([style(other) == style(lead) for other in others if other != lead])
    # Six players x 30 sheets x two roles. Five styles, six sheets each.
    return {"lead": retrieval(lead_rows, 300, 10),
            "style": retrieval(style_rows, 290, 50)}


def guitarset(root):
    audio = root / "audio_mono-mic.zip"
    notes = root / "annotation.zip"
    for path, expected in [(audio, "275966d6610ac34999b58426beb119c3"),
                           (notes, "b39b78e63d3446f2e54ddb7a54df9b10")]:
        with path.open("rb") as f:
            if hashlib.file_digest(f, "md5").hexdigest() != expected:
                raise ValueError(f"expected GuitarSet 1.1.0 {path.name}")

    with zipfile.ZipFile(notes) as annotations, zipfile.ZipFile(audio) as recordings:
        names = sorted(n.removesuffix(".jams") for n in annotations.namelist()
                       if n.endswith(".jams"))
        if len(set(names)) != 360 or len(names) != 360:
            raise ValueError("expected 360 distinct annotated recordings")
        # Avoid sorting ties by the lead-sheet name.
        random.Random(42).shuffle(names)
        labels, reports, rankings = analyze(
            (name.split("_"), recordings.read(name + "_mic.wav")) for name in names
        )
        groups = defaultdict(list)
        for name, (_, lead, role), report in zip(names, labels, reports, strict=True):
            jams = json.loads(annotations.read(name + ".jams"))
            row = compare(report, jams)
            for group in ("all", role, style(lead), row["mode"]):
                groups[group].append(row)
            if name not in FLAGGED:
                groups["unflagged"].append(row)
            if report["tempo_conf"] >= 0.5:
                groups["tempo_conf_0.5"].append(row)
            if report["key_conf"] >= 0.5:
                groups["key_conf_0.5"].append(row)
    results = {"analysis": {k: summary(v) for k, v in sorted(groups.items())}}
    for name, order in rankings.items():
        results[name] = cross_player(labels, order)
    return results


def style(lead):
    return lead.split("-")[0][:-1]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=["guitarset", "local"])
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    run = guitarset if args.corpus == "guitarset" else local
    print(json.dumps(run(args.directory), indent=2, allow_nan=False))
