"""Source for the preregistered comparisons, generated only in temporary trees."""

# Each build contains exactly one implementation. An absent factor is unchanged.
PROFILES = ("sixths", "shared")
VOTES = ("peak", "span", "either")
CANDIDATES = (*PROFILES, *VOTES, *(f"{a}_{b}" for a in PROFILES for b in VOTES))
MODULE = "src/tonality/rescore.rs"

PENALTY = """            let thirds = chroma[(i + 3) % 12] + chroma[(i + 4) % 12];
            let missing = (1.0 - thirds / tuning::THIRD_FLOOR).max(0.0);
            let seventh = (chroma[(i + 10) % 12] / tuning::SEVENTH_FLOOR).min(1.0);
            let parallel =
                (tuning::SEVENTH_GAIN * chroma[i]).min(tuning::SEVENTH_LIMIT) * missing * seventh;"""

SHARED = """//! A second major/minor comparison at the chosen loop tonic.
use super::{Evidence, MIN_PEAK_SHARE, centered, tuning};

// One application to each mode. The original competition between
// tonics and the later comparison must use the same amount.
pub(super) fn penalty(chroma: &[f64; 12], root: usize) -> f64 {
    let thirds = chroma[(root + 3) % 12] + chroma[(root + 4) % 12];
    let missing = (1.0 - thirds / tuning::THIRD_FLOOR).max(0.0);
    let seventh = (chroma[(root + 10) % 12] / tuning::SEVENTH_FLOOR).min(1.0);
    (tuning::SEVENTH_GAIN * chroma[root]).min(tuning::SEVENTH_LIMIT) * missing * seventh
}
"""

SPAN = """
// The largest share sustained across two consecutive windows, after
// overtone suppression. Track each pitch independently of the chord.
#[derive(Default)]
pub(super) struct Sustained {
    previous: [f64; 12],
    pair: [f64; 12],
    level: f64,
}

impl Sustained {
    pub(super) fn add(&mut self, folded: &[f64; 12], weight: f64) {
        self.level = self.level.max(weight);
        for (i, &power) in folded.iter().enumerate() {
            let current = weight * (power - MIN_PEAK_SHARE).max(0.0);
            self.pair[i] = self.pair[i].max(self.previous[i].min(current));
            self.previous[i] = current;
        }
    }

    pub(super) fn blend(&mut self, dense: &Self, weight: f64) {
        // As with triads, extra phases do not multiply a maximum.
        let mix = |a, b| (1.0 - weight) * a + weight * b;
        for (a, b) in self.pair.iter_mut().zip(dense.pair) {
            *a = mix(*a, b);
        }
        self.level = mix(self.level, dense.level);
    }

    pub(super) fn contrast(&self, root: usize) -> f64 {
        if self.level == 0.0 {
            return 0.0;
        }
        let major = self.pair[(root + 4) % 12];
        let minor = self.pair[(root + 3) % 12];
        (major - minor) / (major + minor + MIN_PEAK_SHARE * self.level)
    }
}
"""

PROFILE = """
// Replace only the correlation component. Recenter and renormalize
// each template after editing. Relative-key votes stay in the gap.
fn shift(values: &[f64; 12], norm: f64, root: usize) -> f64 {
    let fit = |profile: &[f64; 12]| {
        let (template, length) = centered(profile);
        template
            .iter()
            .enumerate()
            .map(|(i, weight)| weight * values[(root + i) % 12])
            .sum::<f64>()
            / (norm * length)
    };
    let mut major = tuning::LOOP_MAJOR;
    let mut minor = tuning::LOOP_MINOR;
    let original = fit(&major) - fit(&minor);
EDIT
    fit(&major) - fit(&minor) - original
}
"""

ADJUST = {
    "sixths": """    for i in [8, 9] {
        let mean = (major[i] + minor[i]) * 0.5;
        major[i] = (major[i] + mean) * 0.5;
        minor[i] = (minor[i] + mean) * 0.5;
    }""",
    "shared": """    for i in 0..12 {
        if i != 3 && i != 4 {
            let mean = (major[i] + minor[i]) * 0.5;
            major[i] = mean;
            minor[i] = mean;
        }
    }""",
}

STRENGTH = {
    "peak": "audio.signal.triads.strength(root)",
    "span": "audio.signal.sustained.contrast(root)",
    "either": """audio
        .signal
        .triads
        .strength(root)
        .max(audio.signal.sustained.contrast(root))""",
}

CHALLENGE = """
pub(super) fn major_margin(
    audio: Evidence<'_>,
    chroma: &[f64; 12],
    root: usize,
    gap: f64,
    values: &[f64; 12],
    norm: f64,
) -> f64 {
    let c = |i: usize| chroma[(root + i) % 12];
    // Require a sparse major third with little competing minor third
    // and support for the tonic, fifth and a flat sixth or seventh.
    if c(4) <= 3.0 * c(3)
        || c(3) >= tuning::MIXED_FLOOR
        || c(3) + c(4) >= tuning::THIRD_FLOOR
        || c(0).min(c(7)) <= MIN_PEAK_SHARE
        || c(8) + c(10) < tuning::SEVENTH_FLOOR
    {
        return -gap;
    }
    let contrast = STRENGTH;
    if contrast <= 0.5 {
        return -gap;
    }
VOTE
    -gapSHIFTREFUND
}
"""

VOTE = """    // A flat seventh costs major twice the penalty. Attenuate that
    // difference continuously between contrast 1/2 and 3/4.
    let clear = (4.0 * contrast - 2.0).min(1.0);
    let reduction = clear * (1.0 - c(3) / tuning::MIXED_FLOOR);"""

BRANCH = """        // A new comparison replaces the original gap. Never add either
        // of the earlier challenges or undo an accepted reversal.
        let advantage = if cycle && rival == Mode::Major && advantage < 0.01 {
            rescore::major_margin(audio, chroma, root, gap, &values, norm)
        } else {
            advantage
        };
"""


def factors(name):
    if name not in CANDIDATES:
        raise ValueError("unknown candidate")
    tokens = name.split("_")
    return (next((k for k in PROFILES if k in tokens), None),
            next((k for k in VOTES if k in tokens), None))


def module(name):
    profile, vote = factors(name)
    code = SHARED
    if vote in ("span", "either"):
        code += SPAN
    if profile:
        code += PROFILE.replace("EDIT", ADJUST[profile])
    else:
        code = code.replace(", centered,", ",")
    body = CHALLENGE.replace("STRENGTH", STRENGTH[vote or "peak"])
    if not profile:
        body = ("\npub(super) fn major_margin(audio: Evidence<'_>, chroma: &[f64; 12], "
                "root: usize, gap: f64) -> f64 {" + body.split(" -> f64 {", 1)[1])
    body = body.replace("VOTE\n", VOTE + "\n" if vote else "")
    body = body.replace("SHIFT", " + shift(values, norm, root)" if profile else "")
    return code + body.replace("REFUND", " + 2.0 * penalty(chroma, root) * reduction" if vote else "")


def sustained_edits():
    return [
        ("    triads: triads::Triads,", "    triads: triads::Triads,\n    sustained: rescore::Sustained,"),
        ("            return [0.0; 12];\n        }\n        // Ignore diffuse",
         """            // Silence interrupts a run, including in the dense pass.
            if self.profile == KeyProfile::Loop {
                self.sustained.add(&[0.0; 12], 0.0);
            }
            return [0.0; 12];
        }
        // Ignore diffuse"""),
        ("            self.triads.add(&folded, level * level);",
         """            self.triads.add(&folded, level * level);
            self.sustained.add(&folded, level * level);"""),
        ("            self.triads.blend(&dense.triads, weight);",
         """            self.triads.blend(&dense.triads, weight);
            self.sustained.blend(&dense.sustained, weight);"""),
    ]


def edits(name):
    profile, vote = factors(name)
    branch = BRANCH if profile else BRANCH.replace(", &values, norm", "")
    site = "        if advantage >= 0.01 {"
    changes = [("mod triads;", "mod rescore;\nmod triads;"),
               (PENALTY, "            let parallel = rescore::penalty(chroma, i);"),
               (site, branch + site)]
    if vote in ("span", "either"):
        changes.extend(sustained_edits())
    return changes
