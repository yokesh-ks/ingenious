"""Pytest configuration for skill testing."""

import pytest
import sys
from pathlib import Path

# Add skill-testing to path
sys.path.insert(0, str(Path(__file__).parent))

# Add skill-evaluation to path
sys.path.insert(0, str(Path(__file__).parent.parent / "skill-evaluation"))


@pytest.fixture(scope="session")
def repo_root() -> Path:
    """Return the repository root directory."""
    return Path(__file__).parent.parent.parent


@pytest.fixture(scope="session")
def skills_dir(repo_root: Path) -> Path:
    """Return the skills directory."""
    return repo_root / ".agents" / "skills"


def pytest_configure(config):
    """Configure pytest with custom markers."""
    config.addinivalue_line("markers", "unit: Unit tests for individual functions")
    config.addinivalue_line("markers", "integration: Integration tests for skill workflows")
    config.addinivalue_line("markers", "evaluation: Evaluation scenario tests")
    config.addinivalue_line("markers", "slow: Slow tests that may take >10s")
    config.addinivalue_line("markers", "requires_github: Tests that require GitHub API access")


def pytest_collection_modifyitems(config, items):
    """Modify test collection to add markers based on location."""
    for item in items:
        # Mark tests in scripts/ as unit
        if "scripts" in str(item.fspath) and "test_" in item.name:
            item.add_marker(pytest.mark.unit)
        # Mark tests in tests/ as integration
        if "tests" in str(item.fspath) and "test_" in item.name:
            item.add_marker(pytest.mark.integration)
        # Mark evaluation tests
        if "evaluation" in str(item.fspath) or "eval" in item.name.lower():
            item.add_marker(pytest.mark.evaluation)