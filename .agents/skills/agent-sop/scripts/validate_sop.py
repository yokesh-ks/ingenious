#!/usr/bin/env python3
"""
Validate Agent SOP structure
Usage: validate_sop.py <path-to-sop.md>
"""

import argparse
import re
import sys
from pathlib import Path


class SOPValidator:
    """Validates an SOP file against the required structure."""
    
    def __init__(self, sop_file: Path):
        self.sop_file = sop_file
        self.content = sop_file.read_text()
        self.errors = 0
        self.warnings = 0
    
    def ok(self, msg: str) -> None:
        print(f"  ✅ {msg}")
    
    def warn(self, msg: str) -> None:
        print(f"  ⚠️  {msg}")
        self.warnings += 1
    
    def fail(self, msg: str) -> None:
        print(f"  ❌ {msg}")
        self.errors += 1
    
    def check_extension(self) -> bool:
        """Check file uses .sop.md extension."""
        if self.sop_file.suffix == ".md" and self.sop_file.stem.endswith(".sop"):
            self.ok("File uses .sop.md extension")
            return True
        else:
            self.fail("File must use .sop.md extension")
            return False
    
    def check_section(self, section_name: str, pattern: str) -> bool:
        """Check if a required section exists."""
        if re.search(pattern, self.content, re.MULTILINE):
            self.ok(f"Section present: {section_name}")
            return True
        else:
            self.fail(f"Missing required section: {section_name}")
            return False
    
    def check_parameters_constraints(self) -> bool:
        """Check Parameters section has constraints."""
        if not re.search(r"^## Parameters", self.content, re.MULTILINE):
            return True  # Already checked in check_section
        
        # Find Parameters section and check for constraints
        params_match = re.search(r"^## Parameters\n(.*?)(?=\n## |\Z)", self.content, re.MULTILINE | re.DOTALL)
        if params_match:
            params_content = params_match.group(1)
            if "Constraints for parameter acquisition" in params_content:
                self.ok("Parameter constraints present")
                return True
            else:
                self.fail("Parameters section missing 'Constraints for parameter acquisition'")
                return False
        return False
    
    def check_parameters_blank_line(self) -> bool:
        """Check Parameters section has blank line after heading."""
        lines = self.content.split('\n')
        for i, line in enumerate(lines):
            if line.strip() == "## Parameters":
                if i + 1 < len(lines) and lines[i + 1].strip() == "":
                    self.ok("Blank line after Parameters heading")
                    return True
                else:
                    self.fail("Parameters section must have blank line after heading")
                    return False
        return False
    
    def check_numbered_steps(self) -> bool:
        """Check for numbered steps (### 1. Step Name)."""
        if re.search(r"^### \d+\.", self.content, re.MULTILINE):
            self.ok("Numbered steps present")
            return True
        else:
            self.fail("No numbered steps found (format: ### 1. Step Name)")
            return False
    
    def check_constraints_sections(self) -> bool:
        """Check for **Constraints:** sections in steps."""
        if re.search(r"\*\*Constraints:\*\*", self.content):
            self.ok("Constraints sections present")
            return True
        else:
            self.fail("No Constraints sections found in steps")
            return False
    
    def check_rfc2119_keywords(self) -> bool:
        """Check for RFC 2119 keywords."""
        if re.search(r"You (MUST|SHOULD|MAY)\b", self.content):
            self.ok("RFC 2119 keywords present")
            return True
        else:
            self.warn("No RFC 2119 keywords found (MUST, SHOULD, MAY)")
            return True  # Warning only
    
    def check_negative_constraints_context(self) -> bool:
        """Check negative constraints have context."""
        negative_constraints = re.findall(r"You (MUST NOT|SHOULD NOT)\b.*", self.content)
        for constraint in negative_constraints:
            if not re.search(r"because|since|as|to avoid", constraint, re.IGNORECASE):
                self.warn("Negative constraints found without context (add 'because', 'since', etc.)")
                return True
        return True
    
    def check_recommended_sections(self) -> bool:
        """Check for recommended sections."""
        if not re.search(r"^## Examples", self.content, re.MULTILINE):
            self.warn("Recommended section missing: Examples")
        
        if not re.search(r"^## Troubleshooting", self.content, re.MULTILINE):
            self.warn("Recommended section missing: Troubleshooting")
        return True
    
    def validate(self) -> bool:
        """Run all validation checks."""
        print(f"Validating: {self.sop_file}")
        print()
        
        all_valid = True
        
        # Check file extension
        if not self.check_extension():
            all_valid = False
        
        # Check required sections
        required_sections = [
            ("Title (H1)", r"^# "),
            ("Overview", r"^## Overview"),
            ("Parameters", r"^## Parameters"),
            ("Steps", r"^## Steps"),
        ]
        
        for section_name, pattern in required_sections:
            if not self.check_section(section_name, pattern):
                all_valid = False
        
        # Check Parameters section details
        if not self.check_parameters_constraints():
            all_valid = False
        
        if not self.check_parameters_blank_line():
            all_valid = False
        
        # Check numbered steps
        if not self.check_numbered_steps():
            all_valid = False
        
        # Check Constraints sections
        if not self.check_constraints_sections():
            all_valid = False
        
        # Check RFC 2119 keywords (warning only)
        self.check_rfc2119_keywords()
        
        # Check negative constraints context (warning only)
        self.check_negative_constraints_context()
        
        # Check recommended sections (warnings only)
        self.check_recommended_sections()
        
        print()
        print("Validation complete:")
        print(f"  Errors: {self.errors}")
        print(f"  Warnings: {self.warnings}")
        
        return self.errors == 0


def main():
    parser = argparse.ArgumentParser(description="Validate Agent SOP structure")
    parser.add_argument("sop_file", type=Path, help="Path to SOP file (.sop.md)")
    args = parser.parse_args()
    
    if not args.sop_file.exists():
        print(f"❌ File not found: {args.sop_file}")
        sys.exit(1)
    
    validator = SOPValidator(args.sop_file)
    success = validator.validate()
    
    sys.exit(0 if success else 1)


if __name__ == "__main__":
    main()