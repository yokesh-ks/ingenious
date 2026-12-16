#!/usr/bin/env python3
"""
Unit tests for select_issue.py
"""

import pytest
import sys
import json
from pathlib import Path
from unittest.mock import Mock, patch

# Add parent directory to path for imports
sys.path.insert(0, str(Path(__file__).parent.parent))

from select_issue import current_repo, order_key, main


class TestCurrentRepo:
    """Tests for current_repo function."""

    @patch('select_issue.run')
    def test_current_repo(self, mock_run):
        """Test getting current repo via REST."""
        mock_result = Mock()
        mock_result.stdout = '{"owner": {"login": "testowner"}, "name": "testrepo"}'
        mock_run.return_value = mock_result
        owner, name = current_repo()
        assert owner == "testowner"
        assert name == "testrepo"


class TestOrderKey:
    """Tests for order_key function."""

    def test_order_key_deterministic(self):
        """Test order_key is deterministic for same seed."""
        assert order_key(42, 1) == order_key(42, 1)

    def test_order_key_different_seeds(self):
        """Test order_key differs for different seeds."""
        assert order_key(42, 1) != order_key(43, 1)

    def test_order_key_different_numbers(self):
        """Test order_key differs for different issue numbers."""
        assert order_key(42, 1) != order_key(42, 2)


def make_issue(number, title, labels=None, body="", assignees=None, milestone=None, open_prs=None):
    """Helper to create a normalised issue dict as returned by fetch_issues_rest."""
    return {
        "number": number,
        "title": title,
        "url": f"https://github.com/test/test/issues/{number}",
        "body": body,
        "createdAt": "2026-01-01T00:00:00Z",
        "issueType": None,
        "labels": {"nodes": [{"name": l} for l in (labels or [])]},
        "assignees": {"nodes": [{"login": a} for a in (assignees or [])]},
        "milestone": {"title": milestone} if milestone else None,
        "closedByPullRequestsReferences": {
            "nodes": [{"number": n, "state": "OPEN"} for n in (open_prs or [])]
        },
    }


class TestMain:
    """Tests for main function."""

    def _run_main(self, issues, argv, monkeypatch, capsys, pr_refs=None):
        """Run main with mocked fetch functions."""
        monkeypatch.setattr(sys, 'argv', argv)
        with patch('select_issue.current_repo', return_value=("owner", "repo")), \
             patch('select_issue.fetch_issues_rest', return_value=issues), \
             patch('select_issue.fetch_pr_issue_refs', return_value=pr_refs or {}), \
             patch('select_issue.fetch_status_and_priority_graphql', return_value=(None, None)):
            main()
        captured = capsys.readouterr()
        return json.loads(captured.out)

    def test_main_basic(self, monkeypatch, capsys):
        """Test main with basic options."""
        issues = [make_issue(1, "Story 1", labels=["story"])]
        data = self._run_main(issues, ['select_issue.py', '--seed', '42'], monkeypatch, capsys)
        assert data['seed'] == 42
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1

    def test_main_with_label_filter(self, monkeypatch, capsys):
        """Test main with label filter."""
        issues = [
            make_issue(1, "Story 1", labels=["story", "area:web-ui"]),
            make_issue(2, "Bug 1", labels=["bug"]),
        ]
        data = self._run_main(
            issues,
            ['select_issue.py', '--seed', '42', '--label', 'area:web-ui'],
            monkeypatch, capsys,
        )
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1

    def test_main_exclude_label(self, monkeypatch, capsys):
        """Test that issues with an excluded label are dropped."""
        issues = [
            make_issue(1, "Story 1", labels=["story"]),
            make_issue(2, "Story 2", labels=["story", "blocked"]),
        ]
        data = self._run_main(issues, ['select_issue.py', '--seed', '42'], monkeypatch, capsys)
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1

    def test_main_exclude_number(self, monkeypatch, capsys):
        """Test --exclude drops the given issue number."""
        issues = [
            make_issue(1, "Story 1", labels=["story"]),
            make_issue(2, "Story 2", labels=["story"]),
        ]
        data = self._run_main(
            issues,
            ['select_issue.py', '--seed', '42', '--exclude', '1'],
            monkeypatch, capsys,
        )
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 2

    def test_main_include_assigned(self, monkeypatch, capsys):
        """Test --include-assigned keeps assigned issues."""
        issues = [make_issue(1, "Story 1", labels=["story"], assignees=["user"])]
        data = self._run_main(
            issues,
            ['select_issue.py', '--seed', '42', '--include-assigned'],
            monkeypatch, capsys,
        )
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1

    def test_main_include_epics(self, monkeypatch, capsys):
        """Test --include-epics keeps issues with the epic label."""
        issues = [make_issue(1, "Epic 1", labels=["epic"])]
        data = self._run_main(
            issues,
            ['select_issue.py', '--seed', '42', '--include-epics'],
            monkeypatch, capsys,
        )
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1

    def test_main_open_pr_excludes(self, monkeypatch, capsys):
        """Test that an issue with an open linked PR is excluded."""
        issues = [make_issue(1, "Story 1", labels=["story"])]
        data = self._run_main(
            issues,
            ['select_issue.py', '--seed', '42'],
            monkeypatch, capsys,
            pr_refs={1: [99]},
        )
        assert data['pool_size'] == 0
        assert data['excluded'][0]['number'] == 1
        assert "open linked PR" in data['excluded'][0]['reason']

    def test_main_status_warning_when_graphql_unavailable(self, monkeypatch, capsys):
        """Test that --status emits a warning when GraphQL is unavailable."""
        issues = [make_issue(1, "Story 1", labels=["story"])]
        data = self._run_main(
            issues,
            ['select_issue.py', '--seed', '42', '--status', 'Todo'],
            monkeypatch, capsys,
        )
        assert "warnings" in data
        assert any("GraphQL is unavailable" in w for w in data["warnings"])
        # Issue should still be in the pool (status filter skipped)
        assert data['pool_size'] == 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])