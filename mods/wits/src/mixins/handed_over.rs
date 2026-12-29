fn handed_over(hand_off: &HandOff) {
    ::mod_wits::kept::comes(hand_off.arrival.dim.id(), hand_off.arrival.position);
}
