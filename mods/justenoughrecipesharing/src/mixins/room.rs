// `ChatComponentMixin`: empty lines below a message with a shared recipe, however often the game lays the chat out again.
fn room(chat: &mut Chat, message: &Message, count: usize) -> usize {
    let mark = |span: &crate::text::Span| ::mod_justenoughrecipesharing::message::marked(span.style.insertion.as_deref()?);
    // Without any line of its own the message is hidden, because the player searches for something else.
    let Some(recipe) = message.content.spans.iter().find_map(mark).filter(|_| count > 0) else { return count };
    let rows = ::mod_justenoughrecipesharing::chat::lines(recipe, chat.options.line_height());
    if rows > 0 {
        ::mod_justenoughrecipesharing::chat::came(message.added);
    }
    let Some(whole) = chat.lines.front().map(|line| line.message.clone()) else { return count };
    let capacity = chat.history_capacity();
    for from_bottom in (0..rows).rev() {
        let row = ::mod_justenoughrecipesharing::message::Row { recipe, from_bottom, added: message.added };
        let style = Style { insertion: Some(row.mark()), ..Style::default() };
        if chat.lines.len() >= capacity {
            chat.lines.pop_back();
        }
        chat.lines.push_front(Line {
            added: message.added,
            content: Text::from_spans(vec![crate::text::Span::new("", style)]),
            tag: message.tag.clone(),
            message: whole.clone(),
        });
    }
    count + rows
}
