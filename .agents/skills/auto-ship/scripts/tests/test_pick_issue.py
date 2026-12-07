#!/usr/bin/env python3
"""
Unit tests for pick_issue.py
"""

import pytest
import sys
import subprocess
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
sys.path.insert(0, str(Path(__file__).parent.parent))

from pick_issue import run_cmd, check_gh_auth, get_open_issues, find_claimable_story, main


class TestRunCmd:
    """Tests for run_cmd function."""
    
    @patch('pick_issue.subprocess.run')
    def test_run_cmd_success(self, mock_run):
        """Test successful command execution."""
        mock_run.return_value = Mock(
            returncode=0,
            stdout="output",
            stderr=""
        )
        result = run_cmd(["echo", "test"])
        assert result.returncode == 0
        assert result.stdout == "output"
    
    @patch('pick_issue.subprocess.run')
    def test_run_cmd_failure(self, mock_run):
        """Test command failure."""
        mock_run.side_effect = subprocess.CalledProcessError(1, "cmd", stderr="error")
        
        with pytest.raises(subprocess.CalledProcessError):
            run_cmd(["false"])


class TestCheckGhAuth:
    """Tests for check_gh_auth function."""
    
    @patch('pick_issue.run_cmd')
    def test_check_gh_auth_success(self, mock_run_cmd):
        """Test gh auth check success."""
        mock_run_cmd.return_value = Mock(returncode=0)
        assert check_gh_auth() is True
    
    @patch('pick_issue.run_cmd')
    def test_check_gh_auth_failure(self, mock_run_cmd):
        """Test gh auth check failure."""
        mock_run_cmd.return_value = Mock(returncode=1)
        assert check_gh_auth() is False


class TestGetOpenIssues:
    """Tests for get_open_issues function."""
    
    @patch('pick_issue.run_cmd')
    def test_get_open_issues(self, mock_run_cmd):
        """Test getting open issues."""
        mock_run_cmd.return_value = Mock(
            stdout='[{"number": 1, "title": "Test", "labels": [], "body": ""}]'
        )
        issues = get_open_issues()
        assert len(issues) == 1
        assert issues[0]['number'] == 1


class TestFindClaimableStory:
    """Tests for find_claimable_story function."""
    
    def test_find_claimable_story_found(self):
        """Test finding a claimable story."""
        issues = [
            {"number": 1, "title": "Story 1", "labels": [{"name": "story"}], "body": "refs #123"},
            {"number": 2, "title": "Story 2", "labels": [{"name": "story"}], "body": "refs #456"},
        ]
        story = find_claimable_story(issues, "123")
        assert story is not None
        assert story['number'] == 1
    
    def test_find_claimable_story_not_found(self):
        """Test no claimable story found."""
        issues = [
            {"number": 1, "title": "Story 1", "labels": [{"name": "story"}], "body": "refs #456"},
        ]
        story = find_claimable_story(issues, "123")
        assert story is None
    
    def test_find_claimable_story_blocked(self):
        """Test blocked story is skipped."""
        issues = [
            {"number": 1, "title": "Story 1", "labels": [{"name": "story"}, {"name": "blocked"}], "body": "refs #123"},
        ]
        story = find_claimable_story(issues, "123")
        assert story is None


class TestMain:
    """Tests for main function."""
    
    @patch('pick_issue.check_gh_auth')
    @patch('pick_issue.get_open_issues')
    @patch('pick_issue.find_claimable_story')
    def test_main_success(self, mock_find, mock_get, mock_auth, monkeypatch, capsys):
        """Test main with successful pick."""
        mock_auth.return_value = True
        mock_get.return_value = [{"number": 1, "title": "Test Story", "labels": [{"name": "story"}], "body": "refs #123"}]
        mock_find.return_value = {"number": 1, "title": "Test Story"}
        
        monkeypatch.setattr(sys, 'argv', ['pick_issue.py', '123'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 0
        
        captured = capsys.readouterr()
        assert "1 Test Story" in captured.out
    
    @patch('pick_issue.check_gh_auth')
    def test_main_not_authenticated(self, mock_auth, monkeypatch, capsys):
        """Test main when gh not authenticated."""
        mock_auth.return_value = False
        
        monkeypatch.setattr(sys, 'argv', ['pick_issue.py', '123'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
        
        captured = capsys.readouterr()
        assert "gh is not authenticated" in captured.err
    
    @patch('pick_issue.check_gh_auth')
    @patch('pick_issue.get_open_issues')
    @patch('pick_issue.find_claimable_story')
    def test_main_no_claimable(self, mock_find, mock_get, mock_auth, monkeypatch, capsys):
        """Test main when no claimable story found."""
        mock_auth.return_value = True
        mock_get.return_value = [{"number": 1, "title": "Story", "labels": [{"name": "story"}], "body": "refs #456"}]
        mock_find.return_value = None
        
        monkeypatch.setattr(sys, 'argv', ['pick_issue.py', '123'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
        
        captured = capsys.readouterr()
        assert "No claimable stories found" in captured.err
    
    def test_main_invalid_epic(self, monkeypatch, capsys):
        """Test main with invalid epic number."""
        monkeypatch.setattr(sys, 'argv', ['pick_issue.py', 'abc'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
        
        captured = capsys.readouterr()
        assert "Usage:" in captured.err


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
