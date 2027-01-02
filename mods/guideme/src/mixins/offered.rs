fn offered(game: &mut Game<'_>, sent: &horizon_protocol::buf::Writer) -> ::core::ops::ControlFlow<()> {
    use horizon_client::command::NodeKind;
    let mut sent = horizon_protocol::buf::Reader::new(&sent.data);
    let (Ok(id), Ok(command)) = (sent.varint(), sent.string(32500)) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let skip = usize::from(command.starts_with('/'));
    let typed = &command[skip..];
    let answer = {
        let tree = crate::game::chat::chat_tree(&game.remote);
        let parsed = tree.parse(typed, &game.ui.registries);
        let (node, start, context) = parsed.context.suggestion_context(typed.len());
        let name = |node: usize| match &tree.nodes[node].kind {
            NodeKind::Argument { name, .. } => Some(name.as_str()),
            _ => None,
        };
        let start = start.min(typed.len());
        let guide = context.nodes.iter().find(|(node, _)| name(*node) == Some("guide"));
        let guide = guide.map(|(_, range)| &typed[range.0..range.1]);
        let ours = context.literals.first().is_some_and(|first| first == "guideme");
        let wanted = tree.nodes[node].children.iter().find_map(|child| name(*child));
        let names = wanted.filter(|_| ours).and_then(|wanted| ::mod_guideme::commands::offered(wanted, guide, &typed[start..]));
        names.map(|names| {
            let units = |text: &str| text.encode_utf16().count();
            ((skip + units(&typed[..start]), units(&typed[start..])), names)
        })
    };
    let Some((range, names)) = answer else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let list: Vec<(String, Option<String>)> = names.into_iter().map(|name| (name, None)).collect();
    game.chat_server_suggestions(id, range, list.clone());
    game.command_block_server_suggestions(id, range, list);
    ::core::ops::ControlFlow::Break(())
}
