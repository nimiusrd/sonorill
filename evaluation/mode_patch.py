"""Reversible source changes for temporary builds. No tuning data."""


def edits(name):
    replacements = [
        ("mod tuning;", "mod triads;\nmod tuning;"),
        ("    partial: PartialChords,", "    partial: PartialChords,\n    triads: triads::Triads,"),
        ("        self.partial.add(folded, level * level);", """        if self.profile == KeyProfile::Loop {
            self.triads.add(&folded, level * level);
        }
        self.partial.add(folded, level * level);"""),
        ("        self.partial.pitched = mix(self.partial.pitched, dense.partial.pitched);",
         """        self.partial.pitched = mix(self.partial.pitched, dense.partial.pitched);
        if self.profile == KeyProfile::Loop {
            self.triads.blend(&dense.triads, weight);
        }"""),
    ]
    if name in ("early", "both"):
        replacements.append(("            major[i] -= parallel;", """            // A brief major triad can coexist with a flat seventh.
            let parallel = parallel * (1.0 - self.triads.strength(i).max(0.0));
            major[i] -= parallel;"""))
    if name in ("final", "both"):
        marker = "        let flat = c(8) + c(10);"
        line = "        let sixth = (c(9) - flat).max(0.0) - (c(8) - c(9) - c(11)).max(0.0);"
        replacements.append((marker + "\n" + line, marker + "\n" + line + """
        // A borrowed sixth can outlast a clearly sounded third. Discount
        // only the sixth that contradicts a triad on the selected tonic.
        let triad = signal.triads.strength(root);
        let sixth = if sixth * triad < 0.0 {
            sixth * (1.0 - triad.abs())
        } else {
            sixth
        };"""))
    return replacements
