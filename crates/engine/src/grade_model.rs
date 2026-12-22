use domain::Grade;
use serde::{Deserialize, Serialize};

/// Grade degradation thresholds and price factors (configurable, surfaced as assumptions).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GradeModel {
    pub a_factor: f64,
    pub b_factor: f64,
    pub c_factor: f64,
    pub a_to_b_spoilage_pct: f64,
    pub b_to_c_spoilage_pct: f64,
}

impl Default for GradeModel {
    fn default() -> Self {
        Self {
            a_factor: 1.0,
            b_factor: 0.80,
            c_factor: 0.55,
            a_to_b_spoilage_pct: 5.0,
            b_to_c_spoilage_pct: 12.0,
        }
    }
}

impl GradeModel {
    /// Grade after spoilage: spoilage only ever degrades, never upgrades.
    pub fn effective_grade(&self, initial: Grade, spoilage_pct: f64) -> Grade {
        let by_spoilage = if spoilage_pct >= self.b_to_c_spoilage_pct {
            Grade::C
        } else if spoilage_pct >= self.a_to_b_spoilage_pct {
            Grade::B
        } else {
            Grade::A
        };
        Grade::from_rank(initial.rank().max(by_spoilage.rank()))
    }

    pub fn price_factor(&self, grade: Grade) -> f64 {
        match grade {
            Grade::A => self.a_factor,
            Grade::B => self.b_factor,
            Grade::C => self.c_factor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_degrades_with_spoilage_but_never_upgrades() {
        let model = GradeModel::default();
        assert_eq!(model.effective_grade(Grade::A, 0.72), Grade::A);
        assert_eq!(model.effective_grade(Grade::A, 5.0), Grade::B);
        assert_eq!(model.effective_grade(Grade::A, 12.0), Grade::C);
        assert_eq!(model.effective_grade(Grade::C, 0.0), Grade::C);
    }
}
