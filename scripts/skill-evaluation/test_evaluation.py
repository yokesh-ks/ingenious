"""Tests for the evaluation framework."""

import pytest
import tempfile
from pathlib import Path

from criteria import (
    EvaluationCriterion, CriterionDefinition, EvaluationCriteria,
    EvaluationResult
)
from runner import EvaluationRunner, Scenario, EvaluationReport, create_default_scenarios
from scenarios import ScenarioLoader, create_default_scenario_structure


class TestEvaluationCriteria:
    """Tests for evaluation criteria definitions."""
    
    def test_default_criteria_exist(self):
        """Test that all 8 default criteria are defined."""
        criteria = EvaluationCriteria(skill_name="test")
        default_criteria = criteria.criteria
        assert len(default_criteria) == 8
        criterion_names = {c.criterion.value for c in default_criteria}
        expected = {
            "correctness",
            "completeness",
            "robustness",
            "idempotency",
            "performance",
            "safety",
            "usability",
            "documentation"
        }
        assert criterion_names == expected
    
    def test_criterion_definition(self):
        """Test creating a custom criterion definition."""
        definition = CriterionDefinition(
            criterion=EvaluationCriterion.CORRECTNESS,
            name="Custom Correctness",
            description="Custom clarity check",
            weight=1.5,
            threshold=0.8
        )
        assert definition.weight == 1.5
        assert definition.threshold == 0.8
    
    def test_evaluation_criteria_creation(self):
        """Test creating EvaluationCriteria with custom definitions."""
        custom = [
            CriterionDefinition(
                criterion=EvaluationCriterion.CORRECTNESS,
                name="Custom Correctness",
                description="Custom",
                weight=2.0
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.ROBUSTNESS,
                name="Custom Robustness",
                description="Custom",
                weight=1.0
            ),
        ]
        criteria = EvaluationCriteria(skill_name="test", criteria=custom)
        assert len(criteria.criteria) == 2
        assert criteria.get_weights()[EvaluationCriterion.CORRECTNESS] == 2.0
    
    def test_evaluation_result(self):
        """Test EvaluationResult creation and scoring."""
        result = EvaluationResult(
            criterion=EvaluationCriterion.CORRECTNESS,
            score=0.9,
            passed=True,
            details="Clear instructions",
            evidence={"examples": True, "prerequisites": True}
        )
        assert result.passed is True
        assert result.score == 0.9
    
    def test_evaluation_result_failure(self):
        """Test EvaluationResult for failing criterion."""
        result = EvaluationResult(
            criterion=EvaluationCriterion.ROBUSTNESS,
            score=0.4,
            passed=False,
            details="Missing error handling",
            evidence={"try_except": False, "validation": False}
        )
        assert result.passed is False
        assert result.score == 0.4


class TestScenario:
    """Tests for Scenario dataclass."""
    
    def test_scenario_creation(self):
        """Test creating a scenario."""
        scenario = Scenario(
            name="test_scenario",
            category="success",
            description="Test scenario",
            criterion=EvaluationCriterion.CORRECTNESS,
            inputs={"args": ["--test"]},
            expected={"exit_code": 0, "stdout_contains": ["success"]},
            tags=["basic"]
        )
        assert scenario.name == "test_scenario"
        assert scenario.category == "success"
        assert scenario.criterion == EvaluationCriterion.CORRECTNESS
    
    def test_scenario_defaults(self):
        """Test scenario with defaults."""
        scenario = Scenario(
            name="minimal",
            category="success",
            description="Minimal scenario",
            criterion=EvaluationCriterion.CORRECTNESS,
            inputs={}
        )
        assert scenario.expected == {}
        assert scenario.tags == []


class TestEvaluationRunner:
    """Tests for EvaluationRunner."""
    
    def test_runner_creation(self, tmp_path):
        """Test creating a runner."""
        script = tmp_path / "test_skill.py"
        script.write_text("#!/usr/bin/env python3\nprint('hello')")
        
        runner = EvaluationRunner(skill_name="test-skill", script_path=script)
        assert runner.skill_name == "test-skill"
        assert runner.criteria is not None
    
    def test_runner_with_custom_criteria(self, tmp_path):
        """Test runner with custom criteria."""
        script = tmp_path / "test_skill.py"
        script.write_text("#!/usr/bin/env python3\nprint('hello')")
        
        custom = [CriterionDefinition(EvaluationCriterion.CORRECTNESS, name="Custom", description="Custom", weight=2.0)]
        criteria = EvaluationCriteria(skill_name="test", criteria=custom)
        runner = EvaluationRunner(skill_name="test-skill", script_path=script, criteria=criteria)
        assert runner.criteria.get_weights()[EvaluationCriterion.CORRECTNESS] == 2.0
    
    def test_run_basic_scenario(self, tmp_path):
        """Test running a basic scenario."""
        script = tmp_path / "test_skill.py"
        script.write_text("""#!/usr/bin/env python3
import sys
print("hello world")
sys.exit(0)
""")
        script.chmod(0o755)
        
        runner = EvaluationRunner(skill_name="test-skill", script_path=script)
        
        scenario = Scenario(
            name="basic",
            category="success",
            description="Basic test",
            criterion=EvaluationCriterion.CORRECTNESS,
            inputs={"args": []},
            expected={"exit_code": 0, "stdout_contains": ["hello world"]}
        )
        runner.add_scenario(scenario)
        
        report = runner.run()
        
        assert report.total_scenarios == 1
        assert report.passed == 1
        assert report.failed == 0
        assert report.overall_score > 0
    
    def test_run_failing_scenario(self, tmp_path):
        """Test running a scenario that fails."""
        script = tmp_path / "test_skill.py"
        script.write_text("""#!/usr/bin/env python3
import sys
print("error")
sys.exit(1)
""")
        script.chmod(0o755)
        
        runner = EvaluationRunner(skill_name="test-skill", script_path=script)
        
        scenario = Scenario(
            name="fail",
            category="failure",
            description="Should fail",
            criterion=EvaluationCriterion.CORRECTNESS,
            inputs={"args": []},
            expected={"exit_code": 0, "stdout_contains": ["success"]}
        )
        runner.add_scenario(scenario)
        
        report = runner.run()
        
        assert report.total_scenarios == 1
        assert report.failed == 1
        assert report.overall_score < 1.0
    
    def test_custom_executor(self, tmp_path):
        """Test using a custom executor."""
        script = tmp_path / "test_skill.py"
        script.write_text("#!/usr/bin/env python3\nprint('hello')")
        
        runner = EvaluationRunner(skill_name="test-skill", script_path=script)
        
        def custom_executor(scenario):
            return EvaluationResult(
                criterion=EvaluationCriterion.CORRECTNESS,
                score=1.0,
                passed=True,
                details="Custom executor",
                evidence={}
            )
        
        runner.set_executor(custom_executor)
        
        scenario = Scenario(
            name="custom",
            category="success",
            description="Custom executor test",
            criterion=EvaluationCriterion.CORRECTNESS,
            inputs={}
        )
        runner.add_scenario(scenario)
        
        report = runner.run()
        
        assert report.passed == 1
        # The criteria_results contains aggregated results, not individual scenario results
        # The custom executor's details are in the scenario result
        assert report.scenario_results[0].result.details == "Custom executor"


class TestScenarioLoader:
    """Tests for ScenarioLoader."""
    
    def test_load_scenarios_from_yaml(self, tmp_path: Path):
        """Test loading scenarios from YAML file."""
        # Create the directory structure that ScenarioLoader expects
        eval_dir = tmp_path / "evaluations" / "scenarios"
        success_dir = eval_dir / "success"
        failure_dir = eval_dir / "failure"
        success_dir.mkdir(parents=True)
        failure_dir.mkdir(parents=True)
        
        # Create scenario files
        (success_dir / "test_success.yaml").write_text("""
name: test_success
description: "A success scenario"
criterion: "correctness"
inputs:
  args: ["--test"]
expected:
  exit_code: 0
  stdout_contains: ["success"]
tags: ["basic"]
""")
        
        (failure_dir / "test_failure.yaml").write_text("""
name: test_failure
description: "A failure scenario"
criterion: "robustness"
inputs:
  args: ["--bad"]
expected:
  exit_code: 1
  stderr_contains: ["error"]
tags: ["error"]
""")
        
        loader = ScenarioLoader(eval_dir)
        scenarios = loader.load_all()
        
        assert len(scenarios) == 2
        assert scenarios[0].name == "test_success"
        assert scenarios[0].category == "success"
        assert scenarios[1].name == "test_failure"
        assert scenarios[1].category == "failure"
    
    def test_load_scenarios_from_directory(self, tmp_path: Path):
        """Test loading scenarios from directory structure."""
        # Create directory structure
        eval_dir = tmp_path / "evaluations" / "scenarios"
        success_dir = eval_dir / "success"
        failure_dir = eval_dir / "failure"
        edge_dir = eval_dir / "edge"
        success_dir.mkdir(parents=True)
        failure_dir.mkdir(parents=True)
        edge_dir.mkdir(parents=True)
        
        # Create scenario files
        (success_dir / "basic.yaml").write_text("""
name: basic_success
description: "Basic success"
criterion: "correctness"
inputs: {}
expected:
  exit_code: 0
  stdout_contains: ["ok"]
""")
        
        (failure_dir / "error.yaml").write_text("""
name: basic_error
description: "Basic error"
criterion: "robustness"
inputs: {}
expected:
  exit_code: 1
  stderr_contains: ["error"]
""")
        
        loader = ScenarioLoader(eval_dir)
        scenarios = loader.load_all()
        
        assert len(scenarios) == 2
        categories = {s.category for s in scenarios}
        assert categories == {"success", "failure"}
    
    def test_create_default_scenario_structure(self, tmp_path: Path):
        """Test creating default scenario structure."""
        result = create_default_scenario_structure("test-skill", tmp_path)
        
        # Check directories created
        assert (tmp_path / "evaluations" / "scenarios" / "success").exists()
        assert (tmp_path / "evaluations" / "scenarios" / "failure").exists()
        assert (tmp_path / "evaluations" / "scenarios" / "edge").exists()
        
        # Check criteria file created
        assert (tmp_path / "evaluations" / "criteria.yaml").exists()
        
        # Check results directory
        assert (tmp_path / "evaluations" / "results").exists()


class TestEvaluationReport:
    """Tests for EvaluationReport."""
    
    def test_report_creation(self):
        """Test creating an evaluation report."""
        from runner import EvaluationResult
        
        results = [
            EvaluationResult(
                criterion=EvaluationCriterion.CORRECTNESS,
                score=0.9,
                passed=True,
                details="Good",
                evidence={}
            ),
            EvaluationResult(
                criterion=EvaluationCriterion.ROBUSTNESS,
                score=0.5,
                passed=False,
                details="Poor",
                evidence={}
            ),
        ]
        
        report = EvaluationReport(
            skill_name="test-skill",
            timestamp="2024-01-01T00:00:00",
            total_scenarios=5,
            passed=4,
            failed=1,
            errors=0,
            skipped=0,
            criteria_results={
                EvaluationCriterion.CORRECTNESS: results[0],
                EvaluationCriterion.ROBUSTNESS: results[1]
            },
            scenario_results=[],
            overall_score=0.7,
            passed_overall=False
        )
        
        assert report.overall_score == 0.7
        assert report.passed_overall is False
        assert report.total_scenarios == 5
        assert report.passed == 4
    
    def test_report_to_dict(self):
        """Test report serialization."""
        from runner import EvaluationResult
        
        results = [
            EvaluationResult(
                criterion=EvaluationCriterion.CORRECTNESS,
                score=1.0,
                passed=True,
                details="Perfect",
                evidence={"examples": True}
            ),
        ]
        
        report = EvaluationReport(
            skill_name="test-skill",
            timestamp="2024-01-01T00:00:00",
            total_scenarios=1,
            passed=1,
            failed=0,
            errors=0,
            skipped=0,
            criteria_results={EvaluationCriterion.CORRECTNESS: results[0]},
            scenario_results=[],
            overall_score=1.0,
            passed_overall=True
        )
        
        data = report.to_dict()
        assert data["skill_name"] == "test-skill"
        assert data["overall_score"] == 1.0
        assert data["passed_overall"] is True
        assert len(data["criteria_results"]) == 1
        assert data["criteria_results"][0]["criterion"] == "correctness"