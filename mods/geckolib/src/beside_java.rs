//! Answers the questions that the real GeckoLib was asked. `tests/java` has a small set with Java's answers in it. For a big set, with
//! the models of other mods: `GECKOLIB_CASES=cases.txt GECKOLIB_OUT=ours.txt cargo test --release beside_java -- --ignored`,
//! and then compare.py. See TESTING.md.
use crate::animation::{Animation, KeyframeStack};
use crate::controller::{AnimationController, AnimationTest, ControllerState, PlayState};
use crate::easing::EasingType;
use crate::json::Json;
use crate::manager::Manager;
use crate::math::{MathParser, set_variable_value};
use crate::model::Model;
use crate::point::AnimationPoint;
use crate::pose::{Matrix, Pose, Snapshot};
use crate::raw_animation::{LoopType, RawAnimation};
use crate::render_state::{RenderState, tickets};
use crate::resources::Id;
use crate::{animation_file, model_file};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

type Files = HashMap<String, Json>;

fn json<'a>(files: &'a mut Files, path: &str) -> &'a Json {
    files.entry(path.to_owned()).or_insert_with(|| Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap())
}
fn word(text: &str) -> String {
    text.replace([' ', '\n'], "_")
}
fn many(values: &[f32]) -> String {
    values.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(" ")
}
fn still(time: f64) -> ControllerState {
    ControllerState::at(AnimationPoint::new(Arc::new(Animation::wait(100.0)), None, LoopType::PlayOnce, time))
}
fn row(text: &str) -> RawAnimation {
    text.split('>').fold(RawAnimation::begin(), |row, stage| match stage.strip_prefix('~') {
        Some(ticks) => row.then_wait(ticks.parse().unwrap()),
        None => {
            let (name, end) = stage.rsplit_once('/').unwrap();
            row.then(name, if end == "default" { LoopType::Default } else { LoopType::named(end) })
        }
    })
}
fn reset_variables() {
    for (name, value) in [("variable.a", 1.5), ("variable.q", 0.0), ("variable.z", 0.0), ("variable.k", 0.0)] {
        set_variable_value(name, value).unwrap();
    }
}

fn draw(out: &mut String, pose: &Pose) {
    pose.quads(Matrix::IDENTITY, |_, corners, normal, quad| {
        for (at, corner) in corners.iter().zip(quad.corners) {
            writeln!(out, "V {} {} {}", many(at), many(&normal), many(&corner.uv)).unwrap();
        }
    });
}

fn model(out: &mut String, model: &Model) {
    let p = &model.properties;
    let or_null = |v: Option<f32>| v.map_or("null".to_owned(), |v| format!("{v:?}"));
    let (width, height) = (or_null(p.visible_bounds_width), or_null(p.visible_bounds_height));
    writeln!(out, "P {} {} {width} {height}", p.texture_width, p.texture_height).unwrap();
    for bone in &model.bones {
        writeln!(out, "B {} {} {}", word(&bone.name), many(&bone.pivot), many(&bone.rotation)).unwrap();
        for locator in bone.locators.iter().map(|l| &model.locators[*l]) {
            writeln!(out, "L {} {} {}", word(&locator.name), many(&locator.offset), many(&locator.rotation)).unwrap();
        }
    }
    draw(out, &Pose::new(model));
}

fn frames(out: &mut String, name: &str, stack: &KeyframeStack, state: &ControllerState) {
    for (axis, frames) in stack.iter().enumerate() {
        for k in frames {
            write!(out, "K {name}{axis} {:?} {:?}", k.time, k.length).unwrap();
            for value in [&k.from, &k.to].into_iter().chain(&k.args) {
                write!(out, " {:?}", value.get(Some(state))).unwrap();
            }
            out.push('\n');
        }
    }
}

fn animations(out: &mut String, json: &Json) {
    let Ok((all, _)) = animation_file::read(json, MathParser::folding()) else {
        return out.push_str("ERR\n");
    };
    let state = still(0.37);
    for name in all.keys().collect::<BTreeSet<_>>() {
        let animation = &all[name];
        writeln!(out, "A {} {:?} {:?}", word(name), animation.length, animation.loop_type).unwrap();
        let used: BTreeSet<_> = animation.used_variables.iter().map(|v| v.name()).collect();
        writeln!(out, "U {}", used.into_iter().collect::<Vec<_>>().join(" ")).unwrap();
        for bone in &animation.bones {
            writeln!(out, "N {}", word(&bone.bone)).unwrap();
            for (name, stack) in ["s", "r", "t"].into_iter().zip(&bone.frames) {
                frames(out, name, stack, &state);
            }
        }
        let locator = |l: &Option<String>| l.clone().unwrap_or("null".to_owned());
        for m in &animation.markers.sounds {
            writeln!(out, "S {:?} {} {}", m.time, word(&m.sound), locator(&m.locator)).unwrap();
        }
        for m in &animation.markers.particles {
            writeln!(out, "Q {:?} {} {}", m.time, word(&m.effect), locator(&m.locator)).unwrap();
        }
        for m in &animation.markers.instructions {
            writeln!(out, "I {:?} {}", m.time, word(&m.instructions)).unwrap();
        }
    }
}

type Said = Arc<Mutex<String>>;

fn handle(test: &mut AnimationTest, act: &str) -> PlayState {
    let mut answer = PlayState::Stop;
    for part in act.split(',') {
        let Some((kind, value)) = part.split_once(':') else { continue };
        match kind {
            "v" => test.controller.set_speed(value.parse().unwrap()),
            "n" => test.controller.set_transition_ticks(value.parse().unwrap()),
            "a" => test.controller.set_animation_time(value.parse().unwrap()),
            "p" => answer = test.set_and_continue(&row(value)),
            "z" => {
                test.controller.set_animation(&row(value));
                answer = PlayState::Pause;
            }
            _ => {}
        }
    }
    answer
}

fn play(out: &mut String, files: &mut Files, parts: &[&str]) {
    reset_variables();
    let id = Id::new("x", "x");
    let model = model_file::read(&id, json(files, parts[2])).unwrap();
    let (all, _) = animation_file::read(json(files, parts[3]), MathParser::folding()).unwrap();
    let (said, acts) = (Said::default(), Arc::new(Mutex::new(Vec::<String>::new())));
    let mut controllers = Vec::new();
    for (me, setup) in parts[4].split(';').enumerate() {
        let c: Vec<&str> = setup.splitn(6, ',').collect();
        let hear = |kind: &'static str| {
            let said = said.clone();
            move |text: &str| writeln!(said.lock().unwrap(), "{kind} {me} {}", word(text)).unwrap()
        };
        let (sound, particle, instruction, acts) = (hear("ES"), hear("EP"), hear("EI"), acts.clone());
        let mut controller = AnimationController::new(&format!("c{me}"), c[0].parse().unwrap(), move |test| {
            let act = acts.lock().unwrap()[me].clone();
            handle(test, &act)
        })
        .with_speed(c[1].parse().unwrap())
        .triggerable("trig", row(c[5]))
        .on_sound(move |e| sound(&e.marker.sound))
        .on_particle(move |e| particle(&e.marker.effect))
        .on_instruction(move |e| instruction(&e.marker.instructions));
        if c[2] == "1" {
            controller = controller.additive();
        }
        if c[3] != "-" {
            controller = controller.with_easing(EasingType::named(c[3]));
        }
        if c[4] == "1" {
            controller = controller.receive_triggered_animations();
        }
        // Each in a manager of its own, so their lines come in the same order as Java's.
        controllers.push(Manager::new(vec![controller]));
    }
    for (n, frame) in parts[5].split(';').enumerate() {
        let mut pieces = Vec::new();
        for piece in frame.split('~') {
            // A wait in a row of animations has the same sign as the start of an act.
            if piece.starts_with(|c: char| c.is_ascii_digit()) && !pieces.is_empty() {
                let last: &mut String = pieces.last_mut().unwrap();
                write!(last, "~{piece}").unwrap();
            } else {
                pieces.push(piece.to_owned());
            }
        }
        let head: Vec<f64> = pieces.remove(0).split(',').map(|v| v.parse().unwrap()).collect();
        *acts.lock().unwrap() = pieces.clone();
        let mut state = RenderState { age: head[0], partial_tick: head[1] as f32, ..RenderState::default() };
        state.frame.current_tick = head[2];
        state.frame.partial_tick = if head[1] == 1.0 && head[3] == 1.0 { 1.0 } else { 0.5 };
        state.set(&tickets::IS_MOVING, n % 2 == 0);
        writeln!(out, "F {n}").unwrap();
        let mut states = Vec::new();
        for (i, manager) in controllers.iter_mut().enumerate() {
            for act in pieces[i].split(',') {
                match act {
                    "t" => manager.trigger(None, "trig", head[2]),
                    "x" => manager.stop_triggered(None, None),
                    _ => {}
                }
            }
            let found = manager.extract(&(), &state, &|name| all.get(name).cloned()).pop();
            out.push_str(&std::mem::take(&mut *said.lock().unwrap()));
            let c = &manager.controllers()[0];
            let name = |p: Option<&AnimationPoint>| p.map_or("-".to_owned(), |p| word(&p.animation.name));
            let play_state = match c.play_state() {
                PlayState::Continue => "CONTINUE",
                PlayState::Pause => "PAUSE",
                PlayState::Stop => "STOP",
            };
            write!(
                out,
                "C {i} {} {play_state} {:?} {:?} {} {} {} {}",
                found.is_some(),
                c.timeline_time(),
                c.animation_time(),
                name(c.animation_point()),
                c.has_animation_finished(),
                c.is_playing_triggered_animation(),
                c.is_transitioning()
            )
            .unwrap();
            if let Some(s) = &found {
                write!(out, " {:?} {} {}", s.transition_time, s.transition_ticks, name(s.prev_point.as_ref())).unwrap();
                if let Some(prev) = &s.prev_point {
                    write!(out, " {:?}", prev.anim_time).unwrap();
                }
            }
            out.push('\n');
            states.extend(found);
        }
        let mut pose = Pose::new(&model);
        states.iter().for_each(|s| pose.apply(s));
        for (bone, moved) in model.bones.iter().zip(&pose.bones) {
            if *moved != Snapshot::default() {
                let (s, r, t) = (many(&moved.scale), many(&moved.rotate), many(&moved.translate));
                writeln!(out, "X {} {s} {r} {t}", word(&bone.name)).unwrap();
            }
        }
        if n % 9 == 4 {
            draw(out, &pose);
        }
    }
}

fn answers(cases: &str) -> String {
    let (mut out, mut files) = (String::new(), Files::new());
    for line in cases.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let formula = if parts[0] == "MATH" { format!(" {}", parts[2]) } else { String::new() };
        writeln!(out, "# {} {}{formula}", parts[0], parts[1]).unwrap();
        match parts[0] {
            "GEO" => match model_file::read(&Id::new("x", "x"), json(&mut files, parts[1])) {
                Ok(read) => model(&mut out, &read),
                Err(_) => out.push_str("ERR\n"),
            },
            "ANIM" => animations(&mut out, json(&mut files, parts[1])),
            "MATH" => {
                reset_variables();
                match MathParser::new().compile(parts[2]) {
                    Ok(value) => writeln!(out, "M {:?}", value.get(Some(&still(parts[1].parse().unwrap())))).unwrap(),
                    Err(_) => out.push_str("ERR\n"),
                }
            }
            "PLAY" => play(&mut out, &mut files, &parts),
            _ => panic!("{line}"),
        }
    }
    out
}

// Formulas share their variables, so these two never run at the same time: the second only runs when it's asked for by itself.

#[test]
fn like_java() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/java/");
    let cases = std::fs::read_to_string(format!("{folder}cases.txt")).unwrap().replace("tests/java/", folder);
    let java = std::fs::read_to_string(format!("{folder}answers.txt")).unwrap();
    let ours = answers(&cases).replace(folder, "tests/java/");
    let (mut ours, mut java, mut question, mut plays) = (ours.lines(), java.lines().peekable(), "", 0);
    let mut compared = 0;
    while let Some(expected) = java.next() {
        if expected.starts_with("# ") {
            question = expected;
            plays += usize::from(expected.starts_with("# PLAY"));
        }
        // Java stops the game at some of these. What we do then is ours to choose.
        if expected == "ERR" && question.starts_with("# PLAY") {
            let next = java.peek().copied();
            while next.is_some() && ours.clone().next() != next {
                ours.next();
            }
            continue;
        }
        // To keep the file small, the corners are only in it for the first two.
        let got = ours.find(|l| plays < 3 || !l.starts_with("V ")).unwrap_or("(nothing)");
        assert!(same(expected, got), "{question}\nJava: {expected}\nours: {got}");
        compared += 1;
    }
    assert!(compared > 3000, "only {compared} lines");
}

fn same(java: &str, ours: &str) -> bool {
    let loose = java.starts_with("V ") || java.starts_with("X ");
    let (a, b): (Vec<&str>, Vec<&str>) = (java.split_whitespace().collect(), ours.split_whitespace().collect());
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            let number = |t: &str| t.replace("Infinity", "inf").parse::<f64>();
            match (number(a), number(b)) {
                (Ok(a), Ok(b)) if a == b || (a.is_nan() && b.is_nan()) => true,
                (Ok(a), Ok(b)) if loose => !(a.is_finite() || b.is_finite()) || (a - b).abs() <= 2e-4 * a.abs().max(1.0),
                _ => *a == b,
            }
        })
}

#[test]
#[ignore = "needs a big set of questions"]
fn answer() {
    let cases = std::fs::read_to_string(std::env::var("GECKOLIB_CASES").unwrap()).unwrap();
    std::fs::write(std::env::var("GECKOLIB_OUT").unwrap(), answers(&cases)).unwrap();
}
