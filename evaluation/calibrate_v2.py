"""Constrained calibration. Only the structural audit knows both validation splits."""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

import calibrate

# v1 source identities on the v2 base. Neither file contains fitted coefficients.
BASE = "8bd46a9db8f19a1bf9a2302aca325ded793440d8"
GENERATOR = {
    "space.rs": "a3b8937cdb6357a2e67982feeb5f18a84f8bf7b8e5410be0c18799b5a7ff0b9d",
    "corpus.rs": "72d8432645694bdf098133b5a2e5922fd185f9017e841b523e296f9381e28050",
}
SEARCH = "tonality::trial::search(std::env::args().nth(1).unwrap().parse().unwrap());"
AUDIT = "corpus::audit(); corpus::holdout_v2::audit(); tonality::trial::audit_gates();"


def add_holdout(root):
    """Structural audit or post-lock measurements only."""
    shutil.copyfile(calibrate.MODULES / "holdout_v2.rs", root / "holdout_v2.rs")
    with (root / "corpus.rs").open("a", encoding="utf-8") as out:
        out.write('\n#[path = "holdout_v2.rs"] pub mod holdout_v2;\n')


def stage(root, *, audit=False):
    main = AUDIT if audit else SEARCH
    calibrate.stage(root, "search", False, driver="mod space;\nfn main() { " + main + " }\n")
    for name, expected in GENERATOR.items():
        source = (root / name).read_text(encoding="utf-8")
        if hashlib.sha256(source.encode()).hexdigest() != expected:
            raise ValueError(f"{name} differs from v1 on {BASE}")
    # Only add structural equality for the serial vs scheduled draw check.
    space = root / "space.rs"
    source = calibrate.replace_once(space.read_text(encoding="utf-8"), "Clone, Copy, Default",
                                    "Clone, Copy, Default, PartialEq")
    space.write_text(source, encoding="utf-8")
    shutil.copyfile(calibrate.MODULES / "contracts.rs", root / "tonality" / "contracts.rs")
    if audit:
        add_holdout(root)
    else:
        # Keep indices stable, erase the fourth cell of every quartet in the
        # staged module. Attempting to render a v1 holdout now fails digits().
        corpus = root / "corpus.rs"
        indices = iter(range(40))
        source, n = re.subn(
            r'"[0-6]{8}"', lambda m: '""' if next(indices) % 4 == 3 else m[0],
            corpus.read_text(encoding="utf-8"),
        )
        if n != 40:
            raise ValueError("unexpected v1 cells")
        corpus.write_text(source, encoding="utf-8")


def build(root):
    binary = root / "trial.exe"
    subprocess.run(
        ["rustc", "--edition=2024", "--crate-name", "sonorill", "--cfg", "calibration_v2",
         "-O", "-A", "dead_code", "-F", "unsafe_code", "lib.rs", "-o", binary],
        check=True, cwd=root,
    )
    return binary


def formatted(source):
    output = subprocess.check_output(
        ["rustfmt", "--edition", "2024", "--emit", "stdout"], input=source
    )
    return output.replace(b"\r\n", b"\n")


def run(action, jobs=1):
    if action not in ("audit", "search") or not 1 <= jobs <= 32:
        raise ValueError("expected audit or search with 1–32 workers")
    with tempfile.TemporaryDirectory(prefix="sonorill-v2-") as tmp:
        root = Path(tmp)
        stage(root, audit=action == "audit")
        binary = build(root)
        if action == "audit":
            subprocess.run([binary], cwd=root, check=True)
            return
        source = subprocess.check_output([binary, str(jobs)], cwd=root)
        source = source.replace(b"evaluation/loop-calibration.md", b"evaluation/loop-calibration-v2.md")
        result = formatted(source)
        print("sha256=" + hashlib.sha256(result).hexdigest(), file=sys.stderr)
        sys.stdout.buffer.write(result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("audit", "search"))
    parser.add_argument("--jobs", type=int, default=4, choices=range(1, 33))
    args = parser.parse_args()
    run(args.action, args.jobs)
