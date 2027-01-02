fn rails(off: bool, state: BlockStateId) -> bool {
    off || ::mod_framedblocks::rails::done(|| api_values::TryIntoApi::try_into_api(&state).ok())
}
