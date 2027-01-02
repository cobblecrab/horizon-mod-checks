fn system_bar(
    chat: &mut Chat,
    atlas: &HudAtlas,
    content: &Text,
    indicator: Option<u32>,
    source: ChatSource,
    ticks: u64,
    focused: bool,
) -> ::core::ops::ControlFlow<()> {
    if indicator.is_none() || !::mod_unrestricted::client::hides_system_bar() {
        return ::core::ops::ControlFlow::Continue(());
    }
    chat.add(atlas, content.clone(), None, source, ticks, focused);
    ::core::ops::ControlFlow::Break(())
}
