"""Compare one contiguous excerpt to four slices with the same PCM frame budget."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import random
import subprocess
import wave

from benchmark import (
    analyze, agreement, development_item, excerpt_pair, guitarset_source, key_name, segment_scores,
)
from versions import key_stability, recordings


def distributed_pair(stream, seconds):
    """Assign eight disjoint slices in A B B A B A A B order, as in KeyCheck.ranges."""
    length = stream.getnframes()
    budget = seconds * stream.getframerate()
    if budget < 4 or 2 * budget > length:
        raise ValueError("need two full non-empty sets of four slices")
    spare = length - 2 * budget
    clips = []
    for side in range(2):
        output = io.BytesIO()
        with wave.open(output, "wb") as clip:
            clip.setparams(stream.getparams())
            clip.setnframes(budget)
            for i in range(4):
                # Round only cumulative frame counts, even at odd sample rates.
                before = i * budget // 4
                size = (i + 1) * budget // 4 - before
                # Put the unused frames between slices, leaving half a gap at each end.
                order = 1 - side if i in (1, 2) else side
                gap = (4 * i + 1 + 2 * order) * spare // 16
                start = 2 * before + order * size + gap
                stream.setpos(start)
                data = stream.readframes(size)
                if len(data) != size * stream.getsampwidth() * stream.getnchannels():
                    raise ValueError("truncated slice")
                clip.writeframesraw(data)
        clips.append(output.getvalue())
    return clips


def batches(sources, seconds, starts, distributed, minimum):
    """Keep the same recordings and duplicate check in both runs."""
    seen = set()
    for number, source in enumerate(sources()):
        with wave.open(source, "rb") as stream:
            if stream.getnframes() < minimum * stream.getframerate():
                continue
            original = excerpt_pair(stream, seconds, starts)
            identity = tuple(hashlib.sha256(clip).digest() for clip in original)
            if identity in seen:
                continue
            seen.add(identity)
            clips = distributed_pair(stream, seconds) if distributed else original
        for side, clip in enumerate(clips):
            yield (number, side), clip


def compare_full(cli, sources, seconds, labels, continuous, distributed):
    """Verify both independent WAV reads and compare to full-track estimates."""
    paths = list(sources())
    full = []
    for (index, _), pair in zip(labels[::2], distributed, strict=True):
        def run(*args):
            command = [str(cli.resolve()), *args, paths[index]]
            return json.loads(subprocess.run(command, stdout=subprocess.PIPE, check=True).stdout)

        check = run("--check-key", str(seconds))
        a, b = pair
        key = a["key"] if a["key"] == b["key"] else None
        expected = [{"key": r["key"], "key_confidence": r["key_conf"]} for r in pair]
        if check["key"] != key or check["estimates"] != expected:
            raise ValueError(f"seekable and sequential key results differ at index {index}")
        full.append(run()["key"])

    def score(pairs):
        known = [(k, r["key"]) for k, pair in zip(full, pairs, strict=True) for r in pair
                 if k is not None and r["key"] is not None]
        matching = [(k, a["key"]) for k, (a, b) in zip(full, pairs, strict=True)
                    if k is not None and a["key"] is not None and a["key"] == b["key"]]
        return {
            "compared": len(known), "agree": sum(k == v for k, v in known),
            "consensus_compared": len(matching), "consensus_agree": sum(k == v for k, v in matching),
        }

    shared = [(k, a["key"], b["key"])
              for k, earlier, later in zip(full, continuous, distributed, strict=True)
              for a, b in zip(earlier, later, strict=True) if None not in (k, a["key"], b["key"])]
    return {
        "verified": len(full), "classified": sum(k is not None for k in full),
        "continuous": score(continuous), "distributed": score(distributed),
        "common": {"compared": len(shared), "continuous_agree": sum(k == a for k, a, _ in shared),
                   "distributed_agree": sum(k == b for k, _, b in shared)},
    }


def compare_methods(sources, seconds, starts, *, minimum=0, references=None, development=None,
                    cli=None):
    result = {"seconds_per_input": seconds, "slices": 4}
    baseline = None
    for method in ("continuous", "distributed"):
        inputs = batches(sources, seconds, starts, method == "distributed", minimum)
        labels, reports, rankings = analyze(inputs)
        pairs = list(zip(reports[::2], reports[1::2], strict=True))
        if len(pairs) < 5:
            raise ValueError("expected at least five eligible recordings")
        if baseline is not None and labels != baseline[0]:
            raise ValueError("sample membership changed between runs")
        scores = {
            "key": agreement(pairs, "key", lambda a, b: a == b),
            **key_stability(pairs, baseline[1] if baseline else None),
            **segment_scores(labels, {p: rankings[p] for p in ("default", "segment")}),
        }
        # Joined clips contain artificial boundaries. Do not score their beats or BPM.
        if references is not None:
            if len(pairs) != len(references):
                raise ValueError("missing annotated input")
            correct = [r["key"] == references[i] for (i, _), r in zip(labels, reports, strict=True)]
            scores["correct"] = sum(correct)
            scores["both_correct"] = sum(a and b for a, b in zip(correct[::2], correct[1::2]))
            scores["outside_development"] = sum(
                hit for (i, _), hit in zip(labels, correct) if i not in development
            )
            scores["outside_inputs"] = 2 * (len(pairs) - len(development))
        result[method] = scores
        if baseline is None:
            baseline = (labels, pairs)
        elif cli is not None:
            result["full_reference"] = compare_full(cli, sources, seconds, labels, baseline[1], pairs)
    return result


def guitarset(root):
    with guitarset_source(root) as (names, audio, annotations):
        def sources():
            for name in names:
                yield io.BytesIO(audio.read(name + "_mic.wav"))

        references = []
        for name in names:
            jams = json.loads(annotations.read(name + ".jams"))
            key, = [row for a in jams["annotations"] if a["namespace"] == "key_mode"
                    for row in a["data"]]
            references.append(key_name(key["value"]))
        development = {i for i, name in enumerate(names) if development_item(name)}
        return compare_methods(sources, 6, (10, 55), references=references, development=development)


def local(source, cli=None, *, seconds=20):
    if source.is_dir():
        paths = sorted(p for p in source.rglob("*") if p.is_file() and p.suffix.lower() == ".wav")
        random.Random(42).shuffle(paths)
    else:
        paths = [path for _, path in recordings(source)]
    return compare_methods(lambda: map(str, paths), seconds, (20, 65), minimum=60, cli=cli)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=["local", "guitarset"])
    parser.add_argument("source", type=Path, help="WAV directory, private TSV or GuitarSet folder")
    parser.add_argument("--cli", type=Path, help="also verify --check-key and compare full tracks (local)")
    parser.add_argument("--seconds", type=int, choices=range(1, 22),
                        help="seconds per estimate on local recordings of at least 60 s (default 20)")
    args = parser.parse_args()
    if args.corpus == "local":
        result = local(args.source, args.cli, seconds=args.seconds or 20)
    else:
        if args.cli is not None or args.seconds is not None:
            parser.error("--cli and --seconds require the local corpus")
        result = guitarset(args.source)
    print(json.dumps(result, indent=2, allow_nan=False))
