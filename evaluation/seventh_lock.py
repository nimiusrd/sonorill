"""Frozen training choice for #10. See seventh-lock.md."""
from seventh_patch import edits

PLAN = "4be060417f71fa764565925c616daeb5b584f694"
SELECTED = "span"
SOURCES = {
    "src/tonality.rs": "dc0126a79ca696ad41ea8098b10c8bd298af31222387a3c877ac558f52f1de86",
    "src/tonality/rescore.rs": "8c0a9e0800d2a0aeedc3230d2d92cbd5a70bb9e9c5f506a38e2389a7cd8b4f8d",
}


def selected_edits():
    return edits(SELECTED)
