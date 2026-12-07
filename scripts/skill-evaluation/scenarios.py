"""Scenario loading and management for skill evaluation."""

from pathlib import Path
from typing import List, Dict, Any, Optional
import yaml

from runner import Scenario
from criteria import EvaluationCriterion


class ScenarioLoader:
    """Loads evaluation scenarios from YAML files."""
    
    def __init__(self, scenarios_dir: Path):
        self.scenarios_dir = scenarios_dir
    
    def load_all(self) -> List[Scenario]:
        """Load all scenarios from the scenarios directory."""
        scenarios = []
        
        if not self.scenarios_dir.exists():
            return scenarios
        
        for category_dir in self.scenarios_dir.iterdir():
            if not category_dir.is_dir():
                continue
            category = category_dir.name
            for scenario_file in category_dir.glob("*.yaml"):
                try:
                    scenario = self._load_scenario(scenario_file, category)
                    scenarios.append(scenario)
                except Exception as e:
                    print(f"Warning: Failed to load {scenario_file}: {e}")
        
        return scenarios
    
    def _load_scenario(self, file_path: Path, category: str) -> Scenario:
        """Load a single scenario from a YAML file."""
        data = yaml.safe_load(file_path.read_text())
        
        # Validate required fields
        required = ["name", "description", "criterion"]
        for field in required:
            if field not in data:
                raise ValueError(f"Missing required field '{field}' in {file_path}")
        
        return Scenario(
            name=data["name"],
            description=data["description"],
            category=category,
            criterion=EvaluationCriterion(data["criterion"]),
            inputs=data.get("inputs", {}),
            expected=data.get("expected", {}),
            tags=data.get("tags", [])
        )
    
    def load_category(self, category: str) -> List[Scenario]:
        """Load scenarios from a specific category directory."""
        category_dir = self.scenarios_dir / category
        if not category_dir.exists():
            return []
        
        scenarios = []
        for scenario_file in category_dir.glob("*.yaml"):
            try:
                scenario = self._load_scenario(scenario_file, category)
                scenarios.append(scenario)
            except Exception as e:
                print(f"Warning: Failed to load {scenario_file}: {e}")
        
        return scenarios


def load_scenarios(scenarios_dir: Path) -> List[Scenario]:
    """Convenience function to load all scenarios from a directory."""
    loader = ScenarioLoader(scenarios_dir)
    return loader.load_all()


def create_scenario_template(
    name: str,
    description: str,
    category: str,
    criterion: EvaluationCriterion,
    outputs_dir: Path
) -> Path:
    """Create a template scenario YAML file."""
    outputs_dir.mkdir(parents=True, exist_ok=True)
    category_dir = outputs_dir / category
    category_dir.mkdir(exist_ok=True)
    
    template = {
        "name": name,
        "description": description,
        "criterion": criterion.value,
        "inputs": {
            "args": [],
            "env": {},
            "stdin": None,
            "files": {},
            "timeout": 30
        },
        "expected": {
            "exit_code": 0,
            "stdout_contains": [],
            "stderr_contains": [],
            "files_created": {},
            "side_effects": []
        },
        "tags": []
    }
    
    file_path = category_dir / f"{name}.yaml"
    file_path.write_text(yaml.dump(template, sort_keys=False))
    return file_path


def create_default_scenario_structure(skill_name: str, base_dir: Path) -> Dict[str, Path]:
    """Create the default evaluation directory structure for a skill."""
    eval_dir = base_dir / "evaluations"
    eval_dir.mkdir(exist_ok=True)
    
    # Create criteria.yaml
    criteria_file = eval_dir / "criteria.yaml"
    if not criteria_file.exists():
        criteria_template = {
            "skill_name": skill_name,
            "criteria": [
                {"criterion": "correctness", "name": "Functional Correctness", "description": "Skill produces expected output for all valid inputs", "weight": 2.0, "threshold": 0.9, "tags": ["functional", "required"]},
                {"criterion": "completeness", "name": "Input Coverage", "description": "Skill handles all documented input variations and options", "weight": 1.5, "threshold": 0.8, "tags": ["functional", "coverage"]},
                {"criterion": "robustness", "name": "Error Handling", "description": "Skill gracefully handles invalid, malformed, or missing inputs", "weight": 1.5, "threshold": 0.8, "tags": ["error-handling", "required"]},
                {"criterion": "idempotency", "name": "Idempotency", "description": "Repeated executions with same input produce identical results", "weight": 1.0, "threshold": 0.9, "tags": ["reliability"]},
                {"criterion": "performance", "name": "Performance", "description": "Skill completes within acceptable time limits for typical inputs", "weight": 1.0, "threshold": 0.7, "tags": ["performance"]},
                {"criterion": "safety", "name": "Safety", "description": "Skill has no unintended side effects; destructive ops require confirmation", "weight": 2.0, "threshold": 1.0, "tags": ["safety", "required"]},
                {"criterion": "usability", "name": "Usability", "description": "Skill has clear help, error messages, and intuitive interface", "weight": 1.0, "threshold": 0.7, "tags": ["ux"]},
                {"criterion": "documentation", "name": "Documentation Quality", "description": "SKILL.md is complete, accurate, and follows standards", "weight": 1.0, "threshold": 0.8, "tags": ["docs"]}
            ],
            "custom_criteria": []
        }
        criteria_file.write_text(yaml.dump(criteria_template, sort_keys=False))
    
    # Create scenario directories
    categories = ["success", "failure", "edge"]
    scenario_dirs = {}
    for cat in categories:
        cat_dir = eval_dir / "scenarios" / cat
        cat_dir.mkdir(parents=True, exist_ok=True)
        scenario_dirs[cat] = cat_dir
    
    # Create results directory
    results_dir = eval_dir / "results"
    results_dir.mkdir(exist_ok=True)
    
    return {
        "criteria": criteria_file,
        "scenarios": eval_dir / "scenarios",
        "results": results_dir,
        **scenario_dirs
    }