#!/usr/bin/env python3
"""
Unit tests for validate_sop.py
"""

import pytest
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch, MagicMock

# Add parent directory to path for imports
import sys
sys.path.insert(0, str(Path(__file__).parent.parent))

from validate_sop import SOPValidator, main


class TestSOPValidator:
    """Tests for SOPValidator class."""
    
    def test_validate_valid_sop(self, tmp_path):
        """Test validating a valid SOP file."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Steps
### 1. Do something
Run the command.

**Constraints:** Must run in order.

### 2. Verify
Check the output.

**Constraints:** Must pass validation.

## Validation
Run tests.

## Rollback
Revert changes.

## Examples
Example usage.

## Troubleshooting
Common issues.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is True
    
    def test_validate_missing_overview(self, tmp_path):
        """Test SOP without Overview section."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Steps
### 1. Do something
Run the command.

**Constraints:** Must run in order.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is False
    
    def test_validate_missing_parameters(self, tmp_path):
        """Test SOP without Parameters section."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Steps
### 1. Do something
Run the command.

**Constraints:** Must run in order.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is False
    
    def test_validate_missing_steps(self, tmp_path):
        """Test SOP without Steps section."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is False
    
    def test_validate_invalid_filename(self, tmp_path):
        """Test SOP with invalid filename."""
        sop_file = tmp_path / "test.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Steps
### 1. Do something
Run the command.

**Constraints:** Must run in order.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is False
    
    def test_validate_empty_file(self, tmp_path):
        """Test empty SOP file."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("")
        validator = SOPValidator(sop_file)
        assert validator.validate() is False
    
    def test_validate_no_steps_in_procedure(self, tmp_path):
        """Test SOP with Steps section but no numbered steps."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Steps
Do something.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is False
    
    def test_validate_references_optional(self, tmp_path):
        """Test SOP without References section (optional)."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Steps
### 1. Do something
Run the command.

**Constraints:** Must run in order.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is True
    
    def test_validate_prerequisites_optional(self, tmp_path):
        """Test SOP without Prerequisites section (optional)."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("""# Test SOP

## Overview
This is a test SOP.

## Parameters

### param1
Description of param1.

Constraints for parameter acquisition: Must be provided.

## Steps
### 1. Do something
Run the command.

**Constraints:** Must run in order.

## Validation
Run tests.

## Rollback
Revert changes.
""")
        validator = SOPValidator(sop_file)
        assert validator.validate() is True


class TestValidateSOPMain:
    """Tests for main() function."""
    
    @patch('validate_sop.SOPValidator')
    def test_main_valid(self, mock_validator_class, monkeypatch, tmp_path):
        """Test main with valid SOP."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("# Test SOP\n\n## Overview\nTest\n\n## Parameters\n\n### p1\nDesc\n\nConstraints for parameter acquisition: Must be provided.\n\n## Steps\n### 1. Step\nDo it.\n\n**Constraints:** Must run.\n\n## Validation\nTest.\n\n## Rollback\nRevert.\n")
        
        mock_validator = Mock()
        mock_validator.validate.return_value = True
        mock_validator_class.return_value = mock_validator
        
        monkeypatch.setattr(sys, 'argv', ['validate_sop.py', str(sop_file)])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 0
    
    @patch('validate_sop.SOPValidator')
    def test_main_invalid(self, mock_validator_class, monkeypatch, tmp_path):
        """Test main with invalid SOP."""
        sop_file = tmp_path / "test.sop.md"
        sop_file.write_text("# Test SOP\n\n## Overview\nTest\n")
        
        mock_validator = Mock()
        mock_validator.validate.return_value = False
        mock_validator_class.return_value = mock_validator
        
        monkeypatch.setattr(sys, 'argv', ['validate_sop.py', str(sop_file)])
        
        with pytest.raises(SystemExit) as exc_info:
            main()
        assert exc_info.value.code == 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
