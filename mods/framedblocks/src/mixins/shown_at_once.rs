fn shown_at_once(mut uploads: Uploads) -> Uploads {
    crate::game::api_values::fnr_framedblocks_looks::correct(&mut uploads);
    uploads
}
