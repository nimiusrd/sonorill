"""Compare key estimates after rotating loops or moving a labeled excerpt by a second."""

import argparse
from collections import defaultdict
import io
from itertools import batched
import json
from pathlib import Path
import subprocess
import wave

from benchmark import HELD_OUT_PLAYERS, analyze, clip_bytes, guitarset_source
from modes import (
    annotated_key, breakdown, compare, labeled_files, relation, summary, tonic_counts, transpose,
)
from stability import shared


def rotations(source, divisions=3):
    """One full cycle per start. Rotate whole frames, keeping all channels together."""
    frames = source.getnframes()
    if not 2 <= divisions <= min(frames, 8):
        raise ValueError("need 2 to 8 distinct start frames")
    size = source.getsampwidth() * source.getnchannels()
    source.rewind()
    data = source.readframes(frames)
    if len(data) != frames * size:
        raise ValueError("truncated loop")
    for i in range(divisions):
        boundary = frames * i // divisions * size
        output = io.BytesIO()
        with wave.open(output, "wb") as target:
            target.setparams(source.getparams())
            target.writeframes(data[boundary:] + data[:boundary])
        yield output.getvalue()


def loop_inputs(manifest, divisions, *, include_long=False, tonic_only=False):
    for (number, ref), path in labeled_files(manifest, tonic_only=tonic_only):
        with wave.open(str(path), "rb") as source:
            short = source.getnframes() < 8 * source.getframerate()
            if short or include_long:
                group = "under_8s" if short else "at_least_8s"
                for clip in rotations(source, divisions):
                    yield (group, number, ref), clip


def transposed_cycles(items, semitones):
    """Shift playback and reference together, keeping the original cuts and duration groups."""
    for (group, index, ref), clip in items:
        shifted, audio = transpose(clip, ref, semitones)
        yield (group, index, shifted), audio


def bar_clips(source, beats, *, bars=4, offset=0):
    """Use complete phrases on annotated downbeats. Drop any incomplete final phrase."""
    if bars not in (4, 8) or not 0 <= offset < bars or offset + bars > 12:
        raise ValueError("expected a four- or eight-bar phrase and an offset fitting 12 bars")
    if len(beats) not in (48, 64) or any(
        b["value"]["position"] != i % 4 + 1 or b["value"]["num_beats"] != 4
        or b["value"]["beat_units"] != 4 for i, b in enumerate(beats)
    ):
        raise ValueError("expected 12 or 16 bars in 4/4")
    rate = source.getframerate()
    times = [round(b["time"] * rate) for b in beats] + [source.getnframes()]
    if times[0] != 0 or any(a >= b for a, b in zip(times, times[1:])):
        raise ValueError("unordered beats or invalid clip boundaries")
    step = 4 * bars
    for i in range(4 * offset, len(beats) - step + 1, step):
        yield clip_bytes(source, times[i], times[i + step] - times[i])


def bar_inputs(root, divisions, *, bars=4, offset=0):
    """The recording's global annotation is a proxy for the key of each phrase."""
    with guitarset_source(root) as (names, audio, labels):
        for name in names:
            data = json.loads(labels.read(name + ".jams"))["annotations"]
            beats, = [a["data"] for a in data if a["namespace"] == "beat_position"]
            key = annotated_key(labels, name)
            with wave.open(io.BytesIO(audio.read(name + "_mic.wav")), "rb") as source:
                for i, clip in enumerate(bar_clips(source, beats, bars=bars, offset=offset)):
                    start = offset + i * bars
                    group = "first_eight_bars" if start + bars <= 8 else "later_bars"
                    if start < 8 < start + bars:
                        group = "crossing_bar_eight"
                    with wave.open(io.BytesIO(clip), "rb") as cycle:
                        for cut in rotations(cycle, divisions):
                            yield (group, (name, i), key), cut


def adjacent_inputs(manifest, *, tonic_only=False):
    """Use the same recordings for every duration. Center the union of each pair."""
    for (number, ref), path in labeled_files(manifest, tonic_only=tonic_only):
        with wave.open(str(path), "rb") as source:
            rate = source.getframerate()
            n = source.getnframes()
            if n < 8 * rate:
                raise ValueError("need at least 8 seconds per recording")
            for seconds in range(3, 8):
                start = (n - (seconds + 1) * rate) // 2
                for offset in (start, start + rate):
                    yield (f"{seconds}s", number, ref), clip_bytes(source, offset, seconds * rate)


def guitar_inputs(root, seconds=6):
    if not 2 <= seconds <= 6:
        raise ValueError("GuitarSet supports durations of 2 through 6 seconds")
    with guitarset_source(root) as (names, audio, labels):
        for name in names:
            key = annotated_key(labels, name)
            split = "held_out_players" if name[:2] in HELD_OUT_PLAYERS else "other_players"
            with wave.open(io.BytesIO(audio.read(name + "_mic.wav")), "rb") as source:
                rate = source.getframerate()
                n = source.getnframes()
                for pct in (10, 55):
                    start = n * pct // 100
                    # Preserve the original anchor for the shortest recordings.
                    stop = n - seconds * rate
                    shift = rate if start + rate <= stop else -rate
                    if start > stop or not 0 <= start + shift <= stop:
                        raise ValueError("recording is too short for shifted GuitarSet excerpts")
                    for offset in (start, start + shift):
                        yield (split, (name, pct), key), clip_bytes(source, offset, seconds * rate)


def pair_outcomes(rows, column, tonic_only=False):
    """Compare each later start with the first. Missing keys can never agree."""
    for ref, versions in rows:
        anchor = versions[0][column]
        for entry in versions[1:]:
            other = entry[column]
            if anchor is None or other is None:
                yield None
            elif tonic_only:
                left, right = anchor.split()[0], other.split()[0]
                if left == right == ref:
                    yield "both_correct"
                else:
                    yield "exact" if left == right else "other"
            elif anchor == other == ref:
                yield "both_correct"
            else:
                yield relation(anchor, other)


def pair_counts(outcomes, tonic_only=False):
    known = [v for v in outcomes if v is not None]
    result = {
        "available": len(known),
        "agree": known.count("exact") + known.count("both_correct"),
        "both_correct": known.count("both_correct"),
    }
    if not tonic_only:
        result.update(relative_switches=known.count("relative"), parallel_switches=known.count("parallel"))
    return result


def tonic_breakdown(records, baseline):
    """Score a tonic-only annotation without inventing a reference mode."""
    def outcomes(column):
        result = []
        for row in records:
            key = row[column]
            if key is None:
                result.append(None)
            else:
                result.append("exact" if key.split()[0] == row[0] else "other")
        return result

    current = outcomes(1)
    previous = outcomes(2) if baseline else None
    result = {"n": len(records), "tonic": tonic_counts(current, previous),
              "current": {"unknown": current.count(None)}}
    if previous is not None:
        common = shared(current, previous)
        result.update(previous={"unknown": previous.count(None)}, common={
            "n": len(common),
            "tonic": tonic_counts([a for a, _ in common], [b for _, b in common]),
        })
    return result


def summarize(rows, baseline, tonic_only=False):
    anchors = [(ref, *versions[0]) for ref, versions in rows]
    moved = [(ref, *entry) for ref, versions in rows for entry in versions[1:]]
    score = tonic_breakdown if tonic_only else breakdown
    values = list(pair_outcomes(rows, 0, tonic_only))
    result = {
        "anchor": score(anchors, baseline),
        "moved": score(moved, baseline),
        "pairs": len(values), "current": pair_counts(values, tonic_only),
    }
    if not tonic_only:
        result["anchor_by_mode"] = summary(anchors, baseline)
    if baseline:
        previous = list(pair_outcomes(rows, 1, tonic_only))
        common = [(a, b) for a, b in zip(previous, values, strict=True)
                  if a is not None and b is not None]
        result.update(previous=pair_counts(previous, tonic_only), common={
            "previous": pair_counts((a for a, _ in common), tonic_only),
            "current": pair_counts((b for _, b in common), tonic_only),
        })
    return result


def cycle_report(batch, cli):
    """A complete loop must preserve the entire JSON at every seam."""
    command = [str(cli.resolve()), "--loop-key", "-"]
    anchor = None
    for _, clip in batch:
        report = json.loads(subprocess.check_output(command, input=clip))
        if anchor is None:
            anchor = report
        elif report != anchor:
            raise ValueError("rotating a complete cycle changed the loop analysis")
    return anchor


def loop_comparison(items, size, cli, baseline, baseline_loop_cli):
    for batch in batched(items, size):
        current = cycle_report(batch, cli)
        previous = [None] * len(batch)
        if baseline_loop_cli:
            old = cycle_report(batch, baseline_loop_cli)
            previous = [old["key"]] * len(batch)
        elif baseline:
            _, reports, _ = analyze(batch, executable=baseline)
            previous = [report["key"] for report in reports]
        for (label, _), old_key in zip(batch, previous, strict=True):
            yield label, (current["key"], old_key)


def evaluate(items, size, baseline=None, *, loop_cli=None, baseline_loop_cli=None, tonic_only=False):
    if baseline_loop_cli and (not loop_cli or baseline):
        raise ValueError("compare two loop CLIs without an ordinary baseline")
    groups = defaultdict(list)
    estimates = (loop_comparison(items, size, loop_cli, baseline, baseline_loop_cli)
                 if loop_cli else compare(items, baseline))
    paired = bool(baseline or baseline_loop_cli)
    for batch in batched(estimates, size):
        label = batch[0][0]
        if len(batch) != size or any(other != label for other, _ in batch):
            raise ValueError("incomplete or misaligned comparison")
        group, _, ref = label
        groups[group].append((ref, [keys for _, keys in batch]))
    if not groups:
        raise ValueError("no eligible inputs")
    result = {k: summarize(rows, paired, tonic_only) for k, rows in groups.items()}
    if len(groups) > 1:
        result["all"] = summarize([row for rows in groups.values() for row in rows], paired, tonic_only)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=("loops", "adjacent", "guitarset", "bars"))
    parser.add_argument("source", type=Path, help="key/wav TSV or GuitarSet directory")
    parser.add_argument("--seconds", type=int, choices=range(2, 7), help="GuitarSet duration (default 6)")
    parser.add_argument("--divisions", type=int, choices=range(2, 9), help="loop starts (default 3)")
    parser.add_argument("--semitones", type=int, choices=(-2, 2),
                        help="shift cycle playback rate and reference key (loops or bars)")
    parser.add_argument("--bars-per-loop", type=int, choices=(4, 8), help="phrase length (default 4)")
    parser.add_argument("--bar-offset", type=int, help="skip opening bars before grouping phrases")
    parser.add_argument("--loop-cli", type=Path, help="also check invariant --loop-key output with this CLI")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate binary")
    parser.add_argument("--baseline-loop-cli", type=Path, help="compare --loop-cli with this earlier loop CLI")
    parser.add_argument("--include-long", action="store_true", help="also evaluate loops of 8 seconds or more")
    parser.add_argument("--tonic-only", action="store_true",
                        help="read tonic/wav columns and score pitch class only (loops or adjacent)")
    args = parser.parse_args()
    if args.tonic_only and args.corpus not in ("loops", "adjacent"):
        parser.error("--tonic-only requires a local loops or adjacent manifest")
    if args.baseline_loop_cli and (not args.loop_cli or args.baseline):
        parser.error("--baseline-loop-cli requires --loop-cli and excludes --baseline")
    if args.seconds is not None and args.corpus != "guitarset":
        parser.error("--seconds applies only to guitarset")
    if args.include_long and args.corpus != "loops":
        parser.error("--include-long applies only to loops")
    if (args.bars_per_loop is not None or args.bar_offset is not None) and args.corpus != "bars":
        parser.error("--bars-per-loop and --bar-offset apply only to bars")
    if args.corpus == "bars":
        if not args.loop_cli:
            parser.error("provide --loop-cli to evaluate GuitarSet cycles")
        size = args.divisions or 3
        items = bar_inputs(args.source, size, bars=args.bars_per_loop or 4, offset=args.bar_offset or 0)
    elif args.corpus == "loops":
        size = args.divisions or 3
        items = loop_inputs(args.source, size, include_long=args.include_long, tonic_only=args.tonic_only)
    else:
        if args.divisions is not None or args.loop_cli or args.semitones is not None:
            parser.error("loop options apply only to loops and bars")
        size = 2
        items = (guitar_inputs(args.source, args.seconds or 6) if args.corpus == "guitarset"
                 else adjacent_inputs(args.source, tonic_only=args.tonic_only))
    if args.semitones is not None:
        items = transposed_cycles(items, args.semitones)
    result = evaluate(items, size, args.baseline, loop_cli=args.loop_cli,
                      baseline_loop_cli=args.baseline_loop_cli, tonic_only=args.tonic_only)
    print(json.dumps(result, indent=2, allow_nan=False))
