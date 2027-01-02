fn require(
    game: &Game<'_>,
    player: u128,
    cancel: &mut bool,
    reason: &mut Option<Text>,
) -> ::core::ops::ControlFlow<()> {
    let Some(refusal) = ::mod_unrestricted::settings::refusal() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let guest = game.lan.as_ref().and_then(|host| host.hub.guests.iter().find(|guest| guest.uuid == player));
    let lacks_it = guest.is_some_and(|guest| {
        let play = horizon_protocol::payload_negotiation::Phase::Play;
        let has_it = |peer: &horizon_client::raw_payloads::Peer| {
            peer.send_refusal(play, ::mod_unrestricted::CHANNEL).is_none()
        };
        !guest.is_fake()
            && guest.address != horizon_client::lan::conn::MEMORY_ADDRESS
            && !guest.sender.payload_transport().epoch().is_some_and(|epoch| has_it(&epoch.peer))
    });
    if !lacks_it {
        return ::core::ops::ControlFlow::Continue(());
    }
    let shown = ::std::format!("{player:032x}");
    let id = [&shown[..8], &shown[8..12], &shown[12..16], &shown[16..20], &shown[20..]].join("-");
    let name = guest.map_or("", |guest| guest.name.as_str());
    let without_colours = refusal.split('§').enumerate().map(|(at, part)| match part.chars().next() {
        Some(code) if at > 0 => &part[code.len_utf8()..],
        _ => part,
    });
    let said: ::std::string::String = without_colours.collect();
    crate::game::dedicated::log("INFO", &::std::format!("{name} ({id}) lost connection: {said}"));
    *cancel = true;
    *reason = Some(Text::literal(refusal));
    ::core::ops::ControlFlow::Break(())
}
