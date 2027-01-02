fn arms(
    game: &Game<'_>,
    entity: u32,
    mob: &Mob,
    held: [Option<&horizon_client::items::ItemStack>; 2],
) -> ::core::ops::ControlFlow<[Option<horizon_core::arm_pose::ArmPose>; 2]> {
    crate::game::native_hooks::fnr_transmog_looks::arms(game, mob, held, |mob, held| game.held_arm_poses_with_stacks(entity, mob, held))
}
