fn vehicle_move(
    game: &mut Game<'_>,
    conn: u32,
    p: &play::MoveVehicleRequest,
) -> ::core::ops::ControlFlow<()> {
    fnr_imfast::MoveVehicle::fnr_imfast_move_vehicle(game, conn, p);
    ::core::ops::ControlFlow::Break(())
}
