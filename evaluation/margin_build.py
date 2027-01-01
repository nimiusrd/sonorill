"""Stage only one #8 split for measurement. The audit renders no sound."""
import re
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from calibrate import MODULES, ROOT, replace_once
from mode_build import audit, library, runner
from mode_pairs import compare

BASE = "d88ecb1c8ddf4e4235d9983ef952204f30d45129"
SIZE = 13344


def stage_corpus(work, reserved):
    common = (MODULES / "corpus.rs").read_text(encoding="utf-8")
    common, count = re.subn(r'"[0-6]{8}"', '""', common)
    if count != 40:
        raise ValueError("unexpected v1 cells")
    common += '\n#[path = "margin_corpus.rs"] pub mod margin_corpus;\n'
    (work / "corpus.rs").write_text(common, encoding="utf-8")
    code = (MODULES / "margin_corpus.rs").read_text(encoding="utf-8")
    if reserved is not None:  # None is for symbolic audits only.
        indices = iter(range(36))
        code, count = re.subn(r'"[0-6]{17}"',
                              lambda m: m[0] if next(indices) % 2 == reserved else '""', code)
        if count != 36:
            raise ValueError("unexpected #8 cells")
    (work / "margin_corpus.rs").write_text(code, encoding="utf-8")


def driver(reserved):
    code = (MODULES / "mode_pairs.rs").read_text(encoding="utf-8")
    code = replace_once(code, "corpus::mode_corpus", "corpus::margin_corpus")
    code = replace_once(code, "cfg!(replication)", "true" if reserved else "false")
    return replace_once(code, "14496", str(SIZE))


def measure(work, libs, jobs, *, reserved):
    stage_corpus(work, reserved)
    return compare(work, libs, jobs, driver(reserved), SIZE)


def symbols():
    audit()
    with TemporaryDirectory(prefix="sonorill-cells-") as tmp:
        work = Path(tmp)
        stage_corpus(work, None)
        code = """
use plain::{Key, Mode, PITCH_CLASSES};
mod corpus;
fn main() { corpus::margin_corpus::audit(); }
"""
        binary = runner(work, code, {"plain": library(work, ROOT, "plain")}, "audit")
        subprocess.run([binary], check=True)


if __name__ == "__main__":
    symbols()
