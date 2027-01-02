// The messages about server packs and the world's files: `crate::game::server_packs::fnr_toastcontrol`.
use super::ServerPackState;
use horizon_client::toasts::SystemToast;

/// Every one there is. `f` says whether it stays.
pub fn each(packs: &mut ServerPackState, f: &mut dyn FnMut(&mut SystemToast) -> bool) {
    let rest = ::std::iter::once(&mut packs.load_fail).chain(&mut packs.chunk_io);
    for one in packs.notifiers.iter_mut().map(|notifier| &mut notifier.toast).chain(rest) {
        one.take_if(|toast| !f(toast));
    }
}
