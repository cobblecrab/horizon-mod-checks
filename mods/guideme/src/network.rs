//! `OpenGuideRequest`: the server opens a guide for a player.
use crate::ID;
use crate::client::ui::Ui;
use crate::layout::tree::Anchor;
use crate::page::ids;
use mod_api::{PayloadCodec, PayloadId, PlayerRef, Registrar, ServerHost, ToClient};
use std::sync::Arc;

#[derive(PayloadCodec, Clone, Debug, PartialEq)]
pub struct OpenGuide {
    pub guide: String,
    pub page: Option<Place>,
}

/// `PageAnchor`.
#[derive(PayloadCodec, Clone, Debug, PartialEq)]
pub struct Place {
    pub page: String,
    pub place: Option<String>,
}

pub fn register(registrar: &mut dyn Registrar, ui: Arc<Ui>) -> ToClient<OpenGuide> {
    let mut payloads = registrar.payload_handlers();
    let id = PayloadId(format!("{ID}:open_guide"));
    payloads
        .registrar("1.0")
        .play_to_client_typed::<OpenGuide>(id, move |told, cx| {
            let wrong = |_| "not a name".to_owned();
            let guide = ids::read(&told.guide).map_err(wrong)?;
            let anchor = match told.page {
                Some(Place { page, place }) => Some(Anchor {
                    page: ids::read(&page).map_err(wrong)?.into(),
                    place,
                }),
                None => None,
            };
            ui.open_by_name(
                cx.client_host().map_err(|error| format!("{error:?}"))?,
                &guide,
                anchor,
            );
            Ok(())
        })
}

/// `GuidesCommon.openGuide` on a server.
pub fn open(
    host: &mut dyn ServerHost,
    to: &ToClient<OpenGuide>,
    player: PlayerRef,
    guide: &str,
    anchor: Option<&Anchor>,
) {
    let page = anchor.map(|anchor| Place {
        page: anchor.page.to_string(),
        place: anchor.place.clone(),
    });
    if let Err(error) = to.send(
        host,
        player,
        &OpenGuide {
            guide: guide.to_owned(),
            page,
        },
    ) {
        say!("[guideme] a player's guide wasn't opened: {error:?}");
    }
}
