#!/usr/bin/env python3
"""
Unit tests for reply_thread.py
"""

import pytest
import json
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from reply_thread import run_cmd, die, main


class TestRunCmd:
    """Tests for run_cmd function."""
    
    @patch('subprocess.run')
    def test_run_cmd_success(self, mock_run):
        """Test successful command execution."""
        mock_run.return_value = Mock(
            returncode=0,
            stdout="success",
            stderr=""
        )
        
        result = run_cmd(["echo", "success"])
        assert result.returncode == 0
        assert result.stdout == "success"
    
    @patch('subprocess.run')
    def test_run_cmd_failure(self, mock_run):
        """Test command failure."""
        import subprocess
        mock_run.side_effect = subprocess.CalledProcessError(1, ["false"], stderr="error")
        
        with pytest.raises(subprocess.CalledProcessError):
            run_cmd(["false"])
    
    @patch('subprocess.run')
    def test_run_cmd_check_false(self, mock_run):
        """Test command with check=False."""
        mock_run.return_value = Mock(
            returncode=1,
            stdout="",
            stderr="error"
        )
        
        result = run_cmd(["false"], check=False)
        assert result.returncode == 1


class TestDie:
    """Tests for die function."""
    
    def test_die_exits(self):
        """Test die exits with code 1."""
        with pytest.raises(SystemExit) as exc_info:
            die("error message")
        assert exc_info.value.code == 1


class TestMain:
    """Tests for main() function."""
    
    @patch('reply_thread.run_cmd')
    def test_main_not_authenticated(self, mock_run_cmd, monkeypatch):
        """Test main when gh is not authenticated."""
        mock_run_cmd.return_value = Mock(returncode=1, stdout="", stderr="not authenticated")
        monkeypatch.setattr(sys, 'argv', ['reply_thread.py', 'thread1', 'Reply body'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
    
    @patch('reply_thread.run_cmd')
    def test_main_reply_success(self, mock_run_cmd, monkeypatch, capsys):
        """Test main with successful reply."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="", stderr=""),  # gh auth status
            Mock(returncode=0, stdout='{"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "comment1", "url": "https://github.com/owner/repo/pull/1#discussion_r1"}}}}', stderr=""),  # reply
        ]
        monkeypatch.setattr(sys, 'argv', ['reply_thread.py', 'thread1', 'Reply body'])
        
        main()
        captured = capsys.readouterr()
        assert "Replied: https://github.com/owner/repo/pull/1#discussion_r1" in captured.out
    
    @patch('reply_thread.run_cmd')
    def test_main_reply_failure(self, mock_run_cmd, monkeypatch):
        """Test main with reply failure."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="", stderr=""),  # gh auth status
            Mock(returncode=1, stdout="", stderr="reply failed"),  # reply
        ]
        monkeypatch.setattr(sys, 'argv', ['reply_thread.py', 'thread1', 'Reply body'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
    
    @patch('reply_thread.run_cmd')
    def test_main_reply_and_resolve_success(self, mock_run_cmd, monkeypatch, capsys):
        """Test main with reply and resolve."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="", stderr=""),  # gh auth status
            Mock(returncode=0, stdout='{"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "comment1", "url": "https://github.com/owner/repo/pull/1#discussion_r1"}}}}', stderr=""),  # reply
            Mock(returncode=0, stdout='{"data": {"resolveReviewThread": {"thread": {"id": "thread1", "isResolved": true}}}}', stderr=""),  # resolve
        ]
        monkeypatch.setattr(sys, 'argv', ['reply_thread.py', 'thread1', 'Reply body', '--resolve'])
        
        main()
        captured = capsys.readouterr()
        assert "Replied: https://github.com/owner/repo/pull/1#discussion_r1" in captured.out
        assert "Resolved: thread1" in captured.out
    
    @patch('reply_thread.run_cmd')
    def test_main_reply_and_resolve_failure(self, mock_run_cmd, monkeypatch):
        """Test main with resolve failure."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="", stderr=""),  # gh auth status
            Mock(returncode=0, stdout='{"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "comment1", "url": "https://github.com/owner/repo/pull/1#discussion_r1"}}}}', stderr=""),  # reply
            Mock(returncode=1, stdout="", stderr="resolve failed"),  # resolve
        ]
        monkeypatch.setattr(sys, 'argv', ['reply_thread.py', 'thread1', 'Reply body', '--resolve'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
    
    @patch('reply_thread.run_cmd')
    def test_main_invalid_json_reply(self, mock_run_cmd, monkeypatch):
        """Test main with invalid JSON reply."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="", stderr=""),  # gh auth status
            Mock(returncode=0, stdout='invalid json', stderr=""),  # reply
        ]
        monkeypatch.setattr(sys, 'argv', ['reply_thread.py', 'thread1', 'Reply body'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
