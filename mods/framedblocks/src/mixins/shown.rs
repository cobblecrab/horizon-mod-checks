fn shown(
    mut done: (Uploads, Vec<Arc<horizon_client::chunk::Chunk>>),
) -> (Uploads, Vec<Arc<horizon_client::chunk::Chunk>>) {
    crate::game::api_values::fnr_framedblocks_looks::correct(&mut done.0);
    done
}
