"""Single training decision before replication. See margin-lock.md."""
from margin_patch import edits

PLAN = "20e4174b676a73f96713cfc2e86b1e81cdf3caaf"
SELECTED = "triad"
SOURCE = "04da77b04a651ab16151dedc725ddb3b38fb12986f7cb0352e2178173c8e131e"


def selected_edits():
    return edits(SELECTED)
