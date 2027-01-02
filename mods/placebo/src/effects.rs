//! `ChancedEffectInstance` and `RandomAttributeModifier`: an effect and a change of an attribute that files describe.
use std::sync::atomic::{AtomicU64, Ordering};

use mod_api::{ActiveEffect, AttributeModifier, AttributeOperation, Identifier, LivingRef, ModifierLifetime, ServerHost, serde_json::Value};

use crate::{
    registry::{Facts, field, full, whole, within},
    step::StepFunction,
    weighted::Chance,
};

fn yes_or_no(value: &Value, key: &str, usual: bool) -> Result<bool, String> {
    field(value, key).map_or(Ok(usual), |yes| yes.as_bool().ok_or_else(|| format!("Not a boolean: {yes}")))
}

fn chance(value: &Value) -> Result<f32, String> {
    field(value, "chance").map_or(Some(1.0), Value::as_f64).map(|chance| chance as f32).ok_or_else(|| "Not a number: chance".into())
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChancedEffect {
    /// From 0 to 1. Whoever uses it rolls for it.
    pub chance: f32,
    pub effect: String,
    pub amplifier: StepFunction,
    pub ambient: bool,
    pub visible: bool,
}

impl ChancedEffect {
    pub fn read(value: &Value, facts: &dyn Facts) -> Result<Self, String> {
        let amplifier = field(value, "amplifier").map_or(Ok(StepFunction::constant(0.0)), StepFunction::read)?;
        Self::with(value, facts, within(chance(value)?, 0.0, 1.0)?, amplifier)
    }

    /// `CONSTANT_CODEC`: always the same, a whole number from 0 to 255.
    pub fn read_constant(value: &Value, facts: &dyn Facts) -> Result<Self, String> {
        let amplifier = field(value, "amplifier").map_or(Some(0), whole).ok_or("Not a number: amplifier")?;
        if !(0..=255).contains(&amplifier) {
            return Err(format!("Value must be within range [0;255]: {amplifier}"));
        }
        // Any chance is fine here, as in the original.
        Self::with(value, facts, chance(value)?, StepFunction::constant(amplifier as f32))
    }

    fn with(value: &Value, facts: &dyn Facts, chance: f32, amplifier: StepFunction) -> Result<Self, String> {
        let effect = field(value, "effect").and_then(Value::as_str).map(full).ok_or_else(|| format!("No key effect in {value}"))?;
        if !facts.effect(&effect) {
            return Err(format!("Unknown registry key: {effect}"));
        }
        Ok(Self { chance, effect, amplifier, ambient: yes_or_no(value, "ambient", true)?, visible: yes_or_no(value, "visible", false)? })
    }

    fn instance(&self, host: &dyn ServerHost, duration: i32, level: f32) -> Option<ActiveEffect> {
        let effect = host.effect_key(&self.effect)?;
        Some(ActiveEffect::new(effect, duration, self.amplifier.get_int(level), self.ambient, self.visible, self.visible))
    }

    pub fn create(&self, host: &dyn ServerHost, random: &mut (impl Chance + ?Sized), duration: i32) -> Option<ActiveEffect> {
        self.instance(host, duration, random.part())
    }

    /// The weakest it can be.
    pub fn create_deterministic(&self, host: &dyn ServerHost, duration: i32) -> Option<ActiveEffect> {
        self.instance(host, duration, 0.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RandomModifier {
    pub attribute: String,
    pub operation: AttributeOperation,
    pub value: StepFunction,
    pub id: Identifier,
    /// Every one that's made gets an id of its own.
    pub generated: bool,
}

static MADE: AtomicU64 = AtomicU64::new(0);

impl RandomModifier {
    /// Without `base` the file has to name the modifier's own id.
    pub fn read(value: &Value, facts: &dyn Facts, base: Option<&Identifier>) -> Result<Self, String> {
        let operation = field(value, "operation").and_then(Value::as_str).unwrap_or_default();
        Self::with(value, facts, base, operation, StepFunction::read)
    }

    /// `CONSTANT_CODEC`: always the same number. Here an operation may have capitals.
    pub fn read_constant(value: &Value, facts: &dyn Facts, base: Option<&Identifier>) -> Result<Self, String> {
        let operation = field(value, "operation").and_then(Value::as_str).unwrap_or_default().to_lowercase();
        Self::with(value, facts, base, &operation, |amount| {
            amount.as_f64().map(|amount| StepFunction::constant(amount as f32)).ok_or_else(|| format!("Not a number: {amount}"))
        })
    }

    fn with(
        value: &Value,
        facts: &dyn Facts,
        base: Option<&Identifier>,
        operation: &str,
        amount: fn(&Value) -> Result<StepFunction, String>,
    ) -> Result<Self, String> {
        let text = |key: &str| field(value, key).and_then(Value::as_str).ok_or_else(|| format!("No key {key} in {value}"));
        let operation = match operation {
            "add_value" => AttributeOperation::AddValue,
            "add_multiplied_base" => AttributeOperation::AddMultipliedBase,
            "add_multiplied_total" => AttributeOperation::AddMultipliedTotal,
            other => return Err(format!("Unknown element name: {other}")),
        };
        let id = match base {
            Some(base) => base.clone(),
            None => Identifier::parse(text("modifier_id")?).map_err(|error| format!("Not a valid resource location: {error}"))?,
        };
        let number = field(value, "value").ok_or_else(|| format!("No key value in {value}"))?;
        let attribute = full(text("attribute")?);
        if facts.registered("minecraft:attribute", &attribute) != Some(true) {
            return Err(format!("Unknown registry key: {attribute}"));
        }
        Ok(Self { attribute, operation, value: amount(number)?, id, generated: base.is_some() })
    }

    fn own_id(&self) -> Identifier {
        if !self.generated {
            return self.id.clone();
        }
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        Identifier::from_parts(self.id.namespace(), &format!("{}_generated_{number}", self.id.path())).unwrap_or_else(|_| self.id.clone())
    }

    pub fn create(&self, random: &mut (impl Chance + ?Sized)) -> AttributeModifier {
        self.create_as(self.own_id(), random)
    }

    pub fn create_as(&self, id: Identifier, random: &mut (impl Chance + ?Sized)) -> AttributeModifier {
        AttributeModifier::new(id, f64::from(self.value.get(random.part())), self.operation)
    }

    /// The least it can be.
    pub fn create_deterministic(&self) -> AttributeModifier {
        AttributeModifier::new(self.own_id(), f64::from(self.value.min), self.operation)
    }

    /// For good. Nothing happens to somebody who doesn't have the attribute.
    pub fn apply(&self, host: &mut dyn ServerHost, living: LivingRef, random: &mut (impl Chance + ?Sized)) {
        let modifier = self.create(random);
        if !living.add_attribute_modifier(host, &self.attribute, modifier, ModifierLifetime::Permanent) {
            log::trace!("Attempted to apply a random attribute modifier to an entity that does not have that attribute ({})!", self.attribute);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Trusted;
    use mod_api::serde_json::json;

    #[test]
    fn effects() {
        let effect = ChancedEffect::read(&json!({"effect": "speed", "amplifier": {"min": 0, "steps": 2, "step": 1}}), &Trusted).unwrap();
        assert_eq!((effect.chance, effect.ambient, effect.visible, effect.amplifier.get_int(1.0)), (1.0, true, false, 2));
        assert!(ChancedEffect::read(&json!({"effect": "speed", "chance": 2}), &Trusted).is_err());
        assert!(ChancedEffect::read(&json!({"effect": "speed", "chance": -0.0}), &Trusted).is_err());
        assert!(ChancedEffect::read_constant(&json!({"effect": "speed", "amplifier": 256}), &Trusted).is_err());
        let nothing = json!({"effect": "speed", "amplifier": null, "chance": null, "ambient": null, "visible": null});
        assert_eq!(ChancedEffect::read(&nothing, &Trusted), ChancedEffect::read(&json!({"effect": "speed"}), &Trusted));
    }

    #[test]
    fn modifiers() {
        let file = json!({"attribute": "max_health", "operation": "add_value", "value": 4});
        assert!(RandomModifier::read(&file, &Trusted, None).is_err());
        let base = Identifier::parse("test:boss").unwrap();
        let modifier = RandomModifier::read(&file, &Trusted, Some(&base)).unwrap();
        assert_eq!(modifier.attribute, "minecraft:max_health");
        assert_ne!(modifier.own_id(), modifier.own_id());
        assert!(modifier.own_id().path().starts_with("boss_generated_"));
        let steps = json!({"attribute": "max_health", "operation": "ADD_VALUE", "value": {"min": 0, "max": 1}});
        assert!(RandomModifier::read_constant(&steps, &Trusted, Some(&base)).is_err());
        let loud = json!({"attribute": "max_health", "operation": "ADD_VALUE", "value": 4});
        assert!(RandomModifier::read(&loud, &Trusted, Some(&base)).is_err());
        assert_eq!(RandomModifier::read_constant(&loud, &Trusted, Some(&base)).unwrap(), modifier);
    }
}
