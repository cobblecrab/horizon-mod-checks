//! Reads GeckoLib's files whenever the game reads its own: `GeckoLibResources.reload`.
use crate::resources::{ANIMATIONS_FOLDER, Id, MODELS_FOLDER, Resources, replace};
use mod_api::*;
use std::sync::{Arc, Mutex, PoisonError};

/// The models, until the animations are there too.
type Waiting = Arc<Mutex<Option<Resources>>>;

struct Models(Waiting);
struct Animations(Waiting);

pub(crate) fn listen(listeners: &mut dyn ClientReloadListeners) -> Result<(), Box<dyn std::error::Error>> {
    let waiting = Waiting::default();
    let name = |path: &str| Identifier::parse(&format!("geckolib:{path}"));
    listeners.add_listener(name("models")?, FileToIdConverter::json(MODELS_FOLDER)?, Arc::new(Models(waiting.clone())))?;
    listeners.add_listener(name("animations")?, FileToIdConverter::json(ANIMATIONS_FOLDER)?, Arc::new(Animations(waiting)))?;
    listeners.add_dependency(name("models")?, name("animations")?)?;
    Ok(())
}

/// Every file of a folder, under its whole name again.
fn files(context: &ClientReloadContext, folder: &str) -> Vec<(Id, Vec<u8>)> {
    let whole = |id: &Identifier| Id::new(id.namespace(), &format!("{folder}/{}.json", id.path()));
    context.list().filter_map(|id| Some((whole(id), context.read(id)?.to_vec()))).collect()
}

fn failed(error: String) -> ReloadResourceError {
    ReloadResourceError::new(Identifier::parse("geckolib:models").expect("a good name"), std::io::Error::other(error))
}

impl ClientReloadListener for Models {
    fn prepare(&self, context: &ClientReloadContext) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let models = Resources::load(files(context, MODELS_FOLDER), []).map_err(failed)?;
        let waiting = self.0.clone();
        Ok(<dyn ReloadApply>::new(move || *waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some(models)))
    }
}

impl ClientReloadListener for Animations {
    fn prepare(&self, context: &ClientReloadContext) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let animations = Resources::load([], files(context, ANIMATIONS_FOLDER)).map_err(failed)?;
        let waiting = self.0.clone();
        Ok(<dyn ReloadApply>::new(move || {
            let models = waiting.lock().unwrap_or_else(PoisonError::into_inner).take().unwrap_or_default();
            replace(models.with_animations_of(animations));
        }))
    }
}
