//! Reads an animation file: `loading/definition/animation` of the original.
use crate::animation::{Animation, BoneAnimation, InstructionMarker, Keyframe, KeyframeStack, Markers, ParticleMarker, SoundMarker};
use crate::easing::EasingType;
use crate::java_order::java_order;
use crate::json::{Json, Result, parse_double};
use crate::math::{EPSILON, MathParser, MathValue, java_max};
use crate::point::Transform;
use crate::raw_animation::LoopType;
use std::collections::HashMap;
use std::sync::Arc;

/// The animations of one file.
pub type Animations = HashMap<String, Arc<Animation>>;

/// Everything that is wrong with the file as a whole is an error. An animation with a mistake in its movements is only left out:
/// those come back beside the good ones, with what is wrong.
pub fn read(json: &Json, parser: MathParser) -> Result<(Animations, Vec<(String, String)>)> {
    json.object()?;
    json.need_string("format_version")?;
    let all = json.object_at("animations")?.ok_or("Missing animations, expected to find a JsonObject")?;
    let mut drafts = Vec::new();
    for (name, animation) in all.object()? {
        drafts.push((name, Draft::read(animation).map_err(|e| format!("{name}: {e}"))?));
    }
    let (mut good, mut bad) = (Animations::new(), Vec::new());
    for (name, draft) in drafts {
        match draft.and_then_bake(name, parser) {
            Ok(animation) => {
                good.insert(name.clone(), Arc::new(animation));
            }
            Err(error) => bad.push((name.clone(), error)),
        }
    }
    Ok((good, bad))
}

/// An effect: its name and its locator.
type Effect = (String, Option<String>);

struct Draft {
    length: Option<f32>,
    loop_type: LoopType,
    bones: Vec<(String, Option<BoneDraft>)>,
    particles: Vec<(String, Option<Effect>)>,
    sounds: Vec<(String, Option<Effect>)>,
    timeline: Vec<(String, String)>,
}

/// Position, rotation and scale.
struct BoneDraft([Option<Entry>; 3]);

enum Entry {
    /// One value for the whole animation.
    Single(KeyframeDraft),
    Timed(Vec<(f64, Option<KeyframeDraft>)>),
}

struct KeyframeDraft {
    values: Option<[Option<Text>; 3]>,
    easing: Option<String>,
    args: Vec<Option<Text>>,
    pre: Option<Box<KeyframeDraft>>,
    post: Option<Box<KeyframeDraft>>,
}

/// `DoubleOrString`: a number, or a formula.
#[derive(Clone)]
enum Text {
    Number(f64),
    Formula(String),
}

impl Text {
    fn read(json: &Json) -> Result<Self> {
        match json {
            Json::String(s) => Ok(Self::Formula(s.clone())),
            v if v.is_primitive() => v.as_double().map(Self::Number),
            v => Err(format!("DoubleOrString encountered invalid format, expected either String or double: {v}")),
        }
    }
    fn compile(&self, parser: MathParser) -> Result<MathValue> {
        match self {
            Self::Number(n) => Ok(parser.constant(*n)),
            Self::Formula(f) => parser.compile(f),
        }
    }
}

/// Reads every value of an object, in the order Java's map gives them back.
fn map<T>(object: Option<&Json>, read: impl Fn(&Json) -> Result<T>) -> Result<Vec<(String, T)>> {
    let Some(object) = object else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (key, value) in object.object()? {
        out.push((key.clone(), read(value).map_err(|e| format!("{key}: {e}"))?));
    }
    Ok(java_order(out))
}

/// `null` is nothing, anything else goes through its reader.
fn unless_null<T>(json: &Json, read: impl Fn(&Json) -> Result<T>) -> Result<Option<T>> {
    if *json == Json::Null { Ok(None) } else { read(json).map(Some) }
}

fn effect(json: &Json) -> Result<Effect> {
    json.object()?;
    let effect = json.need_string("effect")?;
    let locator = json.string_at("locator")?;
    json.string_at("pre_effect_script")?;
    json.bool_at("bind_to_actor")?;
    Ok((effect, locator))
}

impl Draft {
    fn read(json: &Json) -> Result<Option<Self>> {
        if *json == Json::Null {
            return Ok(None);
        }
        json.object()?;
        let length = json.float_at("animation_length")?;
        for unused in ["start_delay", "loop_delay", "anim_time_update", "blend_weight"] {
            json.string_at(unused)?;
        }
        json.bool_at("override_previous_animation")?;
        Ok(Some(Self {
            length,
            loop_type: LoopType::from_json(json.get("loop")),
            bones: map(json.object_at("bones")?, |v| unless_null(v, BoneDraft::read))?,
            particles: map(json.object_at("particle_effects")?, |v| unless_null(v, effect))?,
            sounds: map(json.object_at("sound_effects")?, |v| unless_null(v, effect))?,
            timeline: map(json.object_at("timeline")?, Json::as_string)?,
        }))
    }

    fn bake(&self, name: &str, parser: MathParser) -> Result<Animation> {
        let length = match self.length {
            Some(length) => f64::from(length),
            None => {
                let mut length = 0.0;
                for (bone, draft) in &self.bones {
                    length = java_max(length, draft.as_ref().ok_or_else(|| format!("{bone}: null"))?.length());
                }
                if length == 0.0 { f64::MAX } else { length }
            }
        };
        let mut bones = Vec::with_capacity(self.bones.len());
        for (bone, draft) in &self.bones {
            let draft = draft.as_ref().ok_or_else(|| format!("{bone}: null"))?;
            bones.push(draft.bake(bone, parser).map_err(|e| format!("{bone}: {e}"))?);
        }
        let sounds = markers(&self.sounds, |time, (sound, locator): &Effect| SoundMarker {
            time,
            sound: sound.clone(),
            locator: locator.clone(),
        })?;
        let particles = markers(&self.particles, |time, (effect, locator): &Effect| ParticleMarker {
            time,
            effect: effect.clone(),
            locator: locator.clone(),
        })?;
        let mut instructions = Vec::new();
        for (key, text) in &self.timeline {
            instructions.push(InstructionMarker { time: timestamp(key)?, instructions: text.clone() });
        }
        instructions.sort_by(|a, b| a.time.total_cmp(&b.time));
        let markers = Markers { sounds, particles, instructions };
        Ok(Animation::new(name.to_owned(), length, self.loop_type.clone(), bones, markers))
    }
}

trait Bake {
    fn and_then_bake(self, name: &str, parser: MathParser) -> Result<Animation>;
}

impl Bake for Option<Draft> {
    fn and_then_bake(self, name: &str, parser: MathParser) -> Result<Animation> {
        self.ok_or("null")?.bake(name, parser)
    }
}

fn markers<M>(effects: &[(String, Option<Effect>)], make: impl Fn(f64, &Effect) -> M) -> Result<Vec<M>> {
    let mut timed = Vec::with_capacity(effects.len());
    for (key, effect) in effects {
        let time = timestamp(key)?;
        timed.push((time, make(time, effect.as_ref().ok_or("null")?)));
    }
    timed.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(timed.into_iter().map(|(_, marker)| marker).collect())
}

fn timestamp(text: &str) -> Result<f64> {
    parse_double(text).ok_or_else(|| format!("Invalid timestamp, must be a numerical value: {text}"))
}

impl BoneDraft {
    fn read(json: &Json) -> Result<Self> {
        json.object()?;
        json.string_at("relative_to")?;
        let entry = |key: &str| {
            json.value_at(key).map(Entry::read).transpose().map_err(|e| format!("{key}: {e}"))
        };
        Ok(Self([entry("position")?, entry("rotation")?, entry("scale")?]))
    }

    fn length(&self) -> f64 {
        self.0.iter().flatten().fold(0.0, |longest, entry| java_max(longest, entry.length()))
    }

    fn bake(&self, bone: &str, parser: MathParser) -> Result<BoneAnimation> {
        let [position, rotation, scale] = &self.0;
        let bake = |entry: &Option<Entry>, transform| match entry {
            Some(entry) => entry.bake(transform, parser),
            None => Ok(KeyframeStack::default()),
        };
        let rotation = bake(rotation, Transform::Rotation)?;
        let position = bake(position, Transform::Translation)?;
        Ok(BoneAnimation { bone: bone.to_owned(), frames: [bake(scale, Transform::Scale)?, rotation, position] })
    }
}

impl Entry {
    fn read(json: &Json) -> Result<Self> {
        let entries = match json {
            v if v.is_primitive() => return KeyframeDraft::read(v).map(Self::Single),
            Json::Array(items) if items.is_empty() => {
                return Err("ActorBoneAnimationEntry has an empty keyframes list. This is an invalid animation json".to_owned());
            }
            Json::Array(_) => return KeyframeDraft::read(json).map(Self::Single),
            Json::Object(entries) => entries,
            _ => return Err(format!("ActorBoneAnimationEntry has an unknown keyframe type: {json}")),
        };
        if entries.is_empty() {
            return Err("ActorBoneAnimationEntry has an empty keyframes map. This is an invalid animation json".to_owned());
        }
        if json.get("vector").is_some() {
            return KeyframeDraft::read(json).map(Self::Single);
        }
        let mut frames: Vec<(f64, Option<KeyframeDraft>)> = Vec::with_capacity(entries.len());
        let (mut out_of_order, mut last) = (false, 0.0);
        for (key, value) in entries {
            let time = timestamp(key)?;
            if time < last {
                crate::said::say!("Animation timestamp {time} is out of order! Previous timestamp: {last}");
                out_of_order = true;
            }
            let frame = unless_null(value, KeyframeDraft::read).map_err(|e| format!("{key}: {e}"))?;
            match frames.iter_mut().find(|(t, _)| t.to_bits() == time.to_bits()) {
                Some(taken) => {
                    if taken.1.is_some() {
                        crate::said::say!("Animation has a duplicate timestamp! '{time}'");
                    }
                    taken.1 = frame;
                }
                None => frames.push((time, frame)),
            }
            last = time;
        }
        if out_of_order {
            // The original means to sort them here, but sorts an empty list and goes on with that: the bone doesn't move at all.
            frames.clear();
        }
        Ok(Self::Timed(frames))
    }

    fn length(&self) -> f64 {
        match self {
            Self::Single(_) => 0.0,
            Self::Timed(frames) => frames.iter().fold(0.0, |last, (time, _)| if *time >= last { *time } else { last }),
        }
    }

    fn bake(&self, transform: Transform, parser: MathParser) -> Result<KeyframeStack> {
        let mut out = KeyframeStack::default();
        match self {
            Self::Single(frame) => frame.bake(0.0, transform, true, &mut out, parser)?,
            Self::Timed(frames) => {
                // One keyframe alone has nothing to bend towards.
                let linear = frames.len() == 1;
                for (time, frame) in frames {
                    frame.as_ref().ok_or("null")?.bake(*time, transform, linear, &mut out, parser)?;
                }
            }
        }
        out.iter_mut().for_each(|axis| EasingType::fill_in_neighbours(axis));
        Ok(out)
    }
}

impl KeyframeDraft {
    fn read(json: &Json) -> Result<Self> {
        if !matches!(json, Json::Object(_)) {
            return Ok(Self { values: Some(vector(json)?), easing: None, args: Vec::new(), pre: None, post: None });
        }
        let values = json.value_at("vector").map(vector).transpose()?;
        let easing = json.get("lerp_mode").or_else(|| json.get("easing")).map(Json::as_string).transpose()?;
        let mut args = Vec::new();
        for arg in json.array_at("easingArgs")?.unwrap_or_default() {
            args.push(unless_null(arg, Text::read)?);
        }
        let beside = |key: &str| json.value_at(key).map(|v| Self::read(v).map(Box::new)).transpose();
        Ok(Self { values, easing, args, pre: beside("pre")?, post: beside("post")? })
    }

    /// Adds its keyframes to those of the three axes.
    fn bake(&self, time: f64, transform: Transform, linear: bool, out: &mut KeyframeStack, parser: MathParser) -> Result<()> {
        if self.values.is_none() && self.pre.is_none() && self.post.is_none() {
            crate::said::say!("ActorBoneAnimationKeyframe has no values, pre, or post keyframes!");
            return Ok(());
        }
        if let Some(pre) = &self.pre {
            pre.bake(time - EPSILON, transform, linear, out, parser)?;
        }
        if let Some(values) = &self.values {
            self.add(time, values, transform, linear, out, parser)?;
        }
        if let Some(post) = &self.post {
            post.bake(time + EPSILON, transform, linear, out, parser)?;
        }
        Ok(())
    }

    fn add(
        &self,
        time: f64,
        values: &[Option<Text>; 3],
        transform: Transform,
        linear: bool,
        out: &mut KeyframeStack,
        parser: MathParser,
    ) -> Result<()> {
        let easing = match &self.easing {
            Some(name) if !linear => EasingType::named(name),
            _ => EasingType::LINEAR,
        };
        let mut to = Vec::with_capacity(3);
        for value in values {
            to.push(value.as_ref().ok_or("null")?.compile(parser)?);
        }
        if transform == Transform::Rotation {
            to = to
                .into_iter()
                .enumerate()
                .map(|(axis, value)| parser.to_rad(if axis < 2 { parser.negative(value) } else { value }))
                .collect();
        }
        let mut args = Vec::with_capacity(self.args.len());
        for arg in &self.args {
            args.push(arg.as_ref().ok_or("null")?.compile(parser)?);
        }
        for (axis, to) in out.iter_mut().zip(to) {
            let last = axis.last();
            let length = time - last.map_or(0.0, |l| l.time);
            let from = last.map_or_else(|| to.clone(), |l| l.to.clone());
            axis.push(Keyframe { time, length, from, to, easing: easing.clone(), args: args.clone() });
        }
        Ok(())
    }
}

/// One value for all three axes, or three.
fn vector(json: &Json) -> Result<[Option<Text>; 3]> {
    let all = |v: Option<Text>| [v.clone(), v.clone(), v];
    let read = |v: &Json| unless_null(v, Text::read);
    match json {
        Json::Array(items) => match items.as_slice() {
            [] => Err("ActorBoneAnimationKeyframeValues has an empty keyframe, must contain some value!".to_owned()),
            [one] => read(one).map(all),
            [x, y, z] => Ok([read(x)?, read(y)?, read(z)?]),
            _ => Err(format!("ActorBoneAnimationKeyframeValues has {} values, must be either 1 or 3: {json}", items.len())),
        },
        v => read(v).map(all),
    }
}
