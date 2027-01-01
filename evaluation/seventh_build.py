"""Render one issue #10 split at a time. The symbolic audit does not render PCM."""
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from calibrate import MODULES, ROOT, replace_once
from margin_build import symbols as prior_symbols
from mode_build import library, runner
from mode_pairs import compare

BASE = "a60133ad1b199fcfc1546586e7c01adeeac48fda"
SIZE = 48_000


def stage(work, reserved):
    corpus = (MODULES / "corpus.rs").read_text(encoding="utf-8")
    corpus, n = re.subn(r'"[0-6]{8}"', '""', corpus)
    if n != 40:
        raise ValueError("unexpected legacy cells")
    corpus += '\n#[path = "seventh_corpus.rs"] pub mod seventh_corpus;\n'
    (work / "corpus.rs").write_text(corpus, encoding="utf-8")
    fresh = (MODULES / "seventh_corpus.rs").read_text(encoding="utf-8")
    if reserved is not None:
        indices = iter(range(36))
        fresh, n = re.subn(r'"[0-6]{19}"',
                           lambda m: m[0] if next(indices) % 2 == reserved else '""', fresh)
        if n != 36:
            raise ValueError("unexpected issue #10 cells")
    (work / "seventh_corpus.rs").write_text(fresh, encoding="utf-8")


def driver(reserved):
    code = (MODULES / "mode_pairs.rs").read_text(encoding="utf-8")
    code = replace_once(code, "corpus::mode_corpus", "corpus::seventh_corpus")
    code = replace_once(code, "cfg!(replication)", "true" if reserved else "false")
    site = "let (rate, pcm) = x.render();"
    code = replace_once(code, site, site + " x.verify_pair(rate, &pcm);")
    return replace_once(code, "14496", str(SIZE))


def measure(work, libraries, jobs, *, reserved):
    stage(work, reserved)
    return compare(work, libraries, jobs, driver(reserved), SIZE)


def symbols():
    with TemporaryDirectory(prefix="sonorill-cells-") as tmp:
        work = Path(tmp)
        stage(work, None)
        code = """
use plain::{Key, Mode, PITCH_CLASSES};
mod corpus;
fn main() { corpus::seventh_corpus::audit(); }
"""
        test = runner(work, code, {"plain": library(work, ROOT, "plain")}, "symbols")
        subprocess.run([test], check=True)


if __name__ == "__main__":
    prior_symbols()
    symbols()
