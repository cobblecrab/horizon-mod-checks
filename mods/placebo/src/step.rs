//! `StepFunction`: a number that goes up in even steps while something goes from 0 to 1.
use mod_api::serde_json::Value;

use crate::registry::{self, whole};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepFunction {
    pub min: f32,
    pub steps: i32,
    pub step: f32,
    pub max: f32,
}

impl StepFunction {
    pub fn constant(value: f32) -> Self {
        Self { min: value, steps: 1, step: 0.0, max: value }
    }

    /// `min` and `max`, and how big a step is. The steps must fit in between.
    pub fn from_bounds(min: f32, max: f32, step: f32) -> Result<Self, String> {
        if min == max {
            return Ok(Self::constant(min));
        }
        // `Math.round`: a half goes up.
        let steps = ((max - min) / step + 0.5).floor() as i32;
        if ((min + step * steps as f32) - max).abs() > 0.0001 {
            return Err(format!(
                "Failed to interpolate step function bounds with min={min}; max={max}; step={step}. The step value must be a multiple of the difference between min and max."
            ));
        }
        Self { min, steps, step, max }.checked()
    }

    fn checked(self) -> Result<Self, String> {
        if self.steps <= 0 {
            return Err("Steps must be a positive integer".into());
        }
        if ((self.min + self.steps as f32 * self.step) - self.max).abs() > 0.00001 {
            return Err("Max value is out-of-sync with other fields.".into());
        }
        Ok(self)
    }

    /// A number, `{min, steps, step}` or `{min, max, step}`.
    pub fn read(value: &Value) -> Result<Self, String> {
        if let Some(value) = value.as_f64() {
            return Ok(Self::constant(value as f32));
        }
        let field = |key: &str| value.get(key).and_then(Value::as_f64).map(|value| value as f32);
        let needed = |key: &str| field(key).ok_or_else(|| format!("No number {key} in {value}"));
        if let (Some(min), Some(steps), Some(step)) = (field("min"), value.get("steps").and_then(whole), field("step"))
            && steps > 0
        {
            return Self { min, steps, step, max: min + steps as f32 * step }.checked();
        }
        let step = match registry::field(value, "step") {
            Some(_) => needed("step")?,
            None => 0.01,
        };
        Self::from_bounds(needed("min")?, needed("max")?, step)
    }

    pub fn step_at(&self, level: f32) -> i32 {
        (self.steps as f32 * (level + 0.5 / self.steps as f32)) as i32
    }

    pub fn get(&self, level: f32) -> f32 {
        self.min + self.step_at(level) as f32 * self.step
    }

    pub fn get_int(&self, level: f32) -> i32 {
        self.get(level) as i32
    }

    pub fn for_step(&self, step: i32) -> f32 {
        self.min + self.step * step as f32
    }

    pub fn is_constant(&self) -> bool {
        self.step == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;

    #[test]
    fn all_three_ways_to_write_one() {
        assert_eq!(StepFunction::read(&json!(2)), Ok(StepFunction::constant(2.0)));
        let steps = StepFunction::read(&json!({"min": 1, "steps": 4, "step": 0.25})).unwrap();
        let bounds = StepFunction::read(&json!({"min": 1, "max": 2, "step": 0.25})).unwrap();
        assert_eq!(steps, bounds);
        assert_eq!([0.0, 0.12, 0.13, 0.5, 1.0].map(|level| bounds.get(level)), [1.0, 1.0, 1.25, 1.5, 2.0]);
        assert_eq!(StepFunction::read(&json!({"min": 0, "max": 1})).unwrap().steps, 100);
        assert!(StepFunction::read(&json!({"min": 0, "max": 1, "step": 0.3})).is_err());
        assert_eq!(StepFunction::read(&json!({"min": 0, "steps": 2.5, "step": 1})).unwrap().steps, 2);
        assert_eq!(StepFunction::read(&json!({"min": 0, "max": 1, "step": null})).unwrap().steps, 100);
        assert!(StepFunction::read(&json!({"max": 1})).is_err());
        assert!(StepFunction::read(&json!({"min": 0, "steps": 0, "step": 1})).is_err());
    }
}
