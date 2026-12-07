"""Evaluation criteria definitions for skill quality assessment."""

from dataclasses import dataclass, field
from enum import Enum
from typing import Dict, List, Optional, Any
from pathlib import Path
import yaml


class EvaluationCriterion(Enum):
    """Standard evaluation criteria for all skills."""
    CORRECTNESS = "correctness"
    COMPLETENESS = "completeness"
    ROBUSTNESS = "robustness"
    IDEMPOTENCY = "idempotency"
    PERFORMANCE = "performance"
    SAFETY = "safety"
    USABILITY = "usability"
    DOCUMENTATION = "documentation"


@dataclass
class CriterionDefinition:
    """Definition of a single evaluation criterion."""
    criterion: EvaluationCriterion
    name: str
    description: str
    weight: float = 1.0
    threshold: float = 0.8  # Minimum score to pass (0-1)
    tags: List[str] = field(default_factory=list)


@dataclass
class EvaluationResult:
    """Result of evaluating a single criterion."""
    criterion: EvaluationCriterion
    score: float  # 0.0 to 1.0
    passed: bool
    details: str
    evidence: Dict[str, Any] = field(default_factory=dict)


@dataclass
class EvaluationCriteria:
    """Collection of evaluation criteria for a skill."""
    skill_name: str
    criteria: List[CriterionDefinition] = field(default_factory=list)
    custom_criteria: List[CriterionDefinition] = field(default_factory=list)
    
    def __post_init__(self):
        if not self.criteria:
            self.criteria = self._default_criteria()
    
    def _default_criteria(self) -> List[CriterionDefinition]:
        """Return the default evaluation criteria for all skills."""
        return [
            CriterionDefinition(
                criterion=EvaluationCriterion.CORRECTNESS,
                name="Functional Correctness",
                description="Skill produces expected output for all valid inputs",
                weight=2.0,
                threshold=0.9,
                tags=["functional", "required"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.COMPLETENESS,
                name="Input Coverage",
                description="Skill handles all documented input variations and options",
                weight=1.5,
                threshold=0.8,
                tags=["functional", "coverage"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.ROBUSTNESS,
                name="Error Handling",
                description="Skill gracefully handles invalid, malformed, or missing inputs",
                weight=1.5,
                threshold=0.8,
                tags=["error-handling", "required"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.IDEMPOTENCY,
                name="Idempotency",
                description="Repeated executions with same input produce identical results",
                weight=1.0,
                threshold=0.9,
                tags=["reliability"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.PERFORMANCE,
                name="Performance",
                description="Skill completes within acceptable time limits for typical inputs",
                weight=1.0,
                threshold=0.7,
                tags=["performance"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.SAFETY,
                name="Safety",
                description="Skill has no unintended side effects; destructive ops require confirmation",
                weight=2.0,
                threshold=1.0,
                tags=["safety", "required"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.USABILITY,
                name="Usability",
                description="Skill has clear help, error messages, and intuitive interface",
                weight=1.0,
                threshold=0.7,
                tags=["ux"]
            ),
            CriterionDefinition(
                criterion=EvaluationCriterion.DOCUMENTATION,
                name="Documentation Quality",
                description="SKILL.md is complete, accurate, and follows standards",
                weight=1.0,
                threshold=0.8,
                tags=["docs"]
            ),
        ]
    
    def add_custom(self, criterion: CriterionDefinition) -> None:
        """Add a skill-specific criterion."""
        self.custom_criteria.append(criterion)
    
    def all_criteria(self) -> List[CriterionDefinition]:
        """Get all criteria including custom ones."""
        return self.criteria + self.custom_criteria
    
    def get_weights(self) -> Dict[EvaluationCriterion, float]:
        """Get weight mapping for all criteria."""
        return {c.criterion: c.weight for c in self.all_criteria()}
    
    def get_thresholds(self) -> Dict[EvaluationCriterion, float]:
        """Get threshold mapping for all criteria."""
        return {c.criterion: c.threshold for c in self.all_criteria()}
    
    @classmethod
    def from_yaml(cls, path: Path) -> "EvaluationCriteria":
        """Load criteria from YAML file."""
        data = yaml.safe_load(path.read_text())
        criteria = cls(skill_name=data.get("skill_name", ""))
        
        for c in data.get("criteria", []):
            criteria.criteria.append(CriterionDefinition(
                criterion=EvaluationCriterion(c["criterion"]),
                name=c["name"],
                description=c["description"],
                weight=c.get("weight", 1.0),
                threshold=c.get("threshold", 0.8),
                tags=c.get("tags", [])
            ))
        
        for c in data.get("custom_criteria", []):
            criteria.custom_criteria.append(CriterionDefinition(
                criterion=EvaluationCriterion(c["criterion"]),
                name=c["name"],
                description=c["description"],
                weight=c.get("weight", 1.0),
                threshold=c.get("threshold", 0.8),
                tags=c.get("tags", [])
            ))
        
        return criteria
    
    def to_yaml(self, path: Path) -> None:
        """Save criteria to YAML file."""
        data = {
            "skill_name": self.skill_name,
            "criteria": [
                {
                    "criterion": c.criterion.value,
                    "name": c.name,
                    "description": c.description,
                    "weight": c.weight,
                    "threshold": c.threshold,
                    "tags": c.tags
                }
                for c in self.criteria
            ],
            "custom_criteria": [
                {
                    "criterion": c.criterion.value,
                    "name": c.name,
                    "description": c.description,
                    "weight": c.weight,
                    "threshold": c.threshold,
                    "tags": c.tags
                }
                for c in self.custom_criteria
            ]
        }
        path.write_text(yaml.dump(data, sort_keys=False))