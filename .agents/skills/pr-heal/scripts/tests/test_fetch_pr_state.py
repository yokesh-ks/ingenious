#!/usr/bin/env python3
"""
Unit tests for fetch_pr_state.py
"""

import pytest
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from fetch_pr_state import (
    run_cmd, get_repo_name, get_head_sha, 
    get_failing_check_runs, get_unresolved_review_threads, main
)


class TestFetchPRState:
    """Tests for fetch_pr_state functions."""
    
    @patch('fetch_pr_state.subprocess.run')
    def test_run_cmd_success(self, mock_run):
        """Test run_cmd success."""
        mock_run.return_value = Mock(
            returncode=0,
            stdout="output",
            stderr=""
        )
        
        from fetch_pr_state import run_cmd
        result = run_cmd(["echo", "test"])
        assert result.stdout == "output"
    
    @patch('fetch_pr_state.subprocess.run')
    def test_run_cmd_failure(self, mock_run):
        """Test run_cmd failure."""
        import subprocess
        mock_run.side_effect = subprocess.CalledProcessError(1, ["false"], "", "error")
        
        from fetch_pr_state import run_cmd
        with pytest.raises(subprocess.CalledProcessError):
            run_cmd(["false"])
    
    @patch('fetch_pr_state.run_cmd')
    def test_get_repo_name(self, mock_run_cmd):
        """Test get_repo_name."""
        mock_run_cmd.return_value = Mock(stdout="owner/repo\n")
        
        repo = get_repo_name()
        assert repo == "owner/repo"
    
    @patch('fetch_pr_state.run_cmd')
    def test_get_head_sha(self, mock_run_cmd):
        """Test get_head_sha."""
        mock_run_cmd.return_value = Mock(stdout="abc123\n")
        
        sha = get_head_sha("123")
        assert sha == "abc123"
    
    @patch('fetch_pr_state.run_cmd')
    def test_get_failing_check_runs(self, mock_run_cmd):
        """Test get_failing_check_runs."""
        mock_run_cmd.return_value = Mock(stdout='[{"name": "test", "conclusion": "failure"}]')
        
        runs = get_failing_check_runs("owner/repo", "abc123")
        assert len(runs) == 1
        assert runs[0]["name"] == "test"
    
    @patch('fetch_pr_state.run_cmd')
    def test_get_unresolved_review_threads(self, mock_run_cmd):
        """Test get_unresolved_review_threads."""
        mock_run_cmd.return_value = Mock(stdout='[{"id": "thread1"}]')
        
        threads = get_unresolved_review_threads("owner", "repo", "123")
        assert len(threads) == 1
        assert threads[0]["id"] == "thread1"
    
    @patch('fetch_pr_state.get_repo_name')
    @patch('fetch_pr_state.get_head_sha')
    @patch('fetch_pr_state.get_failing_check_runs')
    @patch('fetch_pr_state.get_unresolved_review_threads')
    def test_main_success(self, mock_threads, mock_runs, mock_sha, mock_repo, monkeypatch):
        """Test main function success."""
        mock_repo.return_value = "owner/repo"
        mock_sha.return_value = "abc123"
        mock_runs.return_value = [{"name": "test", "conclusion": "failure"}]
        mock_threads.return_value = [{"id": "thread1"}]
        
        monkeypatch.setattr(sys, 'argv', ['fetch_pr_state.py', '123'])
        
        import io
        captured = io.StringIO()
        sys.stdout = captured
        
        try:
            main()
        except SystemExit:
            pass
        finally:
            sys.stdout = sys.__stdout__
        
        output = captured.getvalue()
        assert "check_runs" in output
        assert "review_threads" in output


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
