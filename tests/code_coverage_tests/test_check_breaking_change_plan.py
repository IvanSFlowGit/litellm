import importlib.util
import json
from pathlib import Path
from typing import Final

import pytest

SCRIPT_PATH: Final = (
    Path(__file__).resolve().parents[2] / ".github" / "scripts" / "ci" / "check_breaking_change_plan.py"
)
_spec: Final = importlib.util.spec_from_file_location("check_breaking_change_plan", SCRIPT_PATH)
assert _spec is not None and _spec.loader is not None
check: Final = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(check)

BREAKING: Final = "Breaking change: callers of /v1/mcp must send a token."
PLAN: Final = "Compatibility plan: set allow_legacy_auth: true to keep the old behavior."
FULL: Final = f"Description.\n\n{BREAKING}\n{PLAN}\n"


@pytest.mark.parametrize("title", ["fix(mcp): tighten auth", "feat: add a thing", "fix(mcp): handle a! in text"])
def test_title_without_marker_is_skipped(title: str) -> None:
    assert check.advice(title, "") is None


@pytest.mark.parametrize("title", ["fix(mcp)!: change auth", "refactor!: drop route", "feat(proxy/mcp)!: x"])
def test_marker_with_both_lines_passes(title: str) -> None:
    assert check.advice(title, FULL) is None


@pytest.mark.parametrize(
    "body",
    [
        pytest.param(FULL.replace("\n", "\r\n"), id="crlf"),
        pytest.param(f"{BREAKING}\n\n{PLAN}", id="blank_line_between_no_trailing_newline"),
        pytest.param(
            "**Breaking change:** callers must send a token.\n**Compatibility plan:** set the flag.", id="bold"
        ),
        pytest.param(f"BREAKING CHANGE: callers must send a token.\n{PLAN}", id="uppercase_footer"),
        pytest.param(f"  {BREAKING}\n  {PLAN}", id="indented"),
        pytest.param(
            f"Stops stripping the `<!--` prefix.\n\n{BREAKING}\n{PLAN}\n\n<!-- template note -->\n",
            id="literal_comment_opener_in_inline_code",
        ),
        pytest.param(f"{BREAKING}\n{PLAN} <!-- reviewed -->\n", id="plan_followed_by_a_comment"),
    ],
)
def test_accepted_spellings(body: str) -> None:
    assert check.advice("fix(mcp)!: x", body) is None


def test_missing_breaking_line_is_named() -> None:
    message: Final = check.advice("fix(mcp)!: x", f"Description.\n{PLAN}\n")
    assert message is not None and '"Breaking change:"' in message and '"Compatibility plan:"' not in message


def test_missing_plan_line_is_named() -> None:
    message: Final = check.advice("fix(mcp)!: x", f"Description.\n{BREAKING}\n")
    assert message is not None and '"Compatibility plan:"' in message and '"Breaking change:"' not in message


@pytest.mark.parametrize("title", ["fix(mcp)!: change auth", "refactor!: drop route"])
def test_missing_both_names_both(title: str) -> None:
    message: Final = check.advice(title, "Just a description. See https://example.com\n")
    assert message is not None and '"Breaking change:"' in message and '"Compatibility plan:"' in message


@pytest.mark.parametrize("body", [None, ""])
def test_empty_body_warns(body: str | None) -> None:
    assert check.advice("fix!: x", body or "") is not None


@pytest.mark.parametrize(
    "body",
    [
        pytest.param(f"We changed X. {BREAKING}\n{PLAN}", id="inline_breaking_label"),
        pytest.param(f"{BREAKING}\nWe changed X. {PLAN}", id="inline_plan_label"),
        pytest.param(f"<!--\n{BREAKING}\n{PLAN}\n-->\nDescription", id="inside_html_comment"),
        pytest.param(f"Description.\n\n<!--\n{BREAKING}\n{PLAN}\n-->\n", id="inside_html_comment_after_first_line"),
        pytest.param(f"Description.\n\n  <!--\n{BREAKING}\n{PLAN}\n  -->\n", id="inside_indented_html_comment"),
        pytest.param(
            "> **Breaking change:** callers act.\n> Compatibility plan: set the flag.", id="quoted_bot_summary"
        ),
        pytest.param(f"{BREAKING}\nCompatibility plan:\n", id="empty_plan_label"),
        pytest.param(f"Breaking change:\n{PLAN}\n", id="empty_breaking_label"),
        pytest.param(
            f"{BREAKING}\nCompatibility plan: <!-- add the migration link -->\n", id="plan_label_holding_only_a_comment"
        ),
        pytest.param(
            f"{BREAKING}\nCompatibility plan:   \n\nMore text", id="plan_label_followed_by_spaces_then_newline"
        ),
        pytest.param(f"Breaking change:   \n\nSome text\n{PLAN}", id="breaking_label_followed_by_spaces_then_newline"),
    ],
)
def test_lines_that_do_not_count_warn(body: str) -> None:
    assert check.advice("fix!: x", body) is not None


def test_plan_label_is_case_sensitive() -> None:
    assert check.advice("fix!: x", f"{BREAKING}\ncompatibility plan: set the flag.\n") is not None


def test_each_line_alone_is_not_enough_even_with_a_link_elsewhere() -> None:
    body: Final = f"{BREAKING}\r\n\r\nSee https://example.com and ping @maintainer.\r\n"
    message: Final = check.advice("fix(mcp)!: change auth", body)
    assert message is not None and '"Compatibility plan:"' in message


def test_main_warns_but_never_fails(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    event: Final = tmp_path / "event.json"
    event.write_text(json.dumps({"pull_request": {"title": "fix(mcp)!: x", "body": None}}))
    summary: Final = tmp_path / "summary.md"
    assert check.main(event, str(summary)) == 0
    assert capsys.readouterr().out.startswith("::warning title=")
    assert "advisory" in summary.read_text()


def test_main_quiet_for_plain_title(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    event: Final = tmp_path / "event.json"
    event.write_text(json.dumps({"pull_request": {"title": "fix: x", "body": ""}}))
    assert check.main(event, None) == 0
    assert "::warning" not in capsys.readouterr().out
