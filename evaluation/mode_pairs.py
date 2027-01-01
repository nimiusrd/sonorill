"""Shared-input runner for the two 13-pulse panels. Keep the paired raw rows."""
from hashlib import sha256
import subprocess

from calibrate import MODULES, replace_once
from mode_build import corpus, digest, runner, training_corpus
from regression_v2 import Pair


def paired(work, libs, jobs, *, reserved):
    if reserved:
        corpus(work, fresh=True)
    else:
        training_corpus(work)
    code = (MODULES / "mode_pairs.rs").read_text(encoding="utf-8")
    code = replace_once(code, "cfg!(replication)", "true" if reserved else "false")
    return compare(work, libs, jobs, code, 14496)


def compare(work, libs, jobs, code, size):
    if next(iter(libs)) != "baseline":
        raise ValueError("the first output must be the baseline")
    externs = {"baseline": libs["baseline"]}
    for name, lib in libs.items():
        if name != "baseline":
            externs["engine_" + name] = lib
    calls = "\n".join(f"compare_with!({k});" for k in list(externs)[1:])
    program = runner(work, replace_once(code, "// COMPARE", calls), externs, "compare")
    output = subprocess.check_output([program, str(jobs)], text=True)
    records = {}
    for line in output.splitlines():
        identity, target, *fields = line.split("\t")
        if identity in records or len(fields) != 2 * len(libs):
            raise ValueError("malformed comparison")
        results = {k: [key or None, int(bits)] for k, key, bits in
                   zip(libs, fields[::2], fields[1::2], strict=True)}
        records[identity] = {"target": target, **results}
    if len(records) != size:
        raise ValueError("incomplete comparison")
    return dict(binary=digest(program), output=sha256(output.encode()).hexdigest(), rows=records)


def pairs(records, name):
    for identity, row in records.items():
        family, _, _, length, _ = identity.split("/")
        yield Pair(family, length == "short", row["target"], row["baseline"][0], row[name][0])
