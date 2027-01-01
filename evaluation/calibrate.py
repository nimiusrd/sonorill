"""Replay the loop-only calibration with rustc, rustfmt and the Python stdlib.

Search never reads installed weights, external fixtures, manifests or audio.
Only the separate post-lock measurement commands support a git baseline.
"""
import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from margin_lock import selected_edits
from mode_patch import edits
from seventh_lock import selected_edits as seventh_edits


ROOT = Path(__file__).resolve().parents[1]
MODULES = ROOT / "evaluation" / "calibration"
PARENT = "f88faca8e53f88913afc647daf782034ba3e3c21"
PARAMS = Path("tonality/tuning.rs")


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise ValueError("Unexpected estimator source. Replay on the documented revision.")
    return text.replace(old, new)


def before_seventh(source):
    """Restore the #9 estimator before replaying an earlier comparison."""
    if "mod rescore;" in source:
        for before, after in reversed(seventh_edits()):
            source = replace_once(source, after, before)
    return source


def historical_loop(source):
    """Undo post-v2 decisions when replaying the original searches."""
    source = before_seventh(source)
    if "audio.triad_support(" in source:
        for before, after in reversed(selected_edits()):
            source = replace_once(source, after, before)
    if "mod triads;" in source:
        for before, after in reversed(edits("final")):
            source = replace_once(source, after, before)
    return source


def instrument(source):
    """Use a trial vector in place of constants in a private build only."""
    source = historical_loop(source).split("#[cfg(test)]", 1)[0]
    source = replace_once(source, "mod tuning;", "pub(crate) mod trial;")
    source = re.sub(r"tuning::([A-Z_]+)", lambda m: "trial::params()." + m[1].lower(), source)
    for name in ("pub(crate) struct ChromaAccumulator", "struct PartialChords"):
        source = replace_once(source, name, "#[derive(Clone)]\n" + name)
    entry = "fn add_window(&mut self, power: &[f64], bin_hz: f64, dense: bool) -> [f64; 12] {"
    source = replace_once(
        source, entry, entry + "\nif trial::capture(power, bin_hz, dense) { return [0.;12]; }"
    )
    start = "let total: f64 = self.weights.iter().sum();"
    return replace_once(source, start, "trial::reference(reference_power);\n" + start)


def stage(dst, action, baseline, *, driver=None):
    search = action in ("audit", "search")
    if baseline and search:
        raise ValueError("No git input is allowed for calibration")
    if baseline:
        command = ["git", "-C", str(ROOT)]
        files = subprocess.check_output(
            [*command, "ls-tree", "-r", "--name-only", PARENT, "src"], text=True
        )
        for name in files.splitlines():
            if name.endswith(".rs") and name != "src/main.rs":
                target = dst / Path(name).relative_to("src")
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(subprocess.check_output([*command, "show", f"{PARENT}:{name}"]))
    else:
        for path in (ROOT / "src").rglob("*.rs"):
            name = path.relative_to(ROOT / "src")
            if name == Path("main.rs") or (search and name in (
                    PARAMS, Path("tonality/triads.rs"), Path("tonality/rescore.rs"))):
                continue
            target = dst / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
    shutil.copyfile(MODULES / "corpus.rs", dst / "corpus.rs")
    if search:
        src = dst / "tonality.rs"
        src.write_text(instrument(src.read_text(encoding="utf-8")), encoding="utf-8")
        (dst / "tonality").mkdir(exist_ok=True)
        shutil.copyfile(MODULES / "trial.rs", dst / "tonality" / "trial.rs")
        shutil.copyfile(MODULES / "space.rs", dst / "space.rs")
        main = """
mod space;
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("audit") => corpus::audit(),
        Some("search") => tonality::trial::search(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => unreachable!(),
    }
}
"""
    else:
        shutil.copyfile(MODULES / "measure.rs", dst / "measure.rs")
        main = """
mod measure;
fn main() { measure::run(&std::env::args().nth(1).unwrap()); }
"""
    with (dst / "lib.rs").open("a", encoding="utf-8") as file:
        file.write("\nmod corpus;\n" + (main if driver is None else driver))


def run(action, jobs=1, baseline=False):
    with tempfile.TemporaryDirectory(prefix="sonorill-calibration-") as tmp:
        root = Path(tmp)
        stage(root, action, baseline)
        binary = root / "exercise.exe"
        subprocess.run(
            ["rustc", "--edition=2024", "--crate-name", "sonorill", "-O", "-A", "dead_code",
             "-F", "unsafe_code", "lib.rs", "-o", binary],
            cwd=root, check=True,
        )
        command = [binary, action, str(jobs)]
        if action != "search":
            subprocess.run(command, cwd=root, check=True)
            return
        proposal = subprocess.check_output(command, cwd=root)
        formatted = subprocess.check_output(
            ["rustfmt", "--edition", "2024", "--emit", "stdout"], input=proposal, cwd=root
        )
        sys.stdout.buffer.write(formatted.replace(b"\r\n", b"\n"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["audit", "search", "report", "recordings"])
    parser.add_argument("--jobs", type=int, default=4, choices=range(1, 33))
    parser.add_argument("--baseline", action="store_true", help="measure the fixed pre-change ref")
    args = parser.parse_args()
    if args.baseline and args.action in ("audit", "search"):
        parser.error("--baseline is only for report and recordings")
    run(args.action, args.jobs, args.baseline)


if __name__ == "__main__":
    main()
