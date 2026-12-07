"""Pytest fixtures for skill testing."""

import os
import tempfile
from pathlib import Path
from typing import Dict, Generator, Any
from unittest.mock import Mock, patch
import pytest
import responses


@pytest.fixture
def temp_dir(tmp_path: Path) -> Path:
    """Provide a temporary directory for test isolation."""
    return tmp_path


@pytest.fixture
def mock_github_api() -> Generator[responses.RequestsMock, None, None]:
    """Mock GitHub API responses."""
    with responses.RequestsMock(assert_all_requests_are_fired=False) as rsps:
        yield rsps


@pytest.fixture
def skill_config() -> Dict[str, Any]:
    """Provide standard skill configuration for testing."""
    return {
        "repo_owner": "test-owner",
        "repo_name": "test-repo",
        "github_token": "test-token",
        "dry_run": True,
    }


@pytest.fixture
def mock_git_repo(temp_dir: Path) -> Path:
    """Create a mock git repository for testing."""
    repo_dir = temp_dir / "test-repo"
    repo_dir.mkdir()
    
    # Initialize git repo
    subprocess.run(["git", "init"], cwd=repo_dir, check=True, capture_output=True)
    subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=repo_dir, check=True)
    subprocess.run(["git", "config", "user.name", "Test User"], cwd=repo_dir, check=True)
    
    # Create initial commit
    (repo_dir / "README.md").write_text("# Test Repo\n")
    subprocess.run(["git", "add", "."], cwd=repo_dir, check=True)
    subprocess.run(["git", "commit", "-m", "Initial commit"], cwd=repo_dir, check=True)
    
    return repo_dir


@pytest.fixture
def mock_skill_dir(temp_dir: Path) -> Path:
    """Create a mock skill directory structure."""
    skill_dir = temp_dir / "test-skill"
    skill_dir.mkdir()
    
    # Create scripts directory
    scripts_dir = skill_dir / "scripts"
    scripts_dir.mkdir()
    (scripts_dir / "__init__.py").write_text("")
    
    # Create tests directory
    tests_dir = skill_dir / "tests"
    tests_dir.mkdir()
    (tests_dir / "__init__.py").write_text("")
    
    return skill_dir


@pytest.fixture(autouse=True)
def isolate_env(monkeypatch: pytest.MonkeyPatch) -> None:
    """Isolate environment variables for each test."""
    # Clear potentially interfering env vars
    for key in list(os.environ.keys()):
        if key.startswith(("GITHUB_", "GH_", "INGENIOUS_")):
            monkeypatch.delenv(key, raising=False)
    
    # Set safe defaults
    monkeypatch.setenv("HOME", str(tempfile.gettempdir()))
    monkeypatch.setenv("USER", "testuser")


@pytest.fixture
def capture_logs(caplog: pytest.LogCaptureFixture) -> pytest.LogCaptureFixture:
    """Capture logs at DEBUG level."""
    caplog.set_level("DEBUG")
    return caplog


# Import subprocess at module level
import subprocess