"""Build the complete loop estimators independently. No coefficient substitution."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import re
import shutil
import subprocess
import tarfile

from calibrate import ROOT, MODULES
from calibrate_v2 import add_holdout

BASE = "9f02c31a9a452124cebed64a5ad3c74860aab78a"
ESTIMATOR = "src/tonality.rs"
RUSTC = ("rustc", "--edition=2024", "-O", "-F", "unsafe_code")


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args])


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def extract(dest, revision):
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("use a full commit SHA")
    if git("rev-parse", "--verify", revision + "^{commit}").decode().strip() != revision:
        raise ValueError("unexpected commit")
    dest.mkdir()
    with tarfile.open(fileobj=BytesIO(git("archive", revision))) as tree:
        if tree.pax_headers.get("comment") != revision:
            raise ValueError("wrong archive")
        tree.extractall(dest, filter="data")
    if (dest / ESTIMATOR).read_bytes() != git("show", f"{revision}:{ESTIMATOR}"):
        raise ValueError("wrong estimator")
    return dest


def library(work, tree, name):
    lib = work / f"lib{name}.rlib"
    subprocess.run([*RUSTC, "--crate-name=sonorill", "--crate-type=rlib", f"-Cmetadata={name}",
                    tree / "src/lib.rs", "-o", lib], check=True)
    return lib


def runner(work, code, libraries, name):
    driver = work / f"{name}.rs"
    driver.write_text(code, encoding="utf-8")
    binary = work / (name + ".exe")
    flags = [arg for key, lib in libraries.items() for arg in ("--extern", f"{key}={lib}")]
    subprocess.run([*RUSTC, "-A", "dead_code", *flags, driver, "-o", binary], check=True)
    return binary


def corpus(work, *, legacy=False, fresh=False):
    shutil.copyfile(MODULES / "corpus.rs", work / "corpus.rs")
    if legacy:
        add_holdout(work)
    if fresh:
        shutil.copyfile(MODULES / "mode_corpus.rs", work / "mode_corpus.rs")
        with (work / "corpus.rs").open("a", encoding="utf-8") as f:
            f.write('\n#[path = "mode_corpus.rs"] pub mod mode_corpus;\n')


def training_corpus(work):
    """Keep the renderer and scale math. Erase every reserved cell before compiling."""
    corpus(work, fresh=True)
    for filename, length, expected in (("corpus.rs", 8, 40), ("mode_corpus.rs", 13, 28)):
        path = work / filename
        cells = iter(range(expected))

        def mask(match):
            return '""' if length == 8 or next(cells) % 2 else match[0]

        code, n = re.subn(r'"[0-6]{' + str(length) + r'}"', mask, path.read_text(encoding="utf-8"))
        if n != expected:
            raise ValueError("unexpected exercise set")
        path.write_text(code, encoding="utf-8")


def audit():
    from tempfile import TemporaryDirectory
    with TemporaryDirectory(prefix="sonorill-symbols-") as path:
        work = Path(path)
        corpus(work, legacy=True, fresh=True)
        lib = library(work, ROOT, "plain")
        code = """
use plain::{Key, Mode, PITCH_CLASSES};
mod corpus;
fn main() {
    corpus::audit();
    corpus::holdout_v2::audit();
    corpus::mode_corpus::audit();
}
"""
        subprocess.run([runner(work, code, {"plain": lib}, "audit")], check=True)


if __name__ == "__main__":
    audit()
