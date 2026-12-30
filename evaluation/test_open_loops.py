"""The public loop benchmark must run offline with pinned inputs and disjoint labels."""

from collections import Counter
from hashlib import sha256
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import wave
from zipfile import ZipFile

from loop_sources import MICROLAG, PULSE
from open_loops import counts, evaluate, prepare, pulse_parts, shifted_match


def sample(frames):
    blob = io.BytesIO()
    with wave.open(blob, "wb") as stream:
        stream.setparams((1, 1, 100, 0, "NONE", ""))
        stream.writeframes(bytes(i % 256 for i in range(frames)))
    return blob.getvalue()


def item(group, reference, frames):
    data = sample(frames)
    return group, f"{frames}.wav", reference, sha256(data).hexdigest(), data


class OpenLoopTests(unittest.TestCase):
    def test_frozen_selection_keeps_all_tempos_and_modes_separate(self):
        families = Counter(name.rsplit("-", 1)[0] for name in PULSE)
        self.assertEqual(len(families), 8)
        self.assertEqual(set(PULSE), {f"{name}-{bpm}" for name in families for bpm in (96, 120, 140)})
        self.assertEqual(Counter(group for group, _, _ in MICROLAG.values()),
                         {"microlag-keys": 5, "microlag-modes": 5, "microlag-tonic": 1})
        keys = [ref for group, ref, _ in MICROLAG.values() if group == "microlag-keys"]
        self.assertEqual(Counter(ref.split()[1] for ref in keys), {"major": 2, "minor": 3})
        self.assertIn("C# minor", keys)
        hashes = [digest for pair in PULSE.values() for digest in pair]
        hashes.extend(digest for _, _, digest in MICROLAG.values())
        self.assertEqual(len(hashes), 59)
        self.assertEqual(len({bytes.fromhex(h) for h in hashes if len(h) == 64}), 59)

    def test_allowlist_checks_license_label_part_and_actual_bytes(self):
        chords, bass = sample(79), sample(80)
        pins = tuple(sha256(blob).hexdigest() for blob in (chords, bass))
        parts = [{"role": role, "file": role + ".wav", "sha256": digest}
                 for role, digest in zip(("chords", "bass"), pins, strict=True)]
        meta = {
            "format_version": 1, "kit_id": "kit-96", "bpm": 96, "key": "C minor",
            "bars": 4, "license": "CC0-1.0", "review_basis": "original_synthesis", "parts": parts,
        }
        with TemporaryDirectory() as temp:
            folder = Path(temp)
            archive = folder / "kit-96.zip"

            def write(license_text="CC0-1.0\n", **edits):
                with ZipFile(archive, "w") as z:
                    z.writestr("manifest.json", json.dumps(meta | edits))
                    z.writestr("LICENSE.txt", license_text)
                    z.writestr("chords.wav", chords)
                    z.writestr("bass.wav", bass)
                    z.writestr("extra.wav", b"ignore me")

            write()
            valid = list(pulse_parts(archive, pins))
            self.assertEqual([row[2] for row in valid], ["C minor", "C"])
            self.assertEqual([row[4] for row in valid], [chords, bass])
            self.assertEqual(list(folder.iterdir()), [archive])
            for edits in ({"key": "D minor"}, {"license": "unknown"}, {"license_text": "other"},
                          {"review_basis": "upload"}, {"parts": parts + parts}, {"parts": parts[1:]}):
                write(**edits)
                with self.assertRaises(ValueError):
                    list(pulse_parts(archive, pins))
            with self.assertRaisesRegex(ValueError, "checksum"):
                prepare([(*valid[0][:4], bass)], folder)

    def test_rejects_duplicate_pcm_across_roles_and_invalid_labels(self):
        with TemporaryDirectory() as temp:
            rows = [item("pulse-bass", "A", 50), item("pulse-chords", "A minor", 50)]
            with self.assertRaisesRegex(ValueError, "duplicate PCM"):
                prepare(rows, Path(temp))
            with self.assertRaisesRegex(ValueError, "tonic"):
                prepare([item("microlag-modes", "F minor", 75)], Path(temp))

    def test_uses_actual_frame_boundary_and_pairs_versions_on_the_same_starts(self):
        with TemporaryDirectory() as temp:
            rows = [item("microlag-keys", "B minor", n) for n in (799, 800)]
            rows.append(item("microlag-tonic", "A", 790))
            tables = prepare(rows, Path(temp))
            calls = []

            def run(batch, cli):
                ref = batch[0][0]
                calls.append((cli, batch))
                return {"key": (ref if " " in ref else f"{ref} major") if cli == "new" else None}

            with patch("open_loops.cycle_report", side_effect=run):
                report = evaluate(tables, {"old": "old", "new": "new"})
            for left, right in zip(calls[::2], calls[1::2], strict=True):
                self.assertEqual((left[0], right[0]), ("old", "new"))
                self.assertEqual(left[1], right[1])
            keys = report["microlag-keys"]
            self.assertEqual(keys["under_8s"]["new"][0]["identical_seams"], 9)
            self.assertEqual(keys["at_least_8s"]["new"][0]["identical_seams"], 2)
            self.assertEqual(keys["all"]["old"][0]["unknown"], 2)
            self.assertEqual(keys["all"]["old"][-2]["stable"], 0)
            self.assertEqual(keys["all"]["new"][2]["key"], 2)
            self.assertEqual(keys["all"]["new"][2]["stable"], 2)
            tonic = report["microlag-tonic"]["all"]["new"][-2]
            self.assertEqual(tonic, {"n": 1, "unknown": 0, "tonic": 1, "stable": 1, "identical_seams": 1})

    def test_transposition_stability_is_separate_from_correctness(self):
        self.assertTrue(shifted_match("B major", "C# major", 2, False))
        self.assertFalse(shifted_match("B major", "C# minor", 2, False))
        self.assertTrue(shifted_match("C major", "A# minor", -2, True))
        self.assertFalse(shifted_match(None, None, -2, True))
        self.assertEqual(counts([("A minor", "B major"), ("A minor", "A major"), ("B major", None)], False),
                         {"n": 3, "tonic": 1, "key": 0, "unknown": 1})


if __name__ == "__main__":
    unittest.main()
