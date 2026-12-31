"""Optional post-lock tracing of abstentions and mode flips. No weights are varied."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from calibrate import MODULES, replace_once
from calibrate_v2 import add_holdout
from regression_v2 import archive

# Observe the early exits and mode before the final parallel-key vote.
# Only transform throwaway sources. Rust returns the key in the usual way.
DRIVER = r"""
mod corpus;
fn main() {
    use corpus::holdout_v2 as fresh;
    for (group, cases) in [("v1",corpus::cases(true)), ("v2",fresh::cases())] {
        for case in cases {
            let pedal = case.mode.is_none() && case.short;
            let parallel = group=="v2" && (12..16).contains(&case.family);
            if !pedal && !parallel {continue;}
            let (rate, pcm) = if group=="v1" {case.render()} else {fresh::render(case)};
            let label = case.mode.map_or("pedal", |m| if m == Mode::Major {"major"} else {"minor"});
            print!("{group}/{label}\t");
            let key = Tonality::from_loop(rate,1,&pcm).unwrap().key;
            match key {
                None => println!("unknown"),
                Some(k) if k.tonic == PITCH_CLASSES[case.tonic] => println!("{:?}",k.mode),
                Some(_) => println!("wrong-tonic"),
            }
        }
    }
}
"""


def trace(tree):
    src = tree / "src"
    shutil.copyfile(MODULES / "corpus.rs", src / "corpus.rs")
    add_holdout(src)
    with (src / "lib.rs").open("a", encoding="utf-8") as file:
        file.write(DRIVER)
    path = src / "tonality.rs"
    code = path.read_text(encoding="utf-8")
    for needle, observation in [
        ("if spread < 0.08 || prominent < 3 {",
         r'print!("{}\t", if spread < 0.08 {"spread"} else {"count"});'),
        ("if norm == 0.0 {", 'print!("norm\\t");'),
        ("if best < 0.5 || margin < 0.01 {",
         r'print!("{}\t", if winner.is_none() {"no-triad"} else if best < 0.5 {"fit"} else {"gap"});'),
        ("let (root, mut mode) = winner?;", r'print!("{mode:?}\t");'),
    ]:
        code = replace_once(code, needle, needle + observation)
    path.write_text(code, encoding="utf-8")
    runner = tree / "trace.exe"
    subprocess.run(["rustc", "--edition=2024", "--crate-name", "sonorill", "-O",
                    "-A", "dead_code", "-F", "unsafe_code", src / "lib.rs", "-o", runner], check=True)
    counts = defaultdict(Counter)
    for line in subprocess.check_output([runner], text=True).splitlines():
        group, stage, mode = line.split("\t")
        counts[group][stage + "->" + mode] += 1
    expected = {"v1/pedal": 48, "v2/pedal": 192, "v2/major": 192, "v2/minor": 192}
    if {key: row.total() for key, row in counts.items()} != expected:
        raise ValueError("unexpected diagnostic groups")
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-trace-") as temp:
        trees, _ = archive(Path(temp), args.lock)
        print(json.dumps({v: trace(t) for v, t in trees.items()}, indent=2, sort_keys=True))
