"""Three preregistered alternatives for temporary #8 builds. No fitted weights."""

CANDIDATES = ("triad", "color", "refund")

# Keep the existing flip (including its confidence) if it already won.
# Otherwise compare two independent challenges to the very same lead.
DECISION = """        // The two votes compete against the original gap. Never add
        // the simultaneous triad to the sixth it already discounted.
        let advantage = if cycle && advantage < 0.01 {
            audio.triad_support(chroma, root, rival) - gap
        } else {
            advantage
        };
"""

METHOD = """
    // A brief third may lose to a longer color tone even before the
    // final vote. Only reconsider the mode at the selected loop tonic.
    fn triad_support(self, chroma: &[f64; 12], root: usize, rival: Mode) -> f64 {
        let c = |n: usize| chroma[(root + n) % 12];
        let contrast = self.signal.triads.strength(root);
        let (vote, third, other) = match rival {
            Mode::Major => (contrast, c(4), c(3)),
            Mode::Minor => (-contrast, c(3), c(4)),
        };
        if third <= other || third + other >= tuning::THIRD_FLOOR {
            return 0.0;
        }
        // Require the stronger peak to exceed three times the competing
        // peak plus the floor. Fade out when both thirds are present.
        let clear = (2.0 * vote - 1.0).max(0.0);
        let unmixed = (1.0 - other / tuning::MIXED_FLOOR).max(0.0);
CAP
    }
"""

CAPS = {
    "triad": "        tuning::MODE_LIMIT * clear * unmixed",
    "color": """        let color = match rival {
            Mode::Major => c(8) + c(10),
            Mode::Minor => c(9) + c(11),
        };
        tuning::MODE_LIMIT * clear * unmixed * (color / tuning::COLOR_FLOOR).min(1.0)""",
    "refund": """        if rival != Mode::Major {
            return 0.0;
        }
        let missing = (1.0 - (third + other) / tuning::THIRD_FLOOR).max(0.0);
        let seventh = (c(10) / tuning::SEVENTH_FLOOR).min(1.0);
        let paid = (tuning::SEVENTH_GAIN * c(0)).min(tuning::SEVENTH_LIMIT) * missing * seventh;
        2.0 * paid * clear * unmixed""",
}


def edits(name):
    method = "}\n\nconst MIN_PEAK_SHARE:"
    branch = "        if advantage >= 0.01 {"
    return [(method, METHOD.replace("CAP", CAPS[name]) + method), (branch, DECISION + branch)]
