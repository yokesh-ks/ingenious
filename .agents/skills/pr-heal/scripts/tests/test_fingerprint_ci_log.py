#!/usr/bin/env python3
"""
Unit tests for fingerprint_ci_log.py
"""

import pytest
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from fingerprint_ci_log import (
    should_strip_line, compute_fingerprint, main
)


class TestFingerprintCILog:
    """Tests for fingerprint_ci_log functions."""
    
    def test_should_strip_line_timestamp(self):
        """Test stripping ISO timestamp lines."""
        assert should_strip_line("2024-01-01T12:00:00Z Start") is True
        assert should_strip_line("2024-12-31T23:59:59.123Z End") is True
    
    def test_should_strip_line_run_id(self):
        """Test stripping Run ID lines."""
        assert should_strip_line("Run ID: abc123") is True
    
    def test_should_strip_line_group_markers(self):
        """Test stripping group markers."""
        assert should_strip_line("##[group] Start") is True
        assert should_strip_line("##[endgroup] End") is True
    
    def test_should_strip_line_waiting(self):
        """Test stripping waiting lines."""
        assert should_strip_line("Waiting for runner...") is True
    
    def test_should_strip_line_setup(self):
        """Test stripping setup lines."""
        assert should_strip_line("Setting up job") is True
    
    def test_should_strip_line_docker(self):
        """Test stripping docker pull lines."""
        assert should_strip_line("Pulling image node:18") is True
    
    def test_should_strip_line_runner(self):
        """Test stripping runner info lines."""
        assert should_strip_line("Current runner version: 2.300.0") is True
    
    def test_should_strip_line_agent(self):
        """Test stripping agent lines."""
        assert should_strip_line("Agent name: Hosted Agent") is True
        assert should_strip_line("Agent machine name: runner-1") is True
    
    def test_should_strip_line_keep(self):
        """Test keeping normal lines."""
        assert should_strip_line("Error: Something failed") is False
        assert should_strip_line("Running tests...") is False
        assert should_strip_line("  File test.py, line 10") is False
        assert should_strip_line("FAILED test_example.py::test_something") is False
    
    def test_compute_fingerprint(self, tmp_path):
        """Test computing fingerprint."""
        log_file = tmp_path / "test.log"
        log_file.write_text("""2024-01-01T12:00:00Z Start
Error: Something failed
  File test.py, line 10
Run ID: abc123
Running tests...
""")
        
        fingerprint = compute_fingerprint(log_file)
        assert fingerprint is not None
        assert len(fingerprint) == 64  # SHA256 hex
    
    def test_compute_fingerprint_empty(self, tmp_path):
        """Test computing fingerprint of empty file."""
        log_file = tmp_path / "empty.log"
        log_file.write_text("")
        
        fingerprint = compute_fingerprint(log_file)
        assert fingerprint is not None
    
    def test_compute_fingerprint_nonexistent(self, tmp_path):
        """Test computing fingerprint of nonexistent file raises error."""
        log_file = tmp_path / "nonexistent.log"
        
        with pytest.raises(FileNotFoundError):
            compute_fingerprint(log_file)
    
    @patch('fingerprint_ci_log.compute_fingerprint')
    def test_main_success(self, mock_compute, tmp_path, monkeypatch):
        """Test main function success."""
        mock_compute.return_value = "abc123"
        
        log_file = tmp_path / "test.log"
        log_file.write_text("test")
        
        monkeypatch.setattr(sys, 'argv', ['fingerprint_ci_log.py', str(log_file)])
        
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
        assert "abc123" in output
    
    def test_main_no_file(self, monkeypatch):
        """Test main with no file argument."""
        monkeypatch.setattr(sys, 'argv', ['fingerprint_ci_log.py'])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 2


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
