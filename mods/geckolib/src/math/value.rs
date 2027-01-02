//! What a formula is made of, and how it's worked out.
use super::{DEG_TO_RAD, MathValue, RAD_TO_DEG, clamp, java_max, java_min, lerp, table_cos, wrap_degrees};
use crate::controller::ControllerState;
use crate::render_state::RenderState;
use crate::subject::Subject;
use crate::java as jm;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, RwLock};

/// A sign between two values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    And,
    Or,
    Lt,
    Lte,
    Gt,
    Gte,
    Equal,
    NotEqual,
    Assign,
}

impl Operator {
    pub(super) fn named(symbol: &str) -> Option<Self> {
        Some(match symbol {
            "+" => Self::Add,
            "-" => Self::Sub,
            "*" => Self::Mul,
            "/" => Self::Div,
            "%" => Self::Mod,
            "^" => Self::Pow,
            "&&" => Self::And,
            "||" => Self::Or,
            "<" => Self::Lt,
            "<=" => Self::Lte,
            ">" => Self::Gt,
            ">=" => Self::Gte,
            "==" => Self::Equal,
            "!=" => Self::NotEqual,
            "=" => Self::Assign,
            _ => return None,
        })
    }
    /// Comparing comes before adding: `1 + 2 > 2` is `1 + (2 > 2)`. So it is in the original.
    pub(super) fn precedence(self) -> i32 {
        match self {
            Self::Add | Self::Sub => 1,
            Self::Mul | Self::Div | Self::Mod => 2,
            Self::Pow => 3,
            Self::Assign => i32::MAX,
            _ => 5,
        }
    }
    pub fn compute(self, a: f64, b: f64) -> f64 {
        let truth = |yes: bool| f64::from(u8::from(yes));
        match self {
            Self::Add => a + b,
            Self::Sub => a - b,
            Self::Mul => a * b,
            Self::Div => if b == 0.0 { a } else { a / b },
            Self::Mod => if b == 0.0 { a } else { a % b },
            Self::Pow => jm::pow(a, b),
            Self::And => truth(a != 0.0 && b != 0.0),
            Self::Or => truth(a != 0.0 || b != 0.0),
            Self::Lt => truth(a < b),
            Self::Lte => truth(a <= b),
            Self::Gt => truth(a > b),
            Self::Gte => truth(a >= b),
            Self::Equal => truth((a - b).abs() < 0.00001),
            Self::NotEqual => truth((a - b).abs() >= 0.00001),
            Self::Assign => 0.0,
        }
    }
}

/// The functions of the original, `math.` in front of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Abs, Acos, Asin, Atan, Atan2, Ceil, Clamp, Cos, DieRoll, DieRollInteger, Exp, Floor, HermiteBlend, Lerp, LerpRotate, Ln, Max, Min,
    Mod, Pi, Pow, Random, RandomInteger, Round, Sin, Sqrt, ToDeg, ToRad, Trunc,
}

impl Builtin {
    pub(super) const ALL: [(&'static str, Self, usize); 29] = [
        ("math.abs", Self::Abs, 1),
        ("math.acos", Self::Acos, 1),
        ("math.asin", Self::Asin, 1),
        ("math.atan", Self::Atan, 1),
        ("math.atan2", Self::Atan2, 2),
        ("math.ceil", Self::Ceil, 1),
        ("math.clamp", Self::Clamp, 3),
        ("math.cos", Self::Cos, 1),
        ("math.die_roll", Self::DieRoll, 3),
        ("math.die_roll_integer", Self::DieRollInteger, 3),
        ("math.exp", Self::Exp, 1),
        ("math.floor", Self::Floor, 1),
        ("math.hermite_blend", Self::HermiteBlend, 1),
        ("math.lerp", Self::Lerp, 3),
        ("math.lerprotate", Self::LerpRotate, 3),
        ("math.ln", Self::Ln, 1),
        ("math.max", Self::Max, 2),
        ("math.min", Self::Min, 2),
        ("math.mod", Self::Mod, 2),
        ("math.pi", Self::Pi, 0),
        ("math.pow", Self::Pow, 2),
        ("math.random", Self::Random, 1),
        ("math.random_integer", Self::RandomInteger, 1),
        ("math.round", Self::Round, 1),
        ("math.sin", Self::Sin, 1),
        ("math.sqrt", Self::Sqrt, 1),
        ("math.to_deg", Self::ToDeg, 1),
        ("math.to_rad", Self::ToRad, 1),
        ("math.trunc", Self::Trunc, 1),
    ];
}

/// A function another mod adds: from its worked out arguments to its answer.
pub type CustomFunction = Arc<dyn Fn(&[f64]) -> f64 + Send + Sync>;

#[derive(Clone)]
pub enum Function {
    Builtin(Builtin),
    Custom(CustomFunction),
}

/// One piece of a formula.
pub enum Node {
    Constant(f64),
    Variable(Arc<Variable>),
    Assign(Arc<Variable>, MathValue),
    Negative(MathValue),
    Not(MathValue),
    Group(MathValue),
    Calculation(Operator, MathValue, MathValue),
    Ternary(MathValue, MathValue, MathValue),
    /// Several formulas with `;` between them. The last one is the answer.
    Compound(Vec<MathValue>),
    Function(Function, Vec<MathValue>),
}

impl Node {
    /// The answer. Without a state, every variable is 0.
    pub fn get(&self, state: Option<&ControllerState>) -> f64 {
        match self {
            Self::Constant(value) => *value,
            Self::Variable(variable) => variable.get(state),
            Self::Assign(variable, value) => {
                let value = value.get(state);
                variable.set(VariableValue::Constant(value));
                0.0
            }
            Self::Negative(value) => -value.get(state),
            Self::Not(value) => f64::from(u8::from(value.get(state) == 0.0)),
            Self::Group(value) => value.get(state),
            Self::Calculation(operator, a, b) => {
                let a = a.get(state);
                operator.compute(a, b.get(state))
            }
            Self::Ternary(condition, yes, no) => if condition.get(state) != 0.0 { yes.get(state) } else { no.get(state) },
            Self::Compound(parts) => parts.iter().fold(0.0, |_, part| part.get(state)),
            Self::Function(Function::Custom(function), args) => function(&args.iter().map(|a| a.get(state)).collect::<Vec<_>>()),
            Self::Function(Function::Builtin(function), args) => compute(*function, args, state),
        }
    }

    /// False when the answer is always the same.
    pub fn is_mutable(&self) -> bool {
        match self {
            Self::Constant(_) => false,
            Self::Variable(_) | Self::Assign(..) => true,
            Self::Negative(v) | Self::Not(v) | Self::Group(v) => v.is_mutable(),
            Self::Calculation(_, a, b) => a.is_mutable() || b.is_mutable(),
            Self::Ternary(a, b, c) => a.is_mutable() || b.is_mutable() || c.is_mutable(),
            Self::Compound(parts) => parts.iter().any(|p| p.is_mutable()),
            Self::Function(Function::Builtin(function), args) => match function {
                Builtin::Pi => false,
                // Without a seed, every answer is a new one.
                Builtin::DieRoll | Builtin::DieRollInteger if args.len() < 4 => true,
                Builtin::Random | Builtin::RandomInteger if args.len() < 3 => true,
                _ => args.iter().any(|a| a.is_mutable()),
            },
            Self::Function(Function::Custom(_), args) => args.iter().any(|a| a.is_mutable()),
        }
    }

    /// The variables that get their value from what is drawn. A choice (`a ? b : c`) and several formulas with `;` name none, as in
    /// the original, so a question in there is answered with 0 unless something else in the animation asks it too.
    pub fn used_variables(&self, out: &mut Vec<Arc<Variable>>) {
        match self {
            Self::Constant(_) | Self::Ternary(..) | Self::Compound(_) => {}
            Self::Variable(variable) => {
                if !out.iter().any(|v| Arc::ptr_eq(v, variable)) {
                    out.push(variable.clone());
                }
            }
            Self::Assign(_, v) | Self::Negative(v) | Self::Not(v) | Self::Group(v) => v.used_variables(out),
            Self::Calculation(_, a, b) => {
                a.used_variables(out);
                b.used_variables(out);
            }
            Self::Function(_, args) => args.iter().for_each(|a| a.used_variables(out)),
        }
    }
}

fn compute(function: Builtin, args: &[MathValue], state: Option<&ControllerState>) -> f64 {
    let arg = |i: usize| args[i].get(state);
    let to_rad = f64::from(DEG_TO_RAD);
    match function {
        Builtin::Abs => arg(0).abs(),
        // Java multiplies floats here and doubles in the next two. All three take degrees, where an answer in degrees was meant.
        Builtin::Acos => jm::acos(f64::from(arg(0) as f32 * DEG_TO_RAD)),
        Builtin::Asin => jm::asin(arg(0) * to_rad),
        Builtin::Atan => jm::atan(arg(0) * to_rad),
        Builtin::Atan2 => {
            let y = arg(0);
            jm::atan2(y, arg(1)) * f64::from(RAD_TO_DEG)
        }
        Builtin::Ceil => arg(0).ceil(),
        Builtin::Clamp => {
            let (value, min) = (arg(0), arg(1));
            clamp(value, min, arg(2))
        }
        Builtin::Cos => f64::from(table_cos(f64::from(arg(0) as f32 * DEG_TO_RAD))),
        Builtin::DieRoll => {
            let (rolls, min, max) = (arg(0).floor() as i32, arg(1), arg(2));
            let mut random = random(args.get(3).map(|s| s.get(state)));
            (0..rolls).fold(0.0, |sum, _| sum + (min + random.next_double() * (max - min)))
        }
        Builtin::DieRollInteger => {
            let (rolls, min, max) = (arg(0).floor() as i32, arg(1).floor() as i32, arg(2).ceil() as i32);
            let mut random = random(args.get(3).map(|s| s.get(state)));
            let bound = max.wrapping_add(1).wrapping_sub(min);
            f64::from((0..rolls).fold(0_i32, |sum, _| sum.wrapping_add(min.wrapping_add(random.next_int(bound)))))
        }
        Builtin::Exp => jm::exp(f64::from(arg(0) as f32)),
        Builtin::Floor => arg(0).floor(),
        Builtin::HermiteBlend => {
            let v = arg(0);
            (3.0 * v * v) - (2.0 * v * v * v)
        }
        Builtin::Lerp => {
            let delta = arg(2);
            let from = arg(0);
            lerp(delta, from, arg(1))
        }
        Builtin::LerpRotate => {
            let delta = arg(2);
            let from = arg(0);
            lerp_yaw(delta, from, arg(1))
        }
        Builtin::Ln => jm::log(f64::from(arg(0) as f32)),
        Builtin::Max => {
            let a = arg(0);
            java_max(a, arg(1))
        }
        Builtin::Min => {
            let a = arg(0);
            java_min(a, arg(1))
        }
        Builtin::Mod => {
            let a = arg(0);
            a % arg(1)
        }
        Builtin::Pi => std::f64::consts::PI,
        Builtin::Pow => {
            let a = arg(0);
            jm::pow(a, arg(1))
        }
        Builtin::Random => {
            let a = arg(0);
            let roll = random(args.get(2).map(|s| s.get(state))).next_double();
            match args.get(1) {
                Some(b) => {
                    let b = b.get(state);
                    let min = java_min(a, b);
                    min + roll * (java_max(a, b) - min)
                }
                None => roll * a,
            }
        }
        Builtin::RandomInteger => {
            let a = jm::round(arg(0)) as i32;
            let mut random = random(args.get(2).map(|s| s.get(state)));
            f64::from(match args.get(1) {
                Some(b) => {
                    let b = jm::round(b.get(state)) as i32;
                    let min = a.min(b);
                    min.wrapping_add(random.next_int(a.max(b).wrapping_add(1).wrapping_sub(min)))
                }
                None => random.next_int(a.wrapping_add(1)),
            })
        }
        Builtin::Round => jm::round(arg(0)) as f64,
        Builtin::Sin => jm::sin(arg(0) * to_rad),
        Builtin::Sqrt => arg(0).sqrt(),
        Builtin::ToDeg => arg(0) * 57.29577951308232,
        Builtin::ToRad => arg(0) * 0.017453292519943295,
        Builtin::Trunc => arg(0) as i64 as f64,
    }
}

/// `MiscUtil.lerpYaw`.
fn lerp_yaw(delta: f64, start: f64, end: f64) -> f64 {
    let start = wrap_degrees(start);
    let mut end = wrap_degrees(end);
    let diff = start - end;
    if !(-180.0..=180.0).contains(&diff) {
        end = start + (360.0 - diff.abs()).copysign(diff);
    }
    lerp(delta, start, end)
}

/// `java.util.Random`.
struct JavaRandom(i64);

fn random(seed: Option<f64>) -> JavaRandom {
    static OWN: Mutex<Option<i64>> = Mutex::new(None);
    match seed {
        Some(seed) => JavaRandom((seed as i64 ^ 0x5DEE_CE66D) & ((1 << 48) - 1)),
        None => {
            // Any answer is as good as another here: one row of numbers that goes on for as long as the game runs.
            let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
            let seed = own.unwrap_or_else(|| {
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as i64)
            });
            let next = seed.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
            *own = Some(next);
            JavaRandom((next >> 16) & ((1 << 48) - 1))
        }
    }
}

impl JavaRandom {
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = self.0.wrapping_mul(0x5DEE_CE66D).wrapping_add(0xB) & ((1 << 48) - 1);
        (self.0 >> (48 - bits)) as i32
    }
    fn next_double(&mut self) -> f64 {
        let high = i64::from(self.next(26)) << 27;
        (high + i64::from(self.next(27))) as f64 * (1.0 / (1_i64 << 53) as f64)
    }
    /// Java stops the game when there is nothing to pick from. Here the answer is 0 then.
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        let mut r = self.next(31);
        let m = bound - 1;
        if bound & m == 0 {
            return ((i64::from(bound) * i64::from(r)) >> 31) as i32;
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                return r;
            }
            u = self.next(31);
        }
    }
}

/// Where a variable gets its number.
#[derive(Clone)]
pub enum VariableValue {
    Constant(f64),
    /// Worked out from the controller at the moment it's asked.
    State(Arc<dyn Fn(&ControllerState) -> f64 + Send + Sync>),
    /// Asked once for each frame and controller, from what is being drawn.
    Actor(Arc<dyn Fn(&Actor) -> f64 + Send + Sync>),
}

/// What a question such as `query.health` is asked of (`MolangQueries.Actor`).
pub struct Actor<'a> {
    pub subject: &'a dyn Subject,
    pub state: &'a RenderState,
    /// The speed of the controller that asks.
    pub controller_speed: f64,
    pub render_time: f64,
}

/// A named number. Everything that uses a name shares it: one mod's `v.x = 1` is seen by every animation, as in the original.
pub struct Variable {
    name: String,
    value: RwLock<VariableValue>,
}

impl Variable {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn value(&self) -> VariableValue {
        self.value.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
    fn set(&self, value: VariableValue) {
        *self.value.write().unwrap_or_else(PoisonError::into_inner) = value;
    }
    fn get(self: &Arc<Self>, state: Option<&ControllerState>) -> f64 {
        let Some(state) = state else { return 0.0 };
        match self.value() {
            VariableValue::Constant(value) => value,
            VariableValue::State(from) => from(state),
            VariableValue::Actor(_) => state.query_value(self),
        }
    }
}

fn variables() -> MutexGuard<'static, HashMap<String, Arc<Variable>>> {
    static VARIABLES: LazyLock<Mutex<HashMap<String, Arc<Variable>>>> = LazyLock::new(|| {
        let mut map = HashMap::new();
        let mut add = |name: &str, value| {
            map.insert(name.to_owned(), Arc::new(Variable { name: name.to_owned(), value: RwLock::new(value) }));
        };
        // Capitals, so no formula ever finds these two: a formula is made lower case before it's read.
        add("PI", VariableValue::Constant(std::f64::consts::PI));
        add("E", VariableValue::Constant(std::f64::consts::E));
        add("query.anim_time", VariableValue::State(Arc::new(|state| state.animation_point.anim_time)));
        for name in crate::queries::ALL {
            add(name, VariableValue::Actor(Arc::new(move |actor| crate::queries::answer(name, actor))));
        }
        Mutex::new(map)
    });
    VARIABLES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `q.` is short for `query.`, and so on.
fn full_name(name: &str) -> String {
    let long = match name.as_bytes() {
        [b'q', b'.', ..] => "query.",
        [b'v', b'.', ..] => "variable.",
        [b'c', b'.', ..] => "context.",
        [b't', b'.', ..] => "temp.",
        _ => return name.to_owned(),
    };
    format!("{long}{}", &name[2..])
}

pub(super) fn is_existing_variable(name: &str) -> bool {
    variables().contains_key(&full_name(name))
}

/// The variable of this name. A new one starts at 0.
pub fn variable_for(name: &str) -> Arc<Variable> {
    let name = full_name(name);
    if name == "query.actor_count" {
        crate::in_view::want();
    }
    variables()
        .entry(name.clone())
        .or_insert_with(|| Arc::new(Variable { name, value: RwLock::new(VariableValue::Constant(0.0)) }))
        .clone()
}

/// `MolangQueries.setActorVariable`: a variable that is asked from what is being drawn.
pub fn set_actor_variable(name: &str, value: impl Fn(&Actor) -> f64 + Send + Sync + 'static) {
    variable_for(name).set(VariableValue::Actor(Arc::new(value)));
}

/// `MolangQueries.setVariableFunction`. One that is asked from what is being drawn can't be replaced.
pub fn set_variable_function(name: &str, value: impl Fn(&ControllerState) -> f64 + Send + Sync + 'static) -> Result<(), String> {
    replace(name, VariableValue::State(Arc::new(value)))
}

/// `MolangQueries.setVariableValue`.
pub fn set_variable_value(name: &str, value: f64) -> Result<(), String> {
    replace(name, VariableValue::Constant(value))
}

fn replace(name: &str, value: VariableValue) -> Result<(), String> {
    let variable = variable_for(name);
    if matches!(variable.value(), VariableValue::Actor(_)) {
        return Err("Cannot replace actor variables".to_owned());
    }
    variable.set(value);
    Ok(())
}
