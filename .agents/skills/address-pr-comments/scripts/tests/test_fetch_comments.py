#!/usr/bin/env python3
"""
Unit tests for fetch_comments.py
"""

import pytest
import tempfile
import json
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from fetch_comments import run_cmd, die, paginate, main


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


class TestPaginate:
    """Tests for paginate function."""
    
    @patch('fetch_comments.run_cmd')
    def test_paginate_single_page(self, mock_run_cmd, tmp_path):
        """Test pagination with single page."""
        mock_run_cmd.return_value = Mock(
            returncode=0,
            stdout='{"data": {"node": {"comments": {"nodes": [{"id": "1"}], "pageInfo": {"hasNextPage": false, "endCursor": null}}}}}',
            stderr=""
        )
        
        out_file = tmp_path / "output.json"
        paginate("query { comments { nodes { id } pageInfo { hasNextPage endCursor } } }", 
                 "data.node.comments.nodes", out_file)
        
        data = json.loads(out_file.read_text())
        assert len(data) == 1
        assert data[0]["id"] == "1"
    
    @patch('fetch_comments.run_cmd')
    def test_paginate_multiple_pages(self, mock_run_cmd, tmp_path):
        """Test pagination with multiple pages."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout='{"data": {"node": {"comments": {"nodes": [{"id": "1"}], "pageInfo": {"hasNextPage": true, "endCursor": "cursor1"}}}}}', stderr=""),
            Mock(returncode=0, stdout='{"data": {"node": {"comments": {"nodes": [{"id": "2"}], "pageInfo": {"hasNextPage": false, "endCursor": null}}}}}', stderr=""),
        ]
        
        out_file = tmp_path / "output.json"
        paginate("query { comments { nodes { id } pageInfo { hasNextPage endCursor } } }", 
                 "data.node.comments.nodes", out_file)
        
        data = json.loads(out_file.read_text())
        assert len(data) == 2
        assert data[0]["id"] == "1"
        assert data[1]["id"] == "2"
    
    @patch('fetch_comments.run_cmd')
    def test_paginate_graphql_error(self, mock_run_cmd, tmp_path):
        """Test pagination with GraphQL error."""
        mock_run_cmd.return_value = Mock(
            returncode=0,
            stdout='{"errors": [{"message": "GraphQL error"}]}',
            stderr=""
        )
        
        out_file = tmp_path / "output.json"
        with pytest.raises(SystemExit) as exc_info:
            paginate("query { comments { nodes { id } } }", "data.node.comments.nodes", out_file)
        assert exc_info.value.code == 1
    
    @patch('fetch_comments.run_cmd')
    def test_paginate_invalid_json(self, mock_run_cmd, tmp_path):
        """Test pagination with invalid JSON."""
        mock_run_cmd.return_value = Mock(
            returncode=0,
            stdout='invalid json',
            stderr=""
        )
        
        out_file = tmp_path / "output.json"
        with pytest.raises(SystemExit) as exc_info:
            paginate("query { comments { nodes { id } } }", "data.node.comments.nodes", out_file)
        assert exc_info.value.code == 1


class TestMain:
    """Tests for main() function."""
    
    @patch('fetch_comments.run_cmd')
    def test_main_not_authenticated(self, mock_run_cmd, monkeypatch):
        """Test main when gh is not authenticated."""
        mock_run_cmd.return_value = Mock(returncode=1, stdout="", stderr="not authenticated")
        monkeypatch.setattr(sys, 'argv', ['fetch_comments.py'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1
    
    @patch('fetch_comments.run_cmd')
    def test_main_no_pr(self, mock_run_cmd, monkeypatch):
        """Test main when no PR exists."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="", stderr=""),  # gh auth status
            Mock(returncode=1, stdout="", stderr="no PR"),  # gh pr view
        ]
        monkeypatch.setattr(sys, 'argv', ['fetch_comments.py'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
