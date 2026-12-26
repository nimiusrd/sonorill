"""Offline evaluation of the actual Sonorill analyzer and ranking API. Python 3.12+."""

import argparse
from collections import Counter, defaultdict
from contextlib import closing, contextmanager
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
# Frozen before changing the analyzer. Two sheets per style, sampled from
# the slower and faster halves with seed 42. These IDs never reach Rust.
HELD_OUT_PLAYERS = {"04", "05"}
HELD_OUT_SHEETS = {
    "BN1-147-Gb", "BN2-131-B", "Funk1-97-C", "Funk2-119-G", "Jazz1-130-D",
    "Jazz3-150-C", "Rock1-130-A", "Rock2-85-F", "SS2-88-F", "SS3-98-C",
}


def analyze(items, *, executable=None):
    """Stream (label, WAV path or bytes) pairs. Labels stay on this side of the pipe."""
    labels, reports = [], []
    order = defaultdict(list)
    command = ["cargo", "run", "--release", "--frozen", "--quiet", "--example", "evaluate"]
    if executable is not None:
        command = [str(executable.resolve())]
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


def clip_bytes(w, start, frames):
    """Encode an exact frame range as a self-contained integer PCM WAV."""
    w.setpos(start)
    data = w.readframes(frames)
    if len(data) != frames * w.getnchannels() * w.getsampwidth():
        raise ValueError("truncated clip")
    buf = io.BytesIO()
    with wave.open(buf, "wb") as clip:
        clip.setparams(w.getparams())
        clip.writeframes(data)
    return buf.getvalue()


def timed_excerpts(w, seconds, starts):
    """Return two (start frame, WAV bytes) pairs using exact integer offsets."""
    if seconds <= 0 or not 0 <= starts[0] < starts[1] < 100:
        raise ValueError("expected positive seconds and increasing start percentages in [0, 100)")
    frames = seconds * w.getframerate()
    first, last = (w.getnframes() * p // 100 for p in starts)
    if first + frames > last or last + frames > w.getnframes():
        raise ValueError("recording too short for non-overlapping excerpts")
    return [(start, clip_bytes(w, start, frames)) for start in (first, last)]


def excerpt_pair(w, seconds, starts):
    return [clip for _, clip in timed_excerpts(w, seconds, starts)]


def segment_scores(labels, rankings, queries=None):
    """Only later excerpts compete. Earlier excerpts and full tracks are never hits."""
    anchors = [i for i, (recording, part) in enumerate(labels)
               if part == 0 and (queries is None or recording in queries)]
    n = sum(part == 1 for _, part in labels)
    result = {"pairs": len(anchors)}
    for profile, order in rankings.items():
        rows = [[labels[j][0] == labels[i][0] for j in order[i] if labels[j][1] == 1]
                for i in anchors]
        result[profile] = retrieval(rows, n, 1)
    return result


def local_items(root, counts, excerpts=None):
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
            seconds, first, last = excerpts or (20, 20, 65)
            clips = excerpt_pair(w, seconds, (first, last))
        # Remove exact duplicates of the pair before assigning anonymous IDs.
        identity = tuple(hashlib.sha256(c).digest() for c in clips)
        if identity in seen:
            counts["duplicates"] += 1
            continue
        seen.add(identity)
        number = len(seen)
        for part, clip in enumerate(clips):
            yield (number, part), clip
        if excerpts is None:
            yield (number, 2), path


def consistency(pairs):
    return {
        "bpm": agreement(pairs, "bpm", lambda a, b: max(a, b) / min(a, b) <= 1.04),
        "key": agreement(pairs, "key", lambda a, b: a == b),
        "median_absolute_change": {
            name: median(abs(a["metrics"][i] - b["metrics"][i]) for a, b in pairs)
            for i, name in enumerate(METRICS)
        },
    }


def local(root, excerpts=None):
    counts = Counter()
    labels, reports, rankings = analyze(local_items(root, counts, excerpts))
    step = 3 if excerpts is None else 2
    pairs = list(zip(reports[::step], reports[1::step], strict=True))
    if len(pairs) < 5:
        raise ValueError("need at least five distinct WAVs of 60 seconds or longer")
    result = {"input": dict(counts), **consistency(pairs), **segment_scores(labels, rankings)}
    if excerpts is None:
        full = reports[2::3]
        result["full"] = {
            "seconds": sum(r["frames"] / r["rate"] for r in full),
            "bpm": sum(r["bpm"] is not None for r in full),
            "key": sum(r["key"] is not None for r in full),
        }
    # The latter half of the shuffled collection can serve as extra queries
    # while retaining every recording in the candidate set.
    second_half = range(len(pairs) // 2 + 1, len(pairs) + 1)
    result["subsets"] = {"second_half": segment_scores(labels, rankings, second_half)}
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


def compare(report, jams, *, start_frame=None):
    """Compare a recording or excerpt with the annotated tempo and global key."""
    duration = jams["file_metadata"]["duration"]
    offset = 0 if start_frame is None else start_frame
    start = offset / report["rate"]
    end = (offset + report["frames"]) / report["rate"]
    if start_frame is None and abs(end - duration) > 0.01:
        raise ValueError("audio duration does not match annotation")
    if start_frame is not None and (start < 0 or end > duration + 0.01):
        raise ValueError("excerpt outside annotated recording")
    data = defaultdict(list)
    for annotation in jams["annotations"]:
        if annotation["namespace"] in {"tempo", "key_mode", "beat_position", "note_midi"}:
            data[annotation["namespace"]].extend(annotation["data"])
    (tempo,) = data["tempo"]
    (key,) = data["key_mode"]
    expected = key_name(key["value"])
    bpm = report["bpm"] or 0
    reference = tempo["value"]
    grid = [b["time"] - start for b in data["beat_position"]
            if start_frame is None or start <= b["time"] < end]
    beats = [i / report["rate"] for i in report["beats"]]
    matched = beat_matches(grid, beats)
    # This is a duration proxy, not the energy distribution of a recording.
    notes = [0.0] * 12
    for n in data["note_midi"]:
        length = n["duration"]
        if start_frame is not None:
            length = max(0, min(end, n["time"] + length) - max(start, n["time"]))
        notes[round(n["value"]) % 12] += length
    length = sum(notes)
    overlap = sum(min(n / length, c) for n, c in zip(notes, report["chroma"])) if length else None
    return {
        "bpm": report["bpm"] is not None,
        "strict": abs(bpm - reference) <= 0.04 * reference,
        "half": abs(bpm - 0.5 * reference) <= 0.02 * reference,
        "double": abs(bpm - 2 * reference) <= 0.08 * reference,
        "beats": len(beats), "grid": len(grid), "matched": matched,
        "f1": 2 * matched / (len(grid) + len(beats)) if grid or beats else None,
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
    result = {"n": len(rows), **counts}
    for field, name in [("f1", "macro_f1"), ("chroma", "chroma_overlap")]:
        values = [r[field] for r in rows if r[field] is not None]
        result[name] = mean(values) if values else None
        if len(values) != len(rows):
            result[name + "_count"] = len(values)
    return result


def cross_player(labels, order, queries=None):
    """Filter queries independently of the gallery. Remove same-sheet hits for style."""
    lead_rows, style_rows = [], []
    sizes = set()
    if queries is None:
        queries = range(len(labels))
    for i in queries:
        player, lead, _ = labels[i]
        ranking = order[i]
        # Keep missing candidates in the denominators, even for empty rankings.
        gallery = [other for p, other, _ in labels if p != player]
        sizes.add((len(gallery), gallery.count(lead),
                   sum(other != lead and style(other) == style(lead) for other in gallery)))
        others = [labels[i][1] for i in ranking if labels[i][0] != player]
        lead_rows.append([other == lead for other in others])
        style_rows.append([style(other) == style(lead) for other in others if other != lead])
    if len(sizes) != 1:
        raise ValueError("expected balanced GuitarSet galleries")
    n, same_sheet, same_style = sizes.pop()
    return {"lead": retrieval(lead_rows, n, same_sheet),
            "style": retrieval(style_rows, n - same_sheet, same_style)}


def development_item(name):
    player, sheet, _ = name.split("_")
    return player not in HELD_OUT_PLAYERS and sheet not in HELD_OUT_SHEETS


def held_out_queries(labels):
    players = [i for i, (player, _, _) in enumerate(labels) if player in HELD_OUT_PLAYERS]
    both = [i for i in players if labels[i][1] in HELD_OUT_SHEETS]
    return {"held_out_players": players, "held_out_players_and_sheets": both}


def guitarset_segments(names, recordings, annotations, development, excerpts):
    seconds, first, last = excerpts

    def items():
        for i, name in enumerate(names):
            with wave.open(io.BytesIO(recordings.read(name + "_mic.wav")), "rb") as w:
                clips = timed_excerpts(w, seconds, (first, last))
            for part, (start, clip) in enumerate(clips):
                yield (i, part, start), clip

    timed_labels, reports, rankings = analyze(items())
    labels = [(i, part) for i, part, _ in timed_labels]
    pairs = list(zip(reports[::2], reports[1::2], strict=True))
    rows = []
    for i, name in enumerate(names):
        jams = json.loads(annotations.read(name + ".jams"))
        for index in (2 * i, 2 * i + 1):
            rows.append(compare(reports[index], jams, start_frame=timed_labels[index][2]))
    result = {"clip_analysis": summary(rows), **consistency(pairs), **segment_scores(labels, rankings)}
    if not development:
        result["subsets"] = {}
        for group, queries in held_out_queries([name.split("_") for name in names]).items():
            subset = segment_scores(labels, rankings, queries)
            subset["clip_analysis"] = summary([rows[2 * i + part] for i in queries for part in (0, 1)])
            result["subsets"][group] = subset
    return result


@contextmanager
def guitarset_source(root, development=False):
    """Share validation, eligibility and tie ordering across the two sampling methods."""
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
        if development:
            names = [name for name in names if development_item(name)]
            if len(names) != 160:
                raise ValueError("expected 160 development recordings")
        # Avoid sorting ties by the lead-sheet name.
        random.Random(42).shuffle(names)
        yield names, recordings, annotations


def guitarset(root, development=False, excerpts=None):
    with guitarset_source(root, development) as (names, recordings, annotations):
        if excerpts is not None:
            return guitarset_segments(names, recordings, annotations, development, excerpts)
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
    if not development:
        results["subsets"] = {}
        for group, queries in held_out_queries(labels).items():
            subset = {"analysis": summary([groups["all"][i] for i in queries])}
            for name, order in rankings.items():
                subset[name] = cross_player(labels, order, queries)
            results["subsets"][group] = subset
    return results


def style(lead):
    return lead.split("-")[0][:-1]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=["guitarset", "local"])
    parser.add_argument("directory", type=Path)
    parser.add_argument("--clips", nargs=3, type=int, metavar=("SECONDS", "FIRST_PCT", "LAST_PCT"),
                        help="only compare two non-overlapping clips from each recording")
    parser.add_argument("--development", action="store_true",
                        help="only analyze the 160 GuitarSet recordings used for development")
    args = parser.parse_args()
    if args.corpus == "guitarset":
        result = guitarset(args.directory, args.development, args.clips)
    elif args.development:
        parser.error("--development is only available for GuitarSet")
    else:
        result = local(args.directory, args.clips)
    if args.clips is not None:
        result["clips"] = args.clips
    print(json.dumps(result, indent=2, allow_nan=False))
