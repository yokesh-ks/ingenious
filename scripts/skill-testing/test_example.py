"""Example tests demonstrating the skill testing framework."""

import pytest
from pathlib import Path

from utils import SkillTestBase, run_skill, SkillResult, assert_skill_success, assert_skill_failure


class TestSkillTestingFramework:
    """Tests for the testing framework itself."""
    
    def test_run_skill_success(self, tmp_path: Path):
        """Test running a simple successful script."""
        # Create a test script
        script = tmp_path / "test_script.py"
        script.write_text("""#!/usr/bin/env python3
import sys
print("Hello, World!")
sys.exit(0)
""")
        
        result = run_skill(script)
        assert_skill_success(result, "Hello, World!")
    
    def test_run_skill_failure(self, tmp_path: Path):
        """Test running a failing script."""
        script = tmp_path / "fail_script.py"
        script.write_text("""#!/usr/bin/env python3
import sys
print("Error!", file=sys.stderr)
sys.exit(1)
""")
        
        result = run_skill(script)
        assert_skill_failure(result, expected_stderr="Error!", expected_code=1)
    
    def test_run_skill_with_args(self, tmp_path: Path):
        """Test running a script with arguments."""
        script = tmp_path / "args_script.py"
        script.write_text("""#!/usr/bin/env python3
import sys
print(f"Args: {sys.argv[1:]}")
sys.exit(0)
""")
        
        result = run_skill(script, args=["--foo", "bar"])
        assert_skill_success(result, "Args: ['--foo', 'bar']")
    
    def test_run_skill_with_env(self, tmp_path: Path):
        """Test running a script with environment variables."""
        script = tmp_path / "env_script.py"
        script.write_text("""#!/usr/bin/env python3
import os
import sys
print(f"MY_VAR={os.environ.get('MY_VAR', 'not set')}")
sys.exit(0)
""")
        
        result = run_skill(script, env={"MY_VAR": "test_value"})
        assert_skill_success(result, "MY_VAR=test_value")
    
    def test_run_skill_with_stdin(self, tmp_path: Path):
        """Test running a script with stdin input."""
        script = tmp_path / "stdin_script.py"
        script.write_text("""#!/usr/bin/env python3
import sys
data = sys.stdin.read()
print(f"Received: {data.strip()}")
sys.exit(0)
""")
        
        result = run_skill(script, input_data="hello from stdin")
        assert_skill_success(result, "Received: hello from stdin")
    
    def test_run_skill_timeout(self, tmp_path: Path):
        """Test script timeout handling."""
        script = tmp_path / "slow_script.py"
        script.write_text("""#!/usr/bin/env python3
import time
time.sleep(2)
print("Done")
""")
        
        result = run_skill(script, timeout=1)
        assert result.exit_code == -1
        assert "Timeout" in result.stderr


class TestSkillTestBase:
    """Tests for the SkillTestBase class."""
    
    def test_skill_test_base_properties(self):
        """Test SkillTestBase properties."""
        # This would be used by actual skill tests
        class MySkillTest(SkillTestBase):
            skill_name = "test-skill"
            script_name = "main.py"
        
        test_instance = MySkillTest()
        # These would point to actual skill directories
        assert test_instance.skill_name == "test-skill"
        assert test_instance.script_name == "main.py"


# Example of how a skill would write its tests:
#
# class TestMySkill(SkillTestBase):
#     skill_name = "my-skill"
#     script_name = "my-skill.py"
#     
#     def test_help_output(self):
#         result = self.run_skill(["--help"])
#         self.assert_success(result, "usage:")
#     
#     def test_valid_input(self):
#         result = self.run_skill(["--input", "test"])
#         self.assert_success(result)
#     
#     def test_invalid_input(self):
#         result = self.run_skill(["--invalid"])
#         self.assert_failure(result, expected_stderr="unrecognized")