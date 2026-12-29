fn owner_rest_after(events: Vec<HostEvent>, hub: &mut Hub) -> Vec<HostEvent> {
    crate::game::lan::fnr_imfast::give_back(hub);
    events
}
