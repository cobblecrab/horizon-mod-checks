fn table_kind(node: &Value) -> ::core::ops::ControlFlow<ArgType> {
    if node["parser"] == "minecraft:loot_table" {
        return ::core::ops::ControlFlow::Break(ArgType::ResourceOrId("minecraft:loot_table"));
    }
    ::core::ops::ControlFlow::Continue(())
}
