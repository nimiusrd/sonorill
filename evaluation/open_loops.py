"""Verify local CC0 kits and compare two --loop-key builds. See open-loops.md."""

import argparse
from collections import defaultdict
from hashlib import sha256
from itertools import islice
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory
import wave
from zipfile import ZipFile

from loop_sources import MICROLAG, PULSE
from modes import NOTES, labeled_files, transpose
from phase import cycle_report, rotations
from versions import pcm_digest


PULSE_KEYS = {96: "C minor", 120: "A minor", 140: "D minor"}


def member(archive, name, limit):
    matches = [item for item in archive.infolist() if item.filename == name]
    if len(matches) != 1 or matches[0].file_size > limit:
        raise ValueError(f"missing, duplicate or oversized member {name}")
    return archive.read(matches[0])


def pulse_parts(path, checksums):
    kit = path.stem
    bpm = int(kit.rsplit("-", 1)[1])
    key = PULSE_KEYS[bpm]
    with ZipFile(path) as archive:
        manifest = json.loads(member(archive, "manifest.json", 65536))
        required = {
            "format_version": 1, "kit_id": kit, "bpm": bpm, "bars": 4, "key": key,
            "review_basis": "original_synthesis", "license": "CC0-1.0",
        }
        if any(manifest.get(k) != v for k, v in required.items()):
            raise ValueError(f"unexpected Pulse metadata for {kit}")
        if b"CC0-1.0" not in member(archive, "LICENSE.txt", 65536).splitlines():
            raise ValueError(f"check the license of {kit}")
        for role, digest in zip(("chords", "bass"), checksums, strict=True):
            parts = [item for item in manifest["parts"] if item["role"] == role]
            name = f"{role}.wav"
            if len(parts) != 1 or parts[0]["file"] != name or parts[0]["sha256"] != digest:
                raise ValueError(f"unexpected {role} in {kit}")
            reference = key if role == "chords" else key.split()[0]
            yield f"pulse-{role}", f"{kit}-{name}", reference, digest, member(archive, name, 2**20)


def sources(root):
    for kit, checksums in PULSE.items():
        yield from pulse_parts(root / "pulse" / f"{kit}.zip", checksums)
    for name, (group, reference, digest) in MICROLAG.items():
        path = root / "microlag" / name
        if path.stat().st_size > 4 * 2**20:
            raise ValueError(f"oversized WAV {name}")
        yield group, name, reference, digest, path.read_bytes()


def prepare(items, directory):
    """Use a fresh staging directory. Verify every group before publishing any TSV."""
    seen = set()
    rows = defaultdict(list)
    for group, name, reference, digest, data in items:
        if sha256(data).hexdigest() != digest:
            raise ValueError(f"WAV checksum mismatch for {name}")
        dest = directory / group / name
        dest.parent.mkdir(exist_ok=True)
        with dest.open("xb") as output:
            output.write(data)
        fingerprint = pcm_digest(dest)
        if fingerprint in seen:
            raise ValueError(f"duplicate PCM at {name}")
        seen.add(fingerprint)
        rows[group].append(f"{reference}\t{name}\n")
    manifests = {}
    for group, lines in rows.items():
        tonic_only = group not in ("pulse-chords", "microlag-keys")
        label = "tonic" if tonic_only else "key"
        path = directory / group / f"{label}s.tsv"
        path.write_text(f"{label}\twav\n" + "".join(lines), encoding="utf-8", newline="\n")
        # Check label spelling and path resolution with the standalone phase.py reader.
        list(labeled_files(path, tonic_only=tonic_only))
        manifests[group] = path, tonic_only
    return manifests


def counts(pairs, tonic_only):
    """Include abstentions in the denominator even when both predictions are absent."""
    result = {"n": len(pairs), "unknown": 0, "tonic": 0}
    if not tonic_only:
        result["key"] = 0
    for ref, key in pairs:
        if key is None:
            result["unknown"] += 1
        else:
            result["tonic"] += key.split()[0] == ref.split()[0]
            if not tonic_only:
                result["key"] += key == ref
    return result


def shifted_match(original, shifted, steps, tonic_only):
    if original is None or shifted is None:
        return False
    tonic, mode = original.split()
    expected = NOTES[(NOTES.index(tonic) + steps) % len(NOTES)]
    return shifted.split()[0] == expected if tonic_only else shifted == f"{expected} {mode}"


def reports(path, reference, short, builds):
    # cycle_report fails on any difference in the full JSON, even for an unknown key.
    with wave.open(str(path), "rb") as source:
        clips = list(rotations(source, 3))
        if short:
            clips.extend(islice(rotations(source, 8), 1, None))
        halves = list(rotations(source, 2))
    for steps in (0, -2, 2):
        batch = ([(reference, clip) for clip in clips] if steps == 0 else
                 [transpose(clip, reference, steps) for clip in halves])
        for version, cli in builds.items():
            yield version, steps, batch[0][0], cycle_report(batch, cli), len(batch) - 1


def compare(path, reference, short, builds):
    for version, steps, ref, report, seams in reports(path, reference, short, builds):
        yield version, steps, ref, report["key"], seams


def evaluate(manifests, builds):
    result = {}
    for group, (path, tonic_only) in manifests.items():
        records = defaultdict(list)
        for (_, ref), wav in labeled_files(path, tonic_only=tonic_only):
            with wave.open(str(wav), "rb") as stream:
                short = stream.getnframes() < 8 * stream.getframerate()
            length = "under_8s" if short else "at_least_8s"
            for version, steps, reference, key, seams in compare(wav, ref, short, builds):
                for bucket in ("all", length):
                    records[bucket, version, steps].append((reference, key, seams))
        groups = result[group] = {}
        for (bucket, version, steps), rows in records.items():
            stats = counts([(ref, key) for ref, key, _ in rows], tonic_only)
            stats["identical_seams"] = sum(n for _, _, n in rows)
            if steps:
                original = records[bucket, version, 0]
                stats["stable"] = sum(
                    shifted_match(a, b, steps, tonic_only)
                    for (_, a, _), (_, b, _) in zip(original, rows, strict=True)
                )
            groups.setdefault(bucket, {}).setdefault(version, {})[steps] = stats
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, help="directory with pulse/ and microlag/")
    parser.add_argument("--export", type=Path, help="new external directory for WAV and TSV files")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--current", type=Path)
    args = parser.parse_args()
    if bool(args.baseline) != bool(args.current) or not (args.export or args.current):
        parser.error("provide --export and/or both --baseline and --current")
    repo = Path(__file__).resolve().parents[1]
    if args.export and args.export.resolve().is_relative_to(repo):
        parser.error("keep audio and annotations outside the checkout")
    with TemporaryDirectory() as temp:
        manifests = prepare(sources(args.input), Path(temp))
        if args.export:
            shutil.copytree(temp, args.export)
        if args.current:
            builds = {"baseline": args.baseline, "current": args.current}
            print(json.dumps(evaluate(manifests, builds), indent=2))


if __name__ == "__main__":
    main()
