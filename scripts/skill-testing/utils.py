"""Shared utilities for skill testing."""

import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple
from dataclasses import dataclass
import json


@dataclass
class SkillResult:
    """Result of running a skill script."""
    exit_code: int
    stdout: str
    stderr: str
    duration_ms: float


@dataclass
class SkillConfig:
    """Configuration for a skill under test."""
    name: str
    script_path: Path
    working_dir: Path
    env: Dict[str, str]


def run_skill(
    script_path: Path,
    args: List[str] = None,
    env: Dict[str, str] = None,
    cwd: Path = None,
    input_data: str = None,
    timeout: int = 30
) -> SkillResult:
    """
    Run a skill script and return the result.
    
    Args:
        script_path: Path to the Python script
        args: Command line arguments
        env: Environment variables
        cwd: Working directory
        input_data: Data to pass to stdin
        timeout: Timeout in seconds
    
    Returns:
        SkillResult with exit code, stdout, stderr, and duration
    """
    import time
    
    cmd = [sys.executable, str(script_path)]
    if args:
        cmd.extend(args)
    
    test_env = {**os.environ}
    if env:
        test_env.update(env)
    
    start = time.perf_counter()
    try:
        result = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            env=test_env,
            cwd=cwd,
            input=input_data,
            timeout=timeout
        )
        duration_ms = (time.perf_counter() - start) * 1000
        return SkillResult(
            exit_code=result.returncode,
            stdout=result.stdout,
            stderr=result.stderr,
            duration_ms=duration_ms
        )
    except subprocess.TimeoutExpired:
        duration_ms = (time.perf_counter() - start) * 1000
        return SkillResult(
            exit_code=-1,
            stdout="",
            stderr=f"Timeout after {timeout}s",
            duration_ms=duration_ms
        )


def assert_skill_success(result: SkillResult, expected_stdout: str = None) -> None:
    """Assert that a skill execution succeeded."""
    assert result.exit_code == 0, f"Skill failed with exit code {result.exit_code}: {result.stderr}"
    if expected_stdout:
        assert expected_stdout in result.stdout, f"Expected '{expected_stdout}' in stdout: {result.stdout}"


def assert_skill_failure(result: SkillResult, expected_stderr: str = None, expected_code: int = None) -> None:
    """Assert that a skill execution failed as expected."""
    assert result.exit_code != 0, f"Skill succeeded unexpectedly: {result.stdout}"
    if expected_code is not None:
        assert result.exit_code == expected_code, f"Expected exit code {expected_code}, got {result.exit_code}"
    if expected_stderr:
        assert expected_stderr in result.stderr, f"Expected '{expected_stderr}' in stderr: {result.stderr}"


class SkillTestBase:
    """Base class for skill tests with common utilities."""
    
    skill_name: str = ""
    script_name: str = ""
    
    @property
    def skill_dir(self) -> Path:
        """Get the skill directory."""
        return Path(__file__).parent.parent.parent / ".agents" / "skills" / self.skill_name
    
    @property
    def script_path(self) -> Path:
        """Get the main script path."""
        return self.skill_dir / "scripts" / self.script_name
    
    def run_skill(self, args: List[str] = None, **kwargs) -> SkillResult:
        """Run the skill's main script."""
        return run_skill(self.script_path, args=args, **kwargs)
    
    def assert_success(self, result: SkillResult, expected_stdout: str = None) -> None:
        """Assert skill success."""
        assert_skill_success(result, expected_stdout)
    
    def assert_failure(self, result: SkillResult, expected_stderr: str = None, expected_code: int = None) -> None:
        """Assert skill failure."""
        assert_skill_failure(result, expected_stderr, expected_code)


# Import os at module level for run_skill
import os