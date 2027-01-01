"""Supplementary post-lock CLI diagnostic on the new regression-test voicing."""
import argparse
from array import array
from collections import Counter
from io import BytesIO
import json
from math import sin, tau
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import wave

from mode_trace import NOTES
from seventh_regression import archives


def samples(rate, tonic, third):
    # As in tests/tonality.rs, sound the third without the fifth. Scale
    # frame counts from 11,025 Hz, leave headroom, and quantize once.
    parts = [(7350, (0, 7)), (3675, (0, third)), (1837, (0, 7, 8)), (3675, (0, 7, 2)),
             (7350, (0, 7, 10)), (7350, (0, 7, 5)), (14700, (0, 7))]
    pcm = array("h")
    for frames, chord in parts:
        n = round(frames * rate / 11025)
        steps = [tau * 440 * 2 ** ((48 + tonic + pitch - 69) / 12) / rate for pitch in chord]
        for j in range(n):
            level = 0.875 * min(1., min(j, n - 1 - j) / (.01 * rate))
            pcm.append(round(level * 32767 * sum(sin(j * s) for s in steps) / len(steps)))
    return pcm


def encode(rate, pcm, channels):
    if pcm.itemsize != 2:
        raise ValueError("expected a 16-bit short")
    buf = BytesIO()
    if channels == 2:
        stereo = array("h", [0]) * (2 * len(pcm))
        stereo[::2] = pcm
        stereo[1::2] = array("h", (-s for s in pcm))
        pcm = stereo
    with wave.open(buf, "wb") as out:
        out.setparams((channels, 2, rate, 0, "NONE", ""))
        out.writeframes(pcm.tobytes())
    return buf.getvalue()


def probe(path, programs, rate, pcm, channels):
    original = encode(rate, pcm, channels)
    moved = encode(rate, pcm[8001:] + pcm[:8001], channels)
    path.write_bytes(original)
    reports = []
    for program in programs:
        args = [program, "--loop-key"]
        raw = subprocess.check_output([*args, path])
        for data in (original, moved):
            if subprocess.check_output([*args, "-"], input=data) != raw:
                raise ValueError("file, pipe or cut mismatch")
        reports.append(json.loads(raw))
    a, b = reports
    old, new = a["key"], b["key"]
    if any(a[k] != b[k] for k in ("chroma", "chroma_labels")) or (
            (old and old.split()[0]) != (new and new.split()[0])):
        raise ValueError("chroma, tonic or availability changed")
    if old == new:
        if a != b:
            raise ValueError("result changed for unchanged key")
    elif not (old.endswith(" minor") and new.endswith(" major") and
              b["key_confidence"] <= a["key_confidence"]):
        raise ValueError("unexpected change of mode or confidence")
    return old, new


def run(work, lock):
    programs = []
    for tree in archives(work, lock).values():
        target = tree / "target"
        out = subprocess.check_output(["cargo", "build", "--release", "--bin", "sonorill",
                                       "--frozen", "--message-format=json", "--target-dir", target],
                                      cwd=tree, text=True)
        program, = [Path(r["executable"]) for r in map(json.loads, out.splitlines()) if r.get("executable")]
        if program.resolve().parent != (target / "release").resolve():
            raise ValueError("unexpected CLI")
        programs.append(program)
    results = {}
    for rate in (11025, 44100, 48000):
        counts = Counter()
        misses = {}
        for tonic, key in enumerate(NOTES):
            for third, mode in ((4, "major"), (3, "minor")):
                pcm = samples(rate, tonic, third)
                pair = [probe(work / "probe.wav", programs, rate, pcm, c) for c in (1, 2)]
                if pair[0] != pair[1]:
                    raise ValueError("inverted stereo changed the key")
                target = key + " " + mode
                for k, actual in zip(("baseline", "candidate"), pair[0], strict=True):
                    counts[k + "/" + mode] += target == actual
                if pair[0][1] != target:
                    misses[target] = pair[0]
        results[rate] = dict(correct=counts, misses=misses)
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", required=True)
    with TemporaryDirectory() as temp:
        print(json.dumps(run(Path(temp), parser.parse_args().lock), indent=2))
