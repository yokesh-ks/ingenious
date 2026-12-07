"""Evaluation runner for executing skill evaluation scenarios."""

import subprocess
import sys
import time
import tempfile
from pathlib import Path
from typing import Dict, List, Optional, Any, Callable
from dataclasses import dataclass, field
from enum import Enum
import yaml

from criteria import EvaluationCriteria, EvaluationResult, EvaluationCriterion, CriterionDefinition


class ScenarioStatus(Enum):
    """Status of a scenario execution."""
    PENDING = "pending"
    RUNNING = "running"
    PASSED = "passed"
    FAILED = "failed"
    ERROR = "error"
    SKIPPED = "skipped"


@dataclass
class Scenario:
    """A single evaluation scenario."""
    name: str
    description: str
    category: str  # success, failure, edge
    criterion: EvaluationCriterion
    inputs: Dict[str, Any] = field(default_factory=dict)
    expected: Dict[str, Any] = field(default_factory=dict)
    setup: Optional[Callable] = None
    teardown: Optional[Callable] = None
    tags: List[str] = field(default_factory=list)
    status: ScenarioStatus = ScenarioStatus.PENDING
    result: Optional[EvaluationResult] = None
    error: Optional[str] = None
    duration_ms: float = 0.0


@dataclass
class EvaluationReport:
    """Complete evaluation report for a skill."""
    skill_name: str
    timestamp: str
    total_scenarios: int
    passed: int
    failed: int
    errors: int
    skipped: int
    criteria_results: Dict[EvaluationCriterion, EvaluationResult]
    scenario_results: List[Scenario]
    overall_score: float
    passed_overall: bool
    
    def to_dict(self) -> Dict[str, Any]:
        """Serialize report to dictionary."""
        return {
            "skill_name": self.skill_name,
            "timestamp": self.timestamp,
            "total_scenarios": self.total_scenarios,
            "passed": self.passed,
            "failed": self.failed,
            "errors": self.errors,
            "skipped": self.skipped,
            "criteria_results": [
                {
                    "criterion": c.value,
                    "score": r.score,
                    "passed": r.passed,
                    "details": r.details,
                    "evidence": r.evidence
                }
                for c, r in self.criteria_results.items()
            ],
            "scenario_results": [
                {
                    "name": s.name,
                    "category": s.category,
                    "criterion": s.criterion.value,
                    "status": s.status.value,
                    "duration_ms": s.duration_ms,
                    "error": s.error
                }
                for s in self.scenario_results
            ],
            "overall_score": self.overall_score,
            "passed_overall": self.passed_overall
        }


class EvaluationRunner:
    """Runs evaluation scenarios for a skill."""
    
    def __init__(
        self,
        skill_name: str,
        script_path: Path,
        criteria: EvaluationCriteria = None,
        working_dir: Path = None
    ):
        self.skill_name = skill_name
        self.script_path = script_path
        self.criteria = criteria or EvaluationCriteria(skill_name=skill_name)
        self.working_dir = working_dir or Path.cwd()
        self.scenarios: List[Scenario] = []
        self._executor = self._default_executor
    
    def _default_executor(self, scenario: Scenario) -> EvaluationResult:
        """Default executor that runs the skill script."""
        args = scenario.inputs.get("args", [])
        env = scenario.inputs.get("env", {})
        input_data = scenario.inputs.get("stdin")
        
        test_env = {**__import__("os").environ}
        test_env.update(env)
        
        # Create temp files if specified
        temp_files = scenario.inputs.get("files", {})
        temp_dir = None
        if temp_files:
            temp_dir = Path(tempfile.mkdtemp(prefix=f"eval-{self.skill_name}-"))
            for fname, content in temp_files.items():
                (temp_dir / fname).write_text(content)
            # Adjust args to use temp dir
            args = [a.replace("{temp_dir}", str(temp_dir)) for a in args]
        
        start = time.perf_counter()
        try:
            result = subprocess.run(
                [sys.executable, str(self.script_path)] + args,
                capture_output=True,
                text=True,
                env=test_env,
                cwd=self.working_dir,
                input=input_data,
                timeout=scenario.inputs.get("timeout", 30)
            )
            duration_ms = (time.perf_counter() - start) * 1000
            
            # Evaluate against expected
            score = 1.0
            details = []
            
            # Check exit code
            expected_code = scenario.expected.get("exit_code", 0)
            if result.returncode != expected_code:
                score *= 0.5
                details.append(f"Exit code: expected {expected_code}, got {result.returncode}")
            
            # Check stdout
            expected_stdout = scenario.expected.get("stdout_contains", [])
            for exp in expected_stdout:
                if exp not in result.stdout:
                    score *= 0.7
                    details.append(f"Missing in stdout: {exp}")
            
            # Check stderr
            expected_stderr = scenario.expected.get("stderr_contains", [])
            for exp in expected_stderr:
                if exp not in result.stderr:
                    score *= 0.7
                    details.append(f"Missing in stderr: {exp}")
            
            # Check files created
            expected_files = scenario.expected.get("files_created", {})
            for fname, expected_content in expected_files.items():
                fpath = (temp_dir or self.working_dir) / fname
                if not fpath.exists():
                    score *= 0.5
                    details.append(f"Missing file: {fname}")
                elif expected_content and fpath.read_text() != expected_content:
                    score *= 0.7
                    details.append(f"File content mismatch: {fname}")
            
            passed = score >= self.criteria.get_thresholds().get(scenario.criterion, 0.8)
            
            return EvaluationResult(
                criterion=scenario.criterion,
                score=score,
                passed=passed,
                details="; ".join(details) if details else "All checks passed",
                evidence={
                    "exit_code": result.returncode,
                    "stdout": result.stdout,
                    "stderr": result.stderr,
                    "duration_ms": duration_ms
                }
            )
        except subprocess.TimeoutExpired:
            duration_ms = (time.perf_counter() - start) * 1000
            return EvaluationResult(
                criterion=scenario.criterion,
                score=0.0,
                passed=False,
                details=f"Timeout after {scenario.inputs.get('timeout', 30)}s",
                evidence={"duration_ms": duration_ms}
            )
        except Exception as e:
            duration_ms = (time.perf_counter() - start) * 1000
            return EvaluationResult(
                criterion=scenario.criterion,
                score=0.0,
                passed=False,
                details=f"Execution error: {e}",
                evidence={"error": str(e), "duration_ms": duration_ms}
            )
        finally:
            if temp_dir and temp_dir.exists():
                import shutil
                shutil.rmtree(temp_dir, ignore_errors=True)
    
    def set_executor(self, executor: Callable[[Scenario], EvaluationResult]) -> None:
        """Set a custom executor function."""
        self._executor = executor
    
    def add_scenario(self, scenario: Scenario) -> None:
        """Add a scenario to the evaluation suite."""
        self.scenarios.append(scenario)
    
    def add_scenarios(self, scenarios: List[Scenario]) -> None:
        """Add multiple scenarios."""
        self.scenarios.extend(scenarios)
    
    def load_scenarios_from_dir(self, scenarios_dir: Path) -> None:
        """Load scenarios from YAML files in a directory."""
        for category_dir in scenarios_dir.iterdir():
            if not category_dir.is_dir():
                continue
            category = category_dir.name
            for scenario_file in category_dir.glob("*.yaml"):
                data = yaml.safe_load(scenario_file.read_text())
                scenario = Scenario(
                    name=data["name"],
                    description=data["description"],
                    category=category,
                    criterion=EvaluationCriterion(data["criterion"]),
                    inputs=data.get("inputs", {}),
                    expected=data.get("expected", {}),
                    tags=data.get("tags", [])
                )
                self.add_scenario(scenario)
    
    def run(self, scenario_filter: Optional[List[str]] = None) -> EvaluationReport:
        """Run all scenarios and generate report."""
        import datetime
        
        scenarios_to_run = self.scenarios
        if scenario_filter:
            scenarios_to_run = [s for s in self.scenarios if s.name in scenario_filter]
        
        criteria_results: Dict[EvaluationCriterion, EvaluationResult] = {}
        criterion_scores: Dict[EvaluationCriterion, List[float]] = {}
        
        for scenario in scenarios_to_run:
            scenario.status = ScenarioStatus.RUNNING
            start = time.perf_counter()
            
            try:
                # Run setup if provided
                if scenario.setup:
                    scenario.setup()
                
                # Execute scenario
                result = self._executor(scenario)
                scenario.result = result
                scenario.duration_ms = (time.perf_counter() - start) * 1000
                
                if result.passed:
                    scenario.status = ScenarioStatus.PASSED
                else:
                    scenario.status = ScenarioStatus.FAILED
                
                # Aggregate by criterion
                if scenario.criterion not in criterion_scores:
                    criterion_scores[scenario.criterion] = []
                criterion_scores[scenario.criterion].append(result.score)
                
            except Exception as e:
                scenario.status = ScenarioStatus.ERROR
                scenario.error = str(e)
                scenario.duration_ms = (time.perf_counter() - start) * 1000
            finally:
                # Run teardown if provided
                if scenario.teardown:
                    try:
                        scenario.teardown()
                    except Exception:
                        pass
        
        # Compute criterion-level results
        for criterion, scores in criterion_scores.items():
            avg_score = sum(scores) / len(scores)
            threshold = self.criteria.get_thresholds().get(criterion, 0.8)
            criteria_results[criterion] = EvaluationResult(
                criterion=criterion,
                score=avg_score,
                passed=avg_score >= threshold,
                details=f"Average score across {len(scores)} scenarios: {avg_score:.2f}",
                evidence={"scenario_scores": scores, "threshold": threshold}
            )
        
        # Overall score (weighted average)
        weights = self.criteria.get_weights()
        total_weight = sum(weights.values())
        weighted_sum = sum(
            criteria_results[c].score * weights.get(c, 1.0)
            for c in criteria_results
        )
        overall_score = weighted_sum / total_weight if total_weight > 0 else 0.0
        
        # Overall pass: all required criteria must pass
        required_criteria = [
            c for c in self.criteria.all_criteria()
            if "required" in c.tags
        ]
        passed_overall = all(
            criteria_results.get(c.criterion, EvaluationResult(
                criterion=c.criterion, score=0, passed=False, details=""
            )).passed
            for c in required_criteria
        )
        
        return EvaluationReport(
            skill_name=self.skill_name,
            timestamp=datetime.datetime.now().isoformat(),
            total_scenarios=len(scenarios_to_run),
            passed=sum(1 for s in scenarios_to_run if s.status == ScenarioStatus.PASSED),
            failed=sum(1 for s in scenarios_to_run if s.status == ScenarioStatus.FAILED),
            errors=sum(1 for s in scenarios_to_run if s.status == ScenarioStatus.ERROR),
            skipped=sum(1 for s in scenarios_to_run if s.status == ScenarioStatus.SKIPPED),
            criteria_results=criteria_results,
            scenario_results=scenarios_to_run,
            overall_score=overall_score,
            passed_overall=passed_overall
        )
    
    def print_report(self, report: EvaluationReport) -> None:
        """Print a human-readable evaluation report."""
        print(f"\n{'='*60}")
        print(f"Evaluation Report: {report.skill_name}")
        print(f"{'='*60}")
        print(f"Timestamp: {report.timestamp}")
        print(f"Overall Score: {report.overall_score:.2%}")
        print(f"Overall Status: {'PASSED' if report.passed_overall else 'FAILED'}")
        print(f"\nScenarios: {report.total_scenarios} total, "
              f"{report.passed} passed, {report.failed} failed, "
              f"{report.errors} errors, {report.skipped} skipped")
        
        print(f"\n{'Criterion':<30} {'Score':>8} {'Threshold':>10} {'Status':<8}")
        print("-" * 60)
        for criterion, result in report.criteria_results.items():
            threshold = self.criteria.get_thresholds().get(criterion, 0.8)
            status = "PASS" if result.passed else "FAIL"
            print(f"{criterion.value:<30} {result.score:>7.2%} {threshold:>9.2%} {status:<8}")
        
        print(f"\n{'Scenario':<40} {'Category':<10} {'Criterion':<20} {'Status':<8}")
        print("-" * 80)
        for scenario in report.scenario_results:
            status = scenario.status.value.upper()
            print(f"{scenario.name:<40} {scenario.category:<10} {scenario.criterion.value:<20} {status:<8}")
        
        print(f"\n{'='*60}")


def create_default_scenarios(skill_name: str, script_path: Path) -> List[Scenario]:
    """Create a set of default evaluation scenarios for a skill."""
    scenarios = []
    
    # Success scenarios
    scenarios.append(Scenario(
        name="basic-execution",
        description="Skill runs successfully with minimal valid input",
        category="success",
        criterion=EvaluationCriterion.CORRECTNESS,
        inputs={"args": ["--help"]},
        expected={"exit_code": 0, "stdout_contains": ["usage", "options"]}
    ))
    
    scenarios.append(Scenario(
        name="valid-input-processing",
        description="Skill processes valid input correctly",
        category="success",
        criterion=EvaluationCriterion.CORRECTNESS,
        inputs={"args": ["--input", "test"]},
        expected={"exit_code": 0}
    ))
    
    # Failure scenarios
    scenarios.append(Scenario(
        name="invalid-argument",
        description="Skill handles invalid arguments gracefully",
        category="failure",
        criterion=EvaluationCriterion.ROBUSTNESS,
        inputs={"args": ["--invalid-flag"]},
        expected={"exit_code": 2, "stderr_contains": ["error", "unrecognized"]}
    ))
    
    scenarios.append(Scenario(
        name="missing-required-arg",
        description="Skill reports missing required arguments",
        category="failure",
        criterion=EvaluationCriterion.ROBUSTNESS,
        inputs={"args": []},
        expected={"exit_code": 2, "stderr_contains": ["required", "argument"]}
    ))
    
    # Edge scenarios
    scenarios.append(Scenario(
        name="empty-input",
        description="Skill handles empty input",
        category="edge",
        criterion=EvaluationCriterion.ROBUSTNESS,
        inputs={"args": ["--input", ""]},
        expected={"exit_code": 0}
    ))
    
    scenarios.append(Scenario(
        name="idempotent-run",
        description="Second run produces same result",
        category="edge",
        criterion=EvaluationCriterion.IDEMPOTENCY,
        inputs={"args": ["--input", "test"]},
        expected={"exit_code": 0}
    ))
    
    return scenarios