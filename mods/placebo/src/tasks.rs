//! `PlaceboTaskQueue`: things to do at the end of every server tick until they're done.
//!
//! A task that can't go on gives an error: that's told in the log, and only that task ends. A `panic!` ends the game, as everywhere in
//! Horizon.
use std::sync::{Mutex, PoisonError};

use mod_api::{Identifier, ServerHost};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Completed,
}

type Task = Box<dyn FnMut(&mut dyn ServerHost) -> Result<Status, String> + Send>;

struct Waiting {
    id: Identifier,
    delay: i32,
    task: Task,
}

static TASKS: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());

fn tasks<T>(with: impl FnOnce(&mut Vec<Waiting>) -> T) -> T {
    with(&mut TASKS.lock().unwrap_or_else(PoisonError::into_inner))
}

pub fn submit(id: Identifier, task: impl FnMut(&mut dyn ServerHost) -> Result<Status, String> + Send + 'static) {
    submit_delayed(id, 0, task);
}

/// Starts after `delay` ticks have gone by.
pub fn submit_delayed(id: Identifier, delay: i32, task: impl FnMut(&mut dyn ServerHost) -> Result<Status, String> + Send + 'static) {
    tasks(|tasks| tasks.push(Waiting { id, delay, task: Box::new(task) }));
}

pub(crate) fn tick(host: &mut dyn ServerHost) {
    let mut now = tasks(std::mem::take);
    now.retain_mut(|waiting| {
        waiting.delay -= 1;
        if waiting.delay >= 0 {
            return true;
        }
        waiting.delay = 0;
        match (waiting.task)(host) {
            Ok(status) => status == Status::Running,
            Err(error) => {
                log::error!("An exception occurred while running a ticking task with ID {}. It will be terminated.", waiting.id);
                log::error!("{error}");
                false
            }
        }
    });
    // A task may have handed in others.
    tasks(|tasks| {
        now.append(tasks);
        *tasks = now;
    });
}

pub(crate) fn clear() {
    tasks(Vec::clear);
}
