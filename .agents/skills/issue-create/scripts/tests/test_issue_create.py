#!/usr/bin/env python3
"""
Unit tests for issue_create.py
"""

import pytest
import subprocess
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from issue_create import (
    run_cmd, validate_type, validate_title, validate_areas, validate_priority,
    validate_effort, validate_required_fields, validate_template_body,
    check_gh_cli, get_repo_info, get_project_id, add_to_project,
    get_project_fields, set_project_field, main
)


class TestRunCmd:
    """Tests for run_cmd function."""
    
    @patch('subprocess.run')
    def test_run_cmd_success(self, mock_run):
        """Test successful command execution."""
        mock_run.return_value = Mock(
            returncode=0,
            stdout="success output",
            stderr=""
        )
        
        result = run_cmd(["echo", "test"])
        assert result.returncode == 0
        assert result.stdout == "success output"
    
    @patch('subprocess.run')
    def test_run_cmd_failure(self, mock_run):
        """Test command failure."""
        mock_run.side_effect = subprocess.CalledProcessError(1, ["false"], stderr="error")
        
        with pytest.raises(subprocess.CalledProcessError):
            run_cmd(["false"])


class TestValidateType:
    """Tests for validate_type function."""
    
    def test_valid_types(self):
        """Test all valid types."""
        for t in ["Epic", "Story", "Bug", "Chore"]:
            assert validate_type(t) is True
    
    def test_invalid_type(self):
        """Test invalid type."""
        assert validate_type("Invalid") is False


class TestValidateTitle:
    """Tests for validate_title function."""
    
    def test_valid_issue_format(self):
        """Test valid [#N]: subject format."""
        assert validate_title("[#123]: Fix the bug") is True
        assert validate_title("[#1]: Add feature") is True
    
    def test_valid_conventional_commit(self):
        """Test valid conventional commit format."""
        assert validate_title("feat: Add new feature") is True
        assert validate_title("fix(scope): Fix bug") is True
        assert validate_title("docs: Update docs") is True
    
    def test_valid_git_special(self):
        """Test valid Git special formats."""
        assert validate_title("Merge branch 'main'") is True
        assert validate_title("Revert 'feat: something'") is True
        assert validate_title("fixup! feat: something") is True
        assert validate_title("squash! feat: something") is True
        assert validate_title("amend! feat: something") is True
    
    def test_invalid_title(self):
        """Test invalid title formats."""
        assert validate_title("Just a title") is False
        assert validate_title("[#123] Missing colon") is False
        assert validate_title("") is False


class TestValidateAreas:
    """Tests for validate_areas function."""
    
    def test_valid_areas(self):
        """Test valid area labels."""
        assert validate_areas(["area:agent", "area:web-ui"]) is True
        assert validate_areas(["area:server"]) is True
    
    def test_invalid_area(self):
        """Test invalid area label."""
        assert validate_areas(["area:invalid"]) is False
        assert validate_areas(["invalid"]) is False


class TestValidatePriority:
    """Tests for validate_priority function."""
    
    def test_valid_priorities(self):
        """Test valid priorities."""
        assert validate_priority("Critical") is True
        assert validate_priority("High") is True
        assert validate_priority("Low") is True
    
    def test_invalid_priority(self):
        """Test invalid priority."""
        assert validate_priority("Medium") is False


class TestValidateEffort:
    """Tests for validate_effort function."""
    
    def test_valid_efforts(self):
        """Test valid efforts."""
        assert validate_effort("XS") is True
        assert validate_effort("S") is True
        assert validate_effort("M") is True
        assert validate_effort("L") is True
    
    def test_invalid_effort(self):
        """Test invalid effort."""
        assert validate_effort("XL") is False


class TestValidateRequiredFields:
    """Tests for validate_required_fields function."""
    
    def test_valid_fields(self):
        """Test valid required fields."""
        assert validate_required_fields(["area:agent"], "Body content") is True
    
    def test_missing_area(self):
        """Test missing area."""
        assert validate_required_fields([], "Body content") is False
    
    def test_empty_body(self):
        """Test empty body."""
        assert validate_required_fields(["area:agent"], "") is False
        assert validate_required_fields(["area:agent"], "   ") is False


class TestValidateTemplateBody:
    """Tests for validate_template_body function."""
    
    @patch('issue_create.Path.exists')
    @patch('builtins.__import__')
    def test_valid_template(self, mock_import, mock_exists):
        """Test valid template body."""
        mock_exists.return_value = True
        
        # Mock yaml module
        mock_yaml = Mock()
        mock_yaml.safe_load.return_value = {
            "body": [
                {"type": "input", "attributes": {"label": "Description", "required": True}},
                {"type": "input", "attributes": {"label": "Steps", "required": False}},
            ]
        }
        
        def import_side_effect(name, *args, **kwargs):
            if name == 'yaml':
                return mock_yaml
            return __import__(name, *args, **kwargs)
        
        mock_import.side_effect = import_side_effect
        
        body = "### Description\nTest\n### Steps\n1. Do this"
        assert validate_template_body("Story", body) is True
    
    @patch('issue_create.Path.exists')
    @patch('builtins.__import__')
    def test_missing_required_section(self, mock_import, mock_exists):
        """Test missing required section."""
        mock_exists.return_value = True
        
        mock_yaml = Mock()
        mock_yaml.safe_load.return_value = {
            "body": [
                {"type": "input", "attributes": {"label": "Description", "required": True}},
            ]
        }
        
        def import_side_effect(name, *args, **kwargs):
            if name == 'yaml':
                return mock_yaml
            return __import__(name, *args, **kwargs)
        
        mock_import.side_effect = import_side_effect
        
        body = "### Steps\n1. Do this"
        assert validate_template_body("Story", body) is False
    
    @patch('issue_create.Path.exists')
    def test_template_not_found(self, mock_exists):
        """Test template not found."""
        mock_exists.return_value = False
        assert validate_template_body("Story", "body") is False


class TestCheckGhCli:
    """Tests for check_gh_cli function."""
    
    @patch('issue_create.run_cmd')
    def test_check_gh_cli_success(self, mock_run_cmd):
        """Test gh CLI check success."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0),  # gh --version
            Mock(returncode=0)   # gh auth status
        ]
        assert check_gh_cli() is True
    
    @patch('issue_create.run_cmd')
    def test_check_gh_cli_not_installed(self, mock_run_cmd):
        """Test gh CLI not installed."""
        mock_run_cmd.side_effect = FileNotFoundError()
        assert check_gh_cli() is False
    
    @patch('issue_create.run_cmd')
    def test_check_gh_cli_not_authenticated(self, mock_run_cmd):
        """Test gh CLI not authenticated."""
        mock_run_cmd.side_effect = [
            Mock(returncode=0),  # gh --version
            Mock(returncode=1)   # gh auth status
        ]
        assert check_gh_cli() is False


class TestGetRepoInfo:
    """Tests for get_repo_info function."""
    
    @patch('issue_create.run_cmd')
    def test_get_repo_info_success(self, mock_run_cmd):
        """Test getting repo info."""
        mock_run_cmd.return_value = Mock(returncode=0, stdout="owner/repo\nowner")
        
        repo, owner = get_repo_info()
        assert repo == "owner/repo"
        assert owner == "owner"
    
    @patch('issue_create.run_cmd')
    def test_get_repo_info_failure(self, mock_run_cmd):
        """Test getting repo info failure."""
        mock_run_cmd.return_value = Mock(returncode=1)
        
        repo, owner = get_repo_info()
        assert repo is None
        assert owner is None


class TestGetProjectId:
    """Tests for get_project_id function."""
    
    @patch('issue_create.run_cmd')
    def test_get_project_id_success(self, mock_run_cmd):
        """Test getting project ID."""
        mock_run_cmd.return_value = Mock(returncode=0, stdout="project-id-123")
        
        result = get_project_id("34", "owner")
        assert result == "project-id-123"
    
    @patch('issue_create.run_cmd')
    def test_get_project_id_failure(self, mock_run_cmd):
        """Test getting project ID failure."""
        mock_run_cmd.return_value = Mock(returncode=1)
        
        result = get_project_id("34", "owner")
        assert result is None


class TestAddToProject:
    """Tests for add_to_project function."""
    
    @patch('issue_create.run_cmd')
    def test_add_to_project_success(self, mock_run_cmd):
        """Test adding to project."""
        mock_run_cmd.return_value = Mock(returncode=0, stdout="item-id-123")
        
        result = add_to_project("34", "owner", "https://github.com/owner/repo/issues/1")
        assert result == "item-id-123"
    
    @patch('issue_create.run_cmd')
    def test_add_to_project_failure(self, mock_run_cmd):
        """Test adding to project failure."""
        mock_run_cmd.return_value = Mock(returncode=1)
        
        result = add_to_project("34", "owner", "https://github.com/owner/repo/issues/1")
        assert result is None


class TestGetProjectFields:
    """Tests for get_project_fields function."""
    
    @patch('issue_create.run_cmd')
    def test_get_project_fields_success(self, mock_run_cmd):
        """Test getting project fields."""
        mock_run_cmd.return_value = Mock(returncode=0, stdout='{"fields": []}')
        
        result = get_project_fields("34", "owner")
        assert result == {"fields": []}
    
    @patch('issue_create.run_cmd')
    def test_get_project_fields_failure(self, mock_run_cmd):
        """Test getting project fields failure."""
        mock_run_cmd.return_value = Mock(returncode=1)
        
        result = get_project_fields("34", "owner")
        assert result is None


class TestSetProjectField:
    """Tests for set_project_field function."""
    
    @patch('issue_create.run_cmd')
    def test_set_project_field_success(self, mock_run_cmd):
        """Test setting project field."""
        mock_run_cmd.return_value = Mock(returncode=0)
        
        field_data = {
            "fields": [
                {"name": "Status", "id": "field-1", "options": [{"name": "Backlog", "id": "opt-1"}]}
            ]
        }
        
        result = set_project_field("project-id", "item-id", "Status", "Backlog", field_data)
        assert result is True
    
    @patch('issue_create.run_cmd')
    def test_set_project_field_not_found(self, mock_run_cmd):
        """Test setting project field not found."""
        mock_run_cmd.return_value = Mock(returncode=1)
        
        field_data = {"fields": []}
        
        result = set_project_field("project-id", "item-id", "Status", "Backlog", field_data)
        assert result is False


class TestMain:
    """Tests for main() function."""
    
    @patch('issue_create.validate_type')
    @patch('issue_create.validate_title')
    @patch('issue_create.validate_areas')
    @patch('issue_create.validate_priority')
    @patch('issue_create.validate_required_fields')
    @patch('issue_create.validate_template_body')
    @patch('issue_create.check_gh_cli')
    @patch('issue_create.run_cmd')
    @patch('issue_create.get_repo_info')
    @patch('issue_create.get_project_id')
    @patch('issue_create.add_to_project')
    @patch('issue_create.get_project_fields')
    @patch('issue_create.set_project_field')
    def test_main_story_success(self, mock_set_field, mock_get_fields, mock_add, mock_get_proj, mock_get_repo, mock_run_cmd, mock_check_gh, mock_validate_template, mock_validate_req, mock_validate_priority, mock_validate_areas, mock_validate_title, mock_validate_type):
        """Test main with Story type success."""
        mock_validate_type.return_value = True
        mock_validate_title.return_value = True
        mock_validate_areas.return_value = True
        mock_validate_priority.return_value = True
        mock_validate_req.return_value = True
        mock_validate_template.return_value = True
        mock_check_gh.return_value = True
        mock_run_cmd.return_value = Mock(returncode=0, stdout="https://github.com/owner/repo/issues/123")
        mock_get_repo.return_value = ("owner/repo", "owner")
        mock_get_proj.return_value = "project-id"
        mock_add.return_value = "item-id"
        mock_get_fields.return_value = {"fields": []}
        mock_set_field.return_value = True
        
        import io
        captured = io.StringIO()
        sys.stdout = captured
        
        test_args = ["issue_create.py", "--type", "Story", "--title", "[#123]: Test", "--body", "### Description\nTest", "--area", "area:agent", "--priority", "High", "--effort", "M"]
        try:
            with patch.object(sys, 'argv', test_args):
                try:
                    main()
                except SystemExit as e:
                    assert e.code == 0
        finally:
            sys.stdout = sys.__stdout__
        
        output = captured.getvalue()
        assert "123" in output
    
    @patch('issue_create.validate_type')
    def test_main_invalid_type(self, mock_validate_type):
        """Test main with invalid type."""
        mock_validate_type.return_value = False
        
        import io
        captured = io.StringIO()
        sys.stderr = captured
        
        test_args = ["issue_create.py", "--type", "Story", "--title", "[#123]: Test", "--body", "body", "--area", "area:agent", "--priority", "High"]
        try:
            with patch.object(sys, 'argv', test_args):
                try:
                    main()
                except SystemExit as e:
                    assert e.code == 1
        finally:
            sys.stderr = sys.__stderr__
    
    @patch('issue_create.validate_type')
    @patch('issue_create.validate_title')
    def test_main_invalid_title(self, mock_validate_title, mock_validate_type):
        """Test main with invalid title."""
        mock_validate_type.return_value = True
        mock_validate_title.return_value = False
        
        import io
        captured = io.StringIO()
        sys.stderr = captured
        
        test_args = ["issue_create.py", "--type", "Story", "--title", "Invalid", "--body", "body", "--area", "area:agent", "--priority", "High"]
        try:
            with patch.object(sys, 'argv', test_args):
                try:
                    main()
                except SystemExit as e:
                    assert e.code == 1
        finally:
            sys.stderr = sys.__stderr__


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
