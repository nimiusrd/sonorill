"""No audio or historical scores are needed to test the decision rules."""
import unittest

from regression_v2 import Pair, alerts, cohort, groups, summarize


class RegressionTest(unittest.TestCase):
    def test_transitions_respect_the_available_label(self):
        rows = [
            Pair("pedal-1", True, "C", None, "C minor"),
            Pair("pedal-1", True, "C", None, "D major"),
            Pair("parallel-1", False, "C major", None, "C minor"),
            Pair("relative-1", True, "C major", None, "A minor"),
            Pair("relative-1", True, "A minor", "C major", "A minor"),
            Pair("parallel-2", False, "D minor", "D minor", None),
            Pair("parallel-3", False, "D minor", None, None),
        ]
        s = summarize(rows)
        self.assertEqual(s["n"], 7)
        self.assertEqual(s["labelled"], 5)
        self.assertEqual(s["baseline"]["relative"], 1)
        self.assertEqual(s["candidate"], dict(tonic=3, key=1, unknown=2, relative=1, parallel=1))
        self.assertEqual((s["resolved_correct"], s["resolved_wrong"], s["new_unknown"]), (1, 3, 1))
        table = groups(rows)
        self.assertEqual(table["pedal/short"], table["tonic-only"])
        self.assertEqual(table["family/parallel-1/long"]["candidate"]["parallel"], 1)
        self.assertEqual(table["minor/long"]["n"], 2)
        with self.assertRaises(ValueError):
            cohort("v2", rows, [])

    def test_separate_denominators_and_both_stopping_boundaries(self):
        rows = [Pair("a", True, "C major", "C major", None)] * 3
        unchanged = Pair("a", True, "C major", "C major", "C major")
        rows.extend([unchanged] * 27)
        rows.append(Pair("b", False, "C", None, "C minor"))
        self.assertEqual(list(alerts("set", groups(rows))), [
            "set/all key", "set/all/short tonic", "set/all/short key", "set/all/short unknown"
        ])
        rows.append(unchanged)
        self.assertEqual(list(alerts("set", groups(rows))), [])
        self.assertEqual(list(alerts("set", groups(rows[:2]))), [])
