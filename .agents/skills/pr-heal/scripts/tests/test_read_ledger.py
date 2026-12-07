#!/usr/bin/env python3
"""
Unit tests for read_ledger.py
"""

import json
import pytest
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from read_ledger import (
    run_cmd, main
)


class TestReadLedger:
    """Tests for read_ledger functions."""
    
    @patch('read_ledger.subprocess.run')
    def test_run_cmd_success(self, mock_run):
        """Test run_cmd success."""
        mock_run.return_value = Mock(
            returncode=0,
            stdout="output",
            stderr=""
        )
        
        from read_ledger import run_cmd
        result = run_cmd(["echo", "test"])
        assert result.stdout == "output"
    
    @patch('read_ledger.subprocess.run')
    def test_run_cmd_failure(self, mock_run):
        """Test run_cmd failure."""
        import subprocess
        mock_run.side_effect = subprocess.CalledProcessError(1, ["false"], "", "error")
        
        from read_ledger import run_cmd
        with pytest.raises(subprocess.CalledProcessError):
            run_cmd(["false"])
    
    @patch('read_ledger.run_cmd')
    def test_main_success(self, mock_run_cmd, monkeypatch, capsys):
        """Test main function success."""
        sentinel_body = '<!-- ig-ci-ledger -->\n```json\n{"key": "value"}\n```'
        # First call: gh repo view; second call: gh api comments
        mock_run_cmd.side_effect = [
            Mock(returncode=0, stdout="owner/repo\n"),
            Mock(returncode=0, stdout=json.dumps([{"id": 1, "body": sentinel_body}]) + '\n'),
        ]
        monkeypatch.setattr(sys, 'argv', ['read_ledger.py', '42'])
        main()
        assert "key" in capsys.readouterr().out
    
    def test_main_no_args(self, monkeypatch):
        """Test main with no arguments."""
        monkeypatch.setattr(sys, 'argv', ['read_ledger.py'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 2


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
