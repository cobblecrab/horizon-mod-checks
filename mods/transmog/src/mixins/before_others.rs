fn before_others(call: mod_api::__private::ItemTooltipCall<'_>) -> mod_api::__private::ItemTooltipCall<'_> {
    crate::game::native_hooks::fnr_transmog_looks::before_others(call.lines);
    call
}
