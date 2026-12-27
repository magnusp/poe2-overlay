#!/usr/bin/env python3
"""Track plans stored in GitHub Discussions and their linked GitHub Issues.

Plans are Discussions whose title starts with "Plan", or that carry a `plan` /
`type:plan` label, or live in a `Plan` / `Plans` category.

For each plan the script finds Issues that link back to the Discussion, reads the
Discussion's Issue index, tracks top-level comments until they are minimized,
and reports mismatches in either direction. Output is sorted and contains no
timestamps, so the same repository state always produces the same bytes.

Usage:
    .github/scripts/track-plans.py [--check]

The report is always JSON on stdout. Exit codes:
    0  report produced (and, with --check, no findings)
    1  --check found at least one finding
    2  invalid command line or GitHub/CLI failure
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from typing import Any, NoReturn

OWNER = "magnusp"
REPO = "poe2-overlay"

PLAN_TITLE_RE = re.compile(r"^\s*plan\b", re.IGNORECASE)
PLAN_LABELS = {"plan", "type:plan", "kind:plan"}
PLAN_CATEGORIES = {"plan", "plans"}
BLOCKED_LABELS = {"blocked", "status:blocked", "state:blocked"}

INDEX_HEADING_RE = re.compile(
    r"^\s{0,3}(#{1,6})\s+.*\b"
    r"(?:issue\s+index|linked\s+issues|tracked\s+issues|issues|tasks|work\s+items)"
    r"\b.*$",
    re.IGNORECASE,
)
INDEX_LABEL_RE = re.compile(
    r"^\s*(?:\*\*)?"
    r"(?:issue\s+index|linked\s+issues|tracked\s+issues|issues|tasks|work\s+items)"
    r"(?:\*\*)?\s*:\s*(.*)$",
    re.IGNORECASE,
)
HEADING_RE = re.compile(r"^\s{0,3}(#{1,6})\s+")
LIST_ITEM_RE = re.compile(r"^\s*(?:[-*+]|\d+[.)]|\|)\s*")

QUERY_PAGE = 100
MAX_PAGES = 100


def fail(message: str, code: int = 2) -> NoReturn:
    print(f"track-plans: {message}", file=sys.stderr)
    raise SystemExit(code)


def gh_prefix() -> list[str]:
    override = os.environ.get("TRACK_PLANS_GH")
    if override:
        return shlex.split(override)
    if shutil.which("mise"):
        return ["mise", "exec", "--", "gh"]
    if shutil.which("gh"):
        return ["gh"]
    fail("cannot find gh (install gh or mise, or set TRACK_PLANS_GH)")


def graphql(query: str, variables: dict[str, Any]) -> dict[str, Any]:
    request = json.dumps({"query": query, "variables": variables})
    proc = subprocess.run(
        [*gh_prefix(), "api", "graphql", "--input", "-"],
        input=request,
        text=True,
        capture_output=True,
    )
    if proc.returncode != 0:
        detail = proc.stderr.strip() or proc.stdout.strip() or "gh api graphql failed"
        fail(detail)
    try:
        payload = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        fail(f"invalid JSON from gh: {exc}")
    if payload.get("errors"):
        messages = "; ".join(
            str(error.get("message", error)) for error in payload["errors"]
        )
        fail(f"GitHub GraphQL error: {messages}")
    data = payload.get("data")
    if not isinstance(data, dict) or data.get("repository") is None:
        fail("GitHub GraphQL response has no repository")
    return data


DISCUSSIONS_QUERY = """
query($cursor: String) {
  repository(owner: "%s", name: "%s") {
    discussions(
      first: %d
      after: $cursor
      orderBy: {field: CREATED_AT, direction: ASC}
    ) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number
        title
        body
        url
        category { name }
        labels(first: 50) { nodes { name } }
      }
    }
  }
}
""" % (OWNER, REPO, QUERY_PAGE)

COMMENTS_QUERY = """
query($number: Int!, $cursor: String) {
  repository(owner: "%s", name: "%s") {
    discussion(number: $number) {
      comments(first: 100, after: $cursor) {
        pageInfo { hasNextPage endCursor }
        nodes {
          databaseId
          id
          body
          url
          isMinimized
          minimizedReason
          author { login }
          replies(first: 100) {
            pageInfo { hasNextPage }
            nodes {
              databaseId
              id
              body
              url
              isMinimized
              minimizedReason
              author { login }
            }
          }
        }
      }
    }
  }
}
""" % (OWNER, REPO)

ISSUES_QUERY = """
query($cursor: String) {
  repository(owner: "%s", name: "%s") {
    issues(
      first: %d
      after: $cursor
      states: [OPEN, CLOSED]
      orderBy: {field: CREATED_AT, direction: ASC}
    ) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number
        title
        body
        url
        state
        labels(first: 50) { nodes { name } }
      }
    }
  }
}
""" % (OWNER, REPO, QUERY_PAGE)


def fetch_discussions() -> list[dict[str, Any]]:
    nodes: list[dict[str, Any]] = []
    cursor: str | None = None
    for _ in range(MAX_PAGES):
        data = graphql(DISCUSSIONS_QUERY, {"cursor": cursor})
        connection = data["repository"]["discussions"]
        nodes.extend(connection["nodes"])
        page_info = connection["pageInfo"]
        if not page_info["hasNextPage"]:
            break
        cursor = page_info["endCursor"]
    else:
        fail("too many discussion pages")
    for node in nodes:
        node["body"] = node.get("body") or ""
        node["labels"] = sorted(
            label["name"] for label in (node.get("labels") or {}).get("nodes") or []
        )
    return sorted(nodes, key=lambda node: node["number"])


def fetch_issues() -> list[dict[str, Any]]:
    nodes: list[dict[str, Any]] = []
    cursor: str | None = None
    for _ in range(MAX_PAGES):
        data = graphql(ISSUES_QUERY, {"cursor": cursor})
        connection = data["repository"]["issues"]
        nodes.extend(connection["nodes"])
        page_info = connection["pageInfo"]
        if not page_info["hasNextPage"]:
            break
        cursor = page_info["endCursor"]
    else:
        fail("too many issue pages")
    for node in nodes:
        node["body"] = node.get("body") or ""
        node["labels"] = sorted(
            label["name"] for label in (node.get("labels") or {}).get("nodes") or []
        )
    return sorted(nodes, key=lambda node: node["number"])


def normalize_comment(comment: dict[str, Any]) -> dict[str, Any]:
    minimized = bool(comment["isMinimized"])
    return {
        "id": comment["id"],
        "database_id": comment["databaseId"],
        "author": (comment.get("author") or {}).get("login"),
        "body": comment["body"] or "",
        "url": comment["url"],
        "is_minimized": minimized,
        "minimized_reason": comment["minimizedReason"],
        "status": "closed" if minimized else "open",
    }


def fetch_comments(discussion_number: int) -> list[dict[str, Any]]:
    nodes: list[dict[str, Any]] = []
    cursor: str | None = None
    for _ in range(MAX_PAGES):
        data = graphql(COMMENTS_QUERY, {"number": discussion_number, "cursor": cursor})
        discussion = data["repository"].get("discussion")
        if discussion is None:
            fail(f"discussion #{discussion_number} not found")
        connection = discussion["comments"]
        nodes.extend(connection["nodes"])
        page_info = connection["pageInfo"]
        if not page_info["hasNextPage"]:
            break
        cursor = page_info["endCursor"]
    else:
        fail(f"discussion #{discussion_number} has too many comments")
    comments: list[dict[str, Any]] = []
    for raw in nodes:
        replies_connection = raw.get("replies") or {}
        if (replies_connection.get("pageInfo") or {}).get("hasNextPage"):
            fail(
                f"discussion #{discussion_number} comment #{raw['databaseId']} "
                "has more than 100 replies"
            )
        comment = normalize_comment(raw)
        comment["replies"] = sorted(
            (
                normalize_comment(reply)
                for reply in replies_connection.get("nodes") or []
            ),
            key=lambda reply: reply["database_id"],
        )
        comments.append(comment)
    return sorted(comments, key=lambda comment: comment["database_id"])


def is_plan(discussion: dict[str, Any]) -> bool:
    labels = {label.lower() for label in discussion["labels"]}
    category = (discussion.get("category") or {}).get("name", "")
    return bool(
        PLAN_TITLE_RE.match(discussion["title"])
        or labels & PLAN_LABELS
        or category.strip().lower() in PLAN_CATEGORIES
    )


def top_of_body(body: str, max_nonempty_lines: int = 10) -> str:
    lines = [line for line in body.splitlines() if line.strip()]
    return "\n".join(lines[:max_nonempty_lines])


def repo_slug_pattern(owner: str, repo: str) -> str:
    return rf"{re.escape(owner)}/{re.escape(repo)}"


def extract_discussion_numbers(text: str) -> set[int]:
    slug = repo_slug_pattern(OWNER, REPO)
    patterns = [
        rf"https?://github\.com/{slug}/discussions/(\d+)\b",
        r"(?<![\w/])discussions/(\d+)\b",
        r"\bdiscussion\s*(?:#|no\.?\s*)?[:/\-]?\s*#?(\d+)\b",
    ]
    numbers: set[int] = set()
    for pattern in patterns:
        for match in re.finditer(pattern, text, re.IGNORECASE):
            numbers.add(int(match.group(1)))
    return numbers


def extract_issue_numbers(text: str) -> set[int]:
    slug = repo_slug_pattern(OWNER, REPO)
    patterns = [
        rf"https?://github\.com/{slug}/issues/(\d+)\b",
        r"(?<![\w/])issues/(\d+)\b",
        r"(?<![\w#])#(\d+)\b",
    ]
    numbers: set[int] = set()
    for pattern in patterns:
        for match in re.finditer(pattern, text, re.IGNORECASE):
            numbers.add(int(match.group(1)))
    return numbers


def extract_index(body: str) -> tuple[bool, str]:
    """Return whether an Issue index section exists and the text it covers."""
    lines = body.splitlines()
    present = False
    chunks: list[str] = []
    i = 0
    while i < len(lines):
        line = lines[i]
        heading = INDEX_HEADING_RE.match(line)
        if heading:
            present = True
            level = len(heading.group(1))
            i += 1
            while i < len(lines):
                next_heading = HEADING_RE.match(lines[i])
                if next_heading and len(next_heading.group(1)) <= level:
                    break
                chunks.append(lines[i])
                i += 1
            continue

        label = INDEX_LABEL_RE.match(line)
        if label:
            present = True
            chunks.append(label.group(1))
            i += 1
            while i < len(lines):
                candidate = lines[i]
                if HEADING_RE.match(candidate):
                    break
                if candidate.strip() == "":
                    # Allow one blank line between the label and its list.
                    if i + 1 < len(lines) and LIST_ITEM_RE.match(lines[i + 1]):
                        i += 1
                        continue
                    break
                if not LIST_ITEM_RE.match(candidate):
                    break
                chunks.append(candidate)
                i += 1
            continue

        i += 1
    return present, "\n".join(chunks)


def extract_metadata(body: str, key: str) -> str | None:
    match = re.search(rf"(?im)^\s*{re.escape(key)}\s*:\s*(.+?)\s*$", body)
    if not match:
        return None
    value = match.group(1).strip()
    return value or None


def is_blocked(issue: dict[str, Any]) -> bool:
    if issue["state"] != "OPEN":
        return False
    return any(
        label.lower() in BLOCKED_LABELS or label.lower().endswith(":blocked")
        for label in issue["labels"]
    )


def plan_state(linked: list[dict[str, Any]]) -> str:
    if not linked:
        return "planned"
    open_issues = [issue for issue in linked if issue["state"] == "OPEN"]
    if not open_issues:
        return "complete"
    if any(issue["blocked"] for issue in open_issues):
        return "blocked"
    return "active"


def finding(severity: str, code: str, message: str) -> dict[str, str]:
    return {"severity": severity, "code": code, "message": message}


def build_report() -> dict[str, Any]:
    discussions = fetch_discussions()
    issues = fetch_issues()

    issue_by_number = {issue["number"]: issue for issue in issues}
    issue_links: dict[int, dict[str, Any]] = {}
    for issue in issues:
        body = issue["body"]
        issue_links[issue["number"]] = {
            "all": extract_discussion_numbers(body),
            "top": extract_discussion_numbers(top_of_body(body)),
        }

    plans: list[dict[str, Any]] = []
    all_findings: list[dict[str, Any]] = []
    for discussion in discussions:
        if not is_plan(discussion):
            continue

        number = discussion["number"]
        body = discussion["body"]
        findings: list[dict[str, Any]] = []
        comments = fetch_comments(number)
        for comment in comments:
            if not comment["is_minimized"]:
                findings.append(
                    finding(
                        "warning",
                        "open_comment",
                        f"discussion comment #{comment['database_id']} by "
                        f"{comment['author'] or 'unknown'} is not minimized",
                    )
                )

        index_present, index_text = extract_index(body)
        if index_present:
            indexed = extract_issue_numbers(index_text)
        else:
            indexed = set()
            findings.append(
                finding(
                    "warning",
                    "missing_issue_index",
                    "plan has no recognizable Issue index section",
                )
            )

        linked_issues = [
            issue
            for issue in issues
            if number in issue_links[issue["number"]]["all"]
        ]
        # Every issue that links the plan must be in the plan's Issue index.
        for issue in linked_issues:
            issue_number = issue["number"]
            if index_present and issue_number not in indexed:
                findings.append(
                    finding(
                        "error",
                        "issue_missing_from_index",
                        f"issue #{issue_number} links this discussion but is not in the Issue index",
                    )
                )
            if number not in issue_links[issue_number]["top"]:
                findings.append(
                    finding(
                        "warning",
                        "backlink_not_at_top",
                        f"issue #{issue_number} links this discussion below the top of its body",
                    )
                )

        # Every indexed issue must exist and link back to this plan.
        for issue_number in sorted(indexed):
            issue = issue_by_number.get(issue_number)
            if issue is None:
                findings.append(
                    finding(
                        "warning",
                        "unknown_issue_reference",
                        f"Issue index references unknown issue #{issue_number}",
                    )
                )
                continue
            if number not in issue_links[issue_number]["all"]:
                findings.append(
                    finding(
                        "error",
                        "issue_missing_backlink",
                        f"issue #{issue_number} is in the Issue index but does not link this discussion",
                    )
                )

        # Issues referenced in the body without an index section still count as
        # prose references for validation, but not as a valid index.
        if not index_present:
            for issue_number in sorted(extract_issue_numbers(body)):
                if issue_number not in issue_by_number:
                    findings.append(
                        finding(
                            "warning",
                            "unknown_issue_reference",
                            f"plan references unknown issue #{issue_number}",
                        )
                    )
                elif number not in issue_links[issue_number]["all"]:
                    findings.append(
                        finding(
                            "error",
                            "issue_missing_backlink",
                            f"plan references issue #{issue_number} but the issue does not link this discussion",
                        )
                    )

        linked_records: list[dict[str, Any]] = []
        for issue in linked_issues:
            linked_records.append(
                {
                    "number": issue["number"],
                    "title": issue["title"],
                    "url": issue["url"],
                    "state": "CLOSED" if issue["state"] == "CLOSED" else "OPEN",
                    "labels": issue["labels"],
                    "blocked": is_blocked(issue),
                    "in_index": issue["number"] in indexed,
                }
            )

        findings.sort(
            key=lambda item: (
                0 if item["severity"] == "error" else 1,
                item["code"],
                item["message"],
            )
        )
        plan = {
            "number": number,
            "title": discussion["title"],
            "url": discussion["url"],
            "category": (discussion.get("category") or {}).get("name"),
            "labels": discussion["labels"],
            "status_text": extract_metadata(body, "Status"),
            "branch": extract_metadata(body, "Branch"),
            "issue_index_present": index_present,
            "plan_state": plan_state(linked_records),
            "issues": linked_records,
            "comments": comments,
            "findings": findings,
        }
        plans.append(plan)
        for item in findings:
            all_findings.append(
                {
                    "plan": number,
                    "severity": item["severity"],
                    "code": item["code"],
                    "message": item["message"],
                }
            )

    unique_issues = {
        issue["number"]: issue for plan in plans for issue in plan["issues"]
    }
    all_comments = [comment for plan in plans for comment in plan["comments"]]
    plan_states = {"active": 0, "blocked": 0, "complete": 0, "planned": 0}
    for plan in plans:
        plan_states[plan["plan_state"]] += 1
    summary = {
        "plans": len(plans),
        "plan_states": plan_states,
        "comments": len(all_comments),
        "open_comments": sum(
            1 for comment in all_comments if not comment["is_minimized"]
        ),
        "issues": len(unique_issues),
        "open_issues": sum(
            1 for issue in unique_issues.values() if issue["state"] == "OPEN"
        ),
        "blocked_issues": sum(
            1 for issue in unique_issues.values() if issue["blocked"]
        ),
        "closed_issues": sum(
            1 for issue in unique_issues.values() if issue["state"] == "CLOSED"
        ),
        "errors": sum(
            1 for item in all_findings if item["severity"] == "error"
        ),
        "warnings": sum(
            1 for item in all_findings if item["severity"] == "warning"
        ),
    }
    return {
        "schema_version": 1,
        "repository": f"{OWNER}/{REPO}",
        "summary": summary,
        "plans": plans,
        "ok": not all_findings,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Report plan GitHub Discussions, their linked Issues, and link "
            "consistency findings deterministically as JSON."
        )
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="exit 1 when any plan finding is present",
    )
    args = parser.parse_args(argv)

    report = build_report()
    sys.stdout.write(
        json.dumps(report, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    )

    if args.check and not report["ok"]:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
