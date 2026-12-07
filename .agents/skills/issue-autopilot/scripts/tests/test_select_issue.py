#!/usr/bin/env python3
"""
Unit tests for select_issue.py
"""

import pytest
import sys
import json
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
sys.path.insert(0, str(Path(__file__).parent.parent))

from select_issue import current_repo, order_key, main


class TestCurrentRepo:
    """Tests for current_repo function."""
    
    @patch('select_issue.run')
    def test_current_repo(self, mock_run):
        """Test getting current repo."""
        mock_run.return_value = '{"owner": {"login": "testowner"}, "name": "testrepo"}'
        owner, name = current_repo()
        assert owner == "testowner"
        assert name == "testrepo"


class TestOrderKey:
    """Tests for order_key function."""
    
    def test_order_key_deterministic(self):
        """Test order_key is deterministic for same seed."""
        key1 = order_key(42, 1)
        key2 = order_key(42, 1)
        assert key1 == key2
    
    def test_order_key_different_seeds(self):
        """Test order_key differs for different seeds."""
        key1 = order_key(42, 1)
        key2 = order_key(43, 1)
        assert key1 != key2
    
    def test_order_key_different_numbers(self):
        """Test order_key differs for different issue numbers."""
        key1 = order_key(42, 1)
        key2 = order_key(42, 2)
        assert key1 != key2


def make_issue(number, title, labels=None, body="", issue_type="Story", assignees=None, milestone=None, open_prs=None, project_items=None):
    """Helper to create issue dict with all required fields."""
    return {
        "number": number,
        "title": title,
        "url": f"https://github.com/test/test/issues/{number}",
        "labels": {"nodes": [{"name": l} for l in (labels or [])]},
        "body": body,
        "issueType": {"name": issue_type} if issue_type else None,
        "assignees": {"nodes": [{"login": a} for a in (assignees or [])]},
        "milestone": {"title": milestone} if milestone else None,
        "closedByPullRequestsReferences": {"nodes": [{"number": n, "state": "OPEN"} for n in (open_prs or [])]},
        "projectItems": {"nodes": [{"fieldValueByName": {"name": s}} for s in (project_items or [])]},
    }


class TestMain:
    """Tests for main function."""
    
    @patch('select_issue.current_repo')
    @patch('select_issue.fetch_issues')
    def test_main_basic(self, mock_fetch, mock_repo, monkeypatch, capsys):
        """Test main with basic options."""
        mock_repo.return_value = ("owner", "repo")
        mock_fetch.return_value = [
            make_issue(1, "Story 1", labels=["story"], body="refs #123")
        ]
        
        monkeypatch.setattr(sys, 'argv', ['select_issue.py', '--seed', '42'])
        
        main()
        
        captured = capsys.readouterr()
        data = json.loads(captured.out)
        assert data['seed'] == 42
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1
    
    @patch('select_issue.current_repo')
    @patch('select_issue.fetch_issues')
    def test_main_with_label_filter(self, mock_fetch, mock_repo, monkeypatch, capsys):
        """Test main with label filter."""
        mock_repo.return_value = ("owner", "repo")
        mock_fetch.return_value = [
            make_issue(1, "Story 1", labels=["story", "area:web-ui"], body="refs #123"),
            make_issue(2, "Bug 1", labels=["bug"], body="refs #123", issue_type="Bug"),
        ]
        
        monkeypatch.setattr(sys, 'argv', ['select_issue.py', '--seed', '42', '--label', 'area:web-ui'])
        
        main()
        
        captured = capsys.readouterr()
        data = json.loads(captured.out)
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1
    
    @patch('select_issue.current_repo')
    @patch('select_issue.fetch_issues')
    def test_main_exclude_label(self, mock_fetch, mock_repo, monkeypatch, capsys):
        """Test main with exclude label."""
        mock_repo.return_value = ("owner", "repo")
        mock_fetch.return_value = [
            make_issue(1, "Story 1", labels=["story"], body="refs #123"),
            make_issue(2, "Story 2", labels=["story", "blocked"], body="refs #123"),
        ]
        
        monkeypatch.setattr(sys, 'argv', ['select_issue.py', '--seed', '42'])
        
        main()
        
        captured = capsys.readouterr()
        data = json.loads(captured.out)
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1
    
    @patch('select_issue.current_repo')
    @patch('select_issue.fetch_issues')
    def test_main_exclude_number(self, mock_fetch, mock_repo, monkeypatch, capsys):
        """Test main with exclude number."""
        mock_repo.return_value = ("owner", "repo")
        mock_fetch.return_value = [
            make_issue(1, "Story 1", labels=["story"], body="refs #123"),
            make_issue(2, "Story 2", labels=["story"], body="refs #123"),
        ]
        
        monkeypatch.setattr(sys, 'argv', ['select_issue.py', '--seed', '42', '--exclude', '1'])
        
        main()
        
        captured = capsys.readouterr()
        data = json.loads(captured.out)
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 2
    
    @patch('select_issue.current_repo')
    @patch('select_issue.fetch_issues')
    def test_main_include_assigned(self, mock_fetch, mock_repo, monkeypatch, capsys):
        """Test main with include-assigned flag."""
        mock_repo.return_value = ("owner", "repo")
        mock_fetch.return_value = [
            make_issue(1, "Story 1", labels=["story"], body="refs #123", assignees=["user"]),
        ]
        
        monkeypatch.setattr(sys, 'argv', ['select_issue.py', '--seed', '42', '--include-assigned'])
        
        main()
        
        captured = capsys.readouterr()
        data = json.loads(captured.out)
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1
    
    @patch('select_issue.current_repo')
    @patch('select_issue.fetch_issues')
    def test_main_include_epics(self, mock_fetch, mock_repo, monkeypatch, capsys):
        """Test main with include-epics flag."""
        mock_repo.return_value = ("owner", "repo")
        mock_fetch.return_value = [
            make_issue(1, "Epic 1", labels=["epic"], body="refs #123", issue_type="Epic"),
        ]
        
        monkeypatch.setattr(sys, 'argv', ['select_issue.py', '--seed', '42', '--include-epics'])
        
        main()
        
        captured = capsys.readouterr()
        data = json.loads(captured.out)
        assert data['pool_size'] == 1
        assert data['order'][0]['number'] == 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
