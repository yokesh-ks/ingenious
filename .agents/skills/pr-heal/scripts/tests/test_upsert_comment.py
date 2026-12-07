#!/usr/bin/env python3
"""
Unit tests for upsert_comment.py
"""

import pytest
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from upsert_comment import (
    run_cmd, get_repo_name, find_existing_comment,
    update_comment, create_comment, main
)


class TestUpsertComment:
    """Tests for upsert_comment functions."""
    
    @patch('upsert_comment.subprocess.run')
    def test_run_cmd_success(self, mock_run):
        """Test run_cmd success."""
        mock_run.return_value = Mock(
            returncode=0,
            stdout="output",
            stderr=""
        )
        
        from upsert_comment import run_cmd
        result = run_cmd(["echo", "test"])
        assert result.stdout == "output"
    
    @patch('upsert_comment.subprocess.run')
    def test_run_cmd_failure(self, mock_run):
        """Test run_cmd failure."""
        import subprocess
        mock_run.side_effect = subprocess.CalledProcessError(1, ["false"], "", "error")
        
        from upsert_comment import run_cmd
        with pytest.raises(subprocess.CalledProcessError):
            run_cmd(["false"])
    
    @patch('upsert_comment.run_cmd')
    def test_get_repo_name(self, mock_run_cmd):
        """Test get_repo_name."""
        mock_run_cmd.return_value = Mock(stdout="owner/repo\n")
        
        repo = get_repo_name()
        assert repo == "owner/repo"
    
    @patch('upsert_comment.run_cmd')
    def test_find_existing_comment_found(self, mock_run_cmd):
        """Test find_existing_comment when found."""
        import json
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="owner/repo\n"),  # get_repo_name()
            Mock(returncode=0, stdout=json.dumps([{"id": "456", "body": "<!-- sentinel --> body"}]) + '\n'),
        ]
        comment_id = find_existing_comment("123", "sentinel")
        assert comment_id == "456"

    @patch('upsert_comment.run_cmd')
    def test_find_existing_comment_not_found(self, mock_run_cmd):
        """Test find_existing_comment when not found."""
        import json
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="owner/repo\n"),
            Mock(returncode=0, stdout=json.dumps([]) + '\n'),
        ]
        comment_id = find_existing_comment("123", "sentinel")
        assert comment_id is None
    
    @patch('upsert_comment.run_cmd')
    def test_update_comment(self, mock_run_cmd):
        """Test update_comment."""
        mock_run_cmd.return_value = Mock(returncode=0)
        
        with tempfile.NamedTemporaryFile(mode='w', suffix='.md', delete=False) as f:
            f.write("test body")
            body_file = Path(f.name)
        
        try:
            result = update_comment("owner/repo", "123", body_file)
            assert result is True
        finally:
            body_file.unlink()
    
    @patch('upsert_comment.run_cmd')
    def test_create_comment(self, mock_run_cmd):
        """Test create_comment."""
        mock_run_cmd.return_value = Mock(returncode=0)
        
        with tempfile.NamedTemporaryFile(mode='w', suffix='.md', delete=False) as f:
            f.write("test body")
            body_file = Path(f.name)
        
        try:
            result = create_comment("123", body_file)
            assert result is True
        finally:
            body_file.unlink()
    
    @patch('upsert_comment.get_repo_name')
    @patch('upsert_comment.find_existing_comment')
    @patch('upsert_comment.update_comment')
    @patch('upsert_comment.create_comment')
    def test_main_update(self, mock_create, mock_update, mock_find, mock_repo, monkeypatch):
        """Test main function update path."""
        mock_repo.return_value = "owner/repo"
        mock_find.return_value = "123"
        mock_update.return_value = True
        
        with tempfile.NamedTemporaryFile(mode='w', suffix='.md', delete=False) as f:
            f.write("<!-- ig-ci-ledger -->\ntest body")
            body_file = Path(f.name)
        
        try:
            monkeypatch.setattr(sys, 'argv', ['upsert_comment.py', '123', 'ig-ci-ledger', str(body_file)])
            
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
            assert "Updated" in output or "updated" in output
        finally:
            body_file.unlink()
    
    def test_main_no_args(self, monkeypatch):
        """Test main with no arguments."""
        monkeypatch.setattr(sys, 'argv', ['upsert_comment.py'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 2


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
