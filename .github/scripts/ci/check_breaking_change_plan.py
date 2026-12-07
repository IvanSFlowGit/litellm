#!/usr/bin/env python3
from __future__ import annotations

import json
import os
import pathlib
import re
import sys
from typing import Final

BREAKING_TITLE: Final = re.compile(r"^\s*\w+(?:\([^)]*\))?!:")
HTML_COMMENT: Final = re.compile(r"^[ \t]*<!--.*?-->", re.DOTALL | re.MULTILINE)
ONE_LINE_COMMENT: Final = re.compile(r"<!--[^\n]*?-->")
BREAKING_LINE: Final = re.compile(r"^[ \t]*(?:Breaking change|BREAKING CHANGE):[ \t]*\S", re.MULTILINE)
PLAN_LINE: Final = re.compile(r"^[ \t]*Compatibility plan:[ \t]*\S", re.MULTILINE)
BREAKING_ASK: Final = 'a line starting "Breaking change:", naming who is affected and what to change before upgrading'
PLAN_ASK: Final = (
    'a line starting "Compatibility plan:", naming the opt-out setting, the migration docs link or the reviewer'
)


def advice(title: str, body: str) -> str | None:
    if not BREAKING_TITLE.match(title):
        return None
    text: Final = ONE_LINE_COMMENT.sub("", HTML_COMMENT.sub("", body.replace("\r\n", "\n"))).replace("**", "")
    missing: Final = [
        ask for line, ask in ((BREAKING_LINE, BREAKING_ASK), (PLAN_LINE, PLAN_ASK)) if line.search(text) is None
    ]
    if not missing:
        return None
    return f"The title carries the breaking-change marker `!`, but the description is missing {' and '.join(missing)}. Put each on its own line."


def main(event_path: pathlib.Path, summary_path: str | None) -> int:
    pull_request: Final = json.loads(event_path.read_text(encoding="utf-8"))["pull_request"]
    message: Final = advice(str(pull_request.get("title") or ""), str(pull_request.get("body") or ""))
    if message is None:
        sys.stdout.write("No breaking-change marker, or both lines are present\n")
        return 0
    sys.stdout.write(f"::warning title=Breaking change needs a compatibility plan::{message}\n")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as summary:
            summary.write(
                f"### Breaking change needs a compatibility plan\n\n{message}\n\nThis check is advisory and does not block merging.\n"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(pathlib.Path(os.environ["GITHUB_EVENT_PATH"]), os.environ.get("GITHUB_STEP_SUMMARY")))
