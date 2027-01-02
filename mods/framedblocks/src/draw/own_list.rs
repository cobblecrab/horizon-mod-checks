//! Made by tools/framedblocks/assets.py: what a frame shows beside the block inside it. `own.rs` reads it and explains the words.
pub const LIST: &str = "\
framedblocks:framed_activator_rail_slope: rail
framedblocks:framed_bars: solid
framedblocks:framed_bookshelf: sides
 framedblocks:block/framed_bookshelf 0 0 0 0
framedblocks:framed_bouncy_cube: base force marked
 framedblocks:block/framed_bouncy_cube 0 0 0 0
framedblocks:framed_chain: solid
framedblocks:framed_chest: own
facing=east,type=left framedblocks:block/framed_chest_left 0 1 0 0
facing=east,type=right framedblocks:block/framed_chest_right 0 1 0 0
facing=east,type=single framedblocks:block/framed_chest 0 1 0 0
facing=north,type=left framedblocks:block/framed_chest_left 0 0 0 0
facing=north,type=right framedblocks:block/framed_chest_right 0 0 0 0
facing=north,type=single framedblocks:block/framed_chest 0 0 0 0
facing=south,type=left framedblocks:block/framed_chest_left 0 2 0 0
facing=south,type=right framedblocks:block/framed_chest_right 0 2 0 0
facing=south,type=single framedblocks:block/framed_chest 0 2 0 0
facing=west,type=left framedblocks:block/framed_chest_left 0 3 0 0
facing=west,type=right framedblocks:block/framed_chest_right 0 3 0 0
facing=west,type=single framedblocks:block/framed_chest 0 3 0 0
framedblocks:framed_chiseled_bookshelf: sides
 framedblocks:block/framed_chiseled_bookshelf 0 0 0 0
facing=north,slot_0_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_left 0 0 0 0
facing=north,slot_0_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_left 0 0 0 0
facing=north,slot_1_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_mid 0 0 0 0
facing=north,slot_1_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_mid 0 0 0 0
facing=north,slot_2_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_right 0 0 0 0
facing=north,slot_2_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_right 0 0 0 0
facing=north,slot_3_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_left 0 0 0 0
facing=north,slot_3_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_left 0 0 0 0
facing=north,slot_4_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_mid 0 0 0 0
facing=north,slot_4_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_mid 0 0 0 0
facing=north,slot_5_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_right 0 0 0 0
facing=north,slot_5_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_right 0 0 0 0
facing=east,slot_0_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_left 0 1 0 0
facing=east,slot_0_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_left 0 1 0 0
facing=east,slot_1_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_mid 0 1 0 0
facing=east,slot_1_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_mid 0 1 0 0
facing=east,slot_2_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_right 0 1 0 0
facing=east,slot_2_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_right 0 1 0 0
facing=east,slot_3_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_left 0 1 0 0
facing=east,slot_3_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_left 0 1 0 0
facing=east,slot_4_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_mid 0 1 0 0
facing=east,slot_4_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_mid 0 1 0 0
facing=east,slot_5_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_right 0 1 0 0
facing=east,slot_5_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_right 0 1 0 0
facing=south,slot_0_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_left 0 2 0 0
facing=south,slot_0_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_left 0 2 0 0
facing=south,slot_1_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_mid 0 2 0 0
facing=south,slot_1_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_mid 0 2 0 0
facing=south,slot_2_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_right 0 2 0 0
facing=south,slot_2_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_right 0 2 0 0
facing=south,slot_3_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_left 0 2 0 0
facing=south,slot_3_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_left 0 2 0 0
facing=south,slot_4_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_mid 0 2 0 0
facing=south,slot_4_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_mid 0 2 0 0
facing=south,slot_5_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_right 0 2 0 0
facing=south,slot_5_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_right 0 2 0 0
facing=west,slot_0_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_left 0 3 0 0
facing=west,slot_0_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_left 0 3 0 0
facing=west,slot_1_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_mid 0 3 0 0
facing=west,slot_1_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_mid 0 3 0 0
facing=west,slot_2_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_top_right 0 3 0 0
facing=west,slot_2_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_top_right 0 3 0 0
facing=west,slot_3_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_left 0 3 0 0
facing=west,slot_3_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_left 0 3 0 0
facing=west,slot_4_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_mid 0 3 0 0
facing=west,slot_4_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_mid 0 3 0 0
facing=west,slot_5_occupied=false framedblocks:block/framed_chiseled_bookshelf_empty_slot_bottom_right 0 3 0 0
facing=west,slot_5_occupied=true framedblocks:block/framed_chiseled_bookshelf_occupied_slot_bottom_right 0 3 0 0
framedblocks:framed_collapsible_block: base
 framedblocks:block/framed_collapsible_block 0 0 0 0
second: framedblocks:block/framed_collapsible_block_alt 0 0 0 0
framedblocks:framed_collapsible_copycat_block: base
 framedblocks:block/framed_collapsible_copycat_block 0 0 0 0
second: framedblocks:block/framed_collapsible_copycat_block_alt 0 0 0 0
framedblocks:framed_copper_lantern: solid own
hanging=false framedblocks:block/framed_copper_lantern 0 0 0 0
hanging=true framedblocks:block/framed_copper_lantern_hanging 0 0 0 0
chain=metal,hanging=false framedblocks:block/framed_lantern_chain_standing 0 0 0 0
chain=metal,hanging=true framedblocks:block/framed_lantern_chain_hanging 0 0 0 0
framedblocks:framed_copper_torch: solid own
 framedblocks:block/framed_copper_torch 0 0 0 0
framedblocks:framed_copper_wall_torch: solid own
facing=east framedblocks:block/framed_copper_wall_torch 0 0 0 0
facing=north framedblocks:block/framed_copper_wall_torch 0 3 0 0
facing=south framedblocks:block/framed_copper_wall_torch 0 1 0 0
facing=west framedblocks:block/framed_copper_wall_torch 0 2 0 0
framedblocks:framed_cube: base force
solid_bg=true framedblocks:block/framed_underlay 0 0 0 0
alt=false framedblocks:block/framed_cube 0 0 0 0
alt=true framedblocks:block/framed_cube_alt 0 0 0 0
reinforced=true framedblocks:block/framed_reinforcement 0 0 0 0
framedblocks:framed_detector_rail_slope: rail
framedblocks:framed_fancy_activator_rail: solid own
powered=false,shape=ascending_east framedblocks:block/framed_fancy_activator_rail_ascending 0 1 0 0
powered=false,shape=ascending_north framedblocks:block/framed_fancy_activator_rail_ascending 0 0 0 0
powered=false,shape=ascending_south framedblocks:block/framed_fancy_activator_rail_ascending 0 2 0 0
powered=false,shape=ascending_west framedblocks:block/framed_fancy_activator_rail_ascending 0 3 0 0
powered=false,shape=east_west framedblocks:block/framed_fancy_activator_rail 0 3 0 0
powered=false,shape=north_south framedblocks:block/framed_fancy_activator_rail 0 2 0 0
powered=true,shape=ascending_east framedblocks:block/framed_fancy_activator_rail_ascending_on 0 1 0 0
powered=true,shape=ascending_north framedblocks:block/framed_fancy_activator_rail_ascending_on 0 0 0 0
powered=true,shape=ascending_south framedblocks:block/framed_fancy_activator_rail_ascending_on 0 2 0 0
powered=true,shape=ascending_west framedblocks:block/framed_fancy_activator_rail_ascending_on 0 3 0 0
powered=true,shape=east_west framedblocks:block/framed_fancy_activator_rail_on 0 3 0 0
powered=true,shape=north_south framedblocks:block/framed_fancy_activator_rail_on 0 2 0 0
framedblocks:framed_fancy_detector_rail: solid own
powered=false,shape=ascending_east framedblocks:block/framed_fancy_detector_rail_ascending 0 1 0 0
powered=false,shape=ascending_north framedblocks:block/framed_fancy_detector_rail_ascending 0 0 0 0
powered=false,shape=ascending_south framedblocks:block/framed_fancy_detector_rail_ascending 0 2 0 0
powered=false,shape=ascending_west framedblocks:block/framed_fancy_detector_rail_ascending 0 3 0 0
powered=false,shape=east_west framedblocks:block/framed_fancy_detector_rail 0 3 0 0
powered=false,shape=north_south framedblocks:block/framed_fancy_detector_rail 0 2 0 0
powered=true,shape=ascending_east framedblocks:block/framed_fancy_detector_rail_ascending_on 0 1 0 0
powered=true,shape=ascending_north framedblocks:block/framed_fancy_detector_rail_ascending_on 0 0 0 0
powered=true,shape=ascending_south framedblocks:block/framed_fancy_detector_rail_ascending_on 0 2 0 0
powered=true,shape=ascending_west framedblocks:block/framed_fancy_detector_rail_ascending_on 0 3 0 0
powered=true,shape=east_west framedblocks:block/framed_fancy_detector_rail_on 0 3 0 0
powered=true,shape=north_south framedblocks:block/framed_fancy_detector_rail_on 0 2 0 0
framedblocks:framed_fancy_powered_rail: solid own
powered=false,shape=ascending_east framedblocks:block/framed_fancy_powered_rail_ascending 0 1 0 0
powered=false,shape=ascending_north framedblocks:block/framed_fancy_powered_rail_ascending 0 0 0 0
powered=false,shape=ascending_south framedblocks:block/framed_fancy_powered_rail_ascending 0 2 0 0
powered=false,shape=ascending_west framedblocks:block/framed_fancy_powered_rail_ascending 0 3 0 0
powered=false,shape=east_west framedblocks:block/framed_fancy_powered_rail 0 3 0 0
powered=false,shape=north_south framedblocks:block/framed_fancy_powered_rail 0 2 0 0
powered=true,shape=ascending_east framedblocks:block/framed_fancy_powered_rail_ascending_on 0 1 0 0
powered=true,shape=ascending_north framedblocks:block/framed_fancy_powered_rail_ascending_on 0 0 0 0
powered=true,shape=ascending_south framedblocks:block/framed_fancy_powered_rail_ascending_on 0 2 0 0
powered=true,shape=ascending_west framedblocks:block/framed_fancy_powered_rail_ascending_on 0 3 0 0
powered=true,shape=east_west framedblocks:block/framed_fancy_powered_rail_on 0 3 0 0
powered=true,shape=north_south framedblocks:block/framed_fancy_powered_rail_on 0 2 0 0
framedblocks:framed_fancy_rail: solid own
shape=ascending_east framedblocks:block/framed_fancy_rail_ascending 0 1 0 0
shape=ascending_north framedblocks:block/framed_fancy_rail_ascending 0 0 0 0
shape=ascending_south framedblocks:block/framed_fancy_rail_ascending 0 2 0 0
shape=ascending_west framedblocks:block/framed_fancy_rail_ascending 0 3 0 0
shape=east_west framedblocks:block/framed_fancy_rail 0 3 0 0
shape=north_east framedblocks:block/framed_fancy_rail_curved 0 0 0 0
shape=north_south framedblocks:block/framed_fancy_rail 0 2 0 0
shape=north_west framedblocks:block/framed_fancy_rail_curved 0 3 0 0
shape=south_east framedblocks:block/framed_fancy_rail_curved 0 1 0 0
shape=south_west framedblocks:block/framed_fancy_rail_curved 0 2 0 0
framedblocks:framed_fence: solid
framedblocks:framed_fence_gate: solid
framedblocks:framed_flower_pot: solid pot
framedblocks:framed_glowing_item_frame: own
facing=down,map_frame=false framedblocks:block/framed_glowing_item_frame 3 0 0 0
facing=down,map_frame=true framedblocks:block/framed_glowing_item_frame_map 3 0 0 0
facing=east,map_frame=false framedblocks:block/framed_glowing_item_frame 0 3 0 0
facing=east,map_frame=true framedblocks:block/framed_glowing_item_frame_map 0 3 0 0
facing=north,map_frame=false framedblocks:block/framed_glowing_item_frame 0 2 0 0
facing=north,map_frame=true framedblocks:block/framed_glowing_item_frame_map 0 2 0 0
facing=south,map_frame=false framedblocks:block/framed_glowing_item_frame 0 0 0 0
facing=south,map_frame=true framedblocks:block/framed_glowing_item_frame_map 0 0 0 0
facing=up,map_frame=false framedblocks:block/framed_glowing_item_frame 1 0 0 0
facing=up,map_frame=true framedblocks:block/framed_glowing_item_frame_map 1 0 0 0
facing=west,map_frame=false framedblocks:block/framed_glowing_item_frame 0 1 0 0
facing=west,map_frame=true framedblocks:block/framed_glowing_item_frame_map 0 1 0 0
framedblocks:framed_gold_pressure_plate: base plate
 framedblocks:block/framed_gold_cube 0 0 0 0
framedblocks:framed_hanging_sign: own
attached=false,rotation=0 framedblocks:block/framed_hanging_sign 0 0 0 0
attached=false,rotation=1 framedblocks:block/framed_hanging_sign 0 0 0 0
attached=false,rotation=10 framedblocks:block/framed_hanging_sign 0 2 0 0
attached=false,rotation=11 framedblocks:block/framed_hanging_sign 0 2 0 0
attached=false,rotation=12 framedblocks:block/framed_hanging_sign 0 3 0 0
attached=false,rotation=13 framedblocks:block/framed_hanging_sign 0 3 0 0
attached=false,rotation=14 framedblocks:block/framed_hanging_sign 0 3 0 0
attached=false,rotation=15 framedblocks:block/framed_hanging_sign 0 3 0 0
attached=false,rotation=2 framedblocks:block/framed_hanging_sign 0 0 0 0
attached=false,rotation=3 framedblocks:block/framed_hanging_sign 0 0 0 0
attached=false,rotation=4 framedblocks:block/framed_hanging_sign 0 1 0 0
attached=false,rotation=5 framedblocks:block/framed_hanging_sign 0 1 0 0
attached=false,rotation=6 framedblocks:block/framed_hanging_sign 0 1 0 0
attached=false,rotation=7 framedblocks:block/framed_hanging_sign 0 1 0 0
attached=false,rotation=8 framedblocks:block/framed_hanging_sign 0 2 0 0
attached=false,rotation=9 framedblocks:block/framed_hanging_sign 0 2 0 0
attached=true,rotation=0 framedblocks:block/framed_hanging_sign_attached 0 0 0 0
attached=true,rotation=1 framedblocks:block/framed_hanging_sign_attached 0 0 0 0
attached=true,rotation=10 framedblocks:block/framed_hanging_sign_attached 0 2 0 0
attached=true,rotation=11 framedblocks:block/framed_hanging_sign_attached 0 2 0 0
attached=true,rotation=12 framedblocks:block/framed_hanging_sign_attached 0 3 0 0
attached=true,rotation=13 framedblocks:block/framed_hanging_sign_attached 0 3 0 0
attached=true,rotation=14 framedblocks:block/framed_hanging_sign_attached 0 3 0 0
attached=true,rotation=15 framedblocks:block/framed_hanging_sign_attached 0 3 0 0
attached=true,rotation=2 framedblocks:block/framed_hanging_sign_attached 0 0 0 0
attached=true,rotation=3 framedblocks:block/framed_hanging_sign_attached 0 0 0 0
attached=true,rotation=4 framedblocks:block/framed_hanging_sign_attached 0 1 0 0
attached=true,rotation=5 framedblocks:block/framed_hanging_sign_attached 0 1 0 0
attached=true,rotation=6 framedblocks:block/framed_hanging_sign_attached 0 1 0 0
attached=true,rotation=7 framedblocks:block/framed_hanging_sign_attached 0 1 0 0
attached=true,rotation=8 framedblocks:block/framed_hanging_sign_attached 0 2 0 0
attached=true,rotation=9 framedblocks:block/framed_hanging_sign_attached 0 2 0 0
framedblocks:framed_hopper: solid
framedblocks:framed_iron_door: base
 framedblocks:block/framed_iron_cube 0 0 0 0
framedblocks:framed_iron_gate: base
 framedblocks:block/framed_iron_cube 0 0 0 0
framedblocks:framed_iron_pressure_plate: base plate
 framedblocks:block/framed_iron_cube 0 0 0 0
framedblocks:framed_iron_trapdoor: base
 framedblocks:block/framed_iron_cube 0 0 0 0
framedblocks:framed_item_frame: own
facing=down,map_frame=false framedblocks:block/framed_item_frame 3 0 0 0
facing=down,map_frame=true framedblocks:block/framed_item_frame_map 3 0 0 0
facing=east,map_frame=false framedblocks:block/framed_item_frame 0 3 0 0
facing=east,map_frame=true framedblocks:block/framed_item_frame_map 0 3 0 0
facing=north,map_frame=false framedblocks:block/framed_item_frame 0 2 0 0
facing=north,map_frame=true framedblocks:block/framed_item_frame_map 0 2 0 0
facing=south,map_frame=false framedblocks:block/framed_item_frame 0 0 0 0
facing=south,map_frame=true framedblocks:block/framed_item_frame_map 0 0 0 0
facing=up,map_frame=false framedblocks:block/framed_item_frame 1 0 0 0
facing=up,map_frame=true framedblocks:block/framed_item_frame_map 1 0 0 0
facing=west,map_frame=false framedblocks:block/framed_item_frame 0 1 0 0
facing=west,map_frame=true framedblocks:block/framed_item_frame_map 0 1 0 0
framedblocks:framed_ladder: solid
framedblocks:framed_lantern: solid own
hanging=false framedblocks:block/framed_lantern 0 0 0 0
hanging=true framedblocks:block/framed_lantern_hanging 0 0 0 0
chain=metal,hanging=false framedblocks:block/framed_lantern_chain_standing 0 0 0 0
chain=metal,hanging=true framedblocks:block/framed_lantern_chain_hanging 0 0 0 0
framedblocks:framed_large_stone_button: base large_button
 framedblocks:block/framed_stone_cube 0 0 0 0
framedblocks:framed_lattice_block: solid
framedblocks:framed_layered_cube: base
 framedblocks:block/framed_snow_cube 0 0 0 0
framedblocks:framed_lever: solid own
face=ceiling,facing=east,powered=false framedblocks:block/framed_lever_on 2 3 0 0
face=ceiling,facing=east,powered=true framedblocks:block/framed_lever 2 3 0 0
face=ceiling,facing=north,powered=false framedblocks:block/framed_lever_on 2 2 0 0
face=ceiling,facing=north,powered=true framedblocks:block/framed_lever 2 2 0 0
face=ceiling,facing=south,powered=false framedblocks:block/framed_lever_on 2 0 0 0
face=ceiling,facing=south,powered=true framedblocks:block/framed_lever 2 0 0 0
face=ceiling,facing=west,powered=false framedblocks:block/framed_lever_on 2 1 0 0
face=ceiling,facing=west,powered=true framedblocks:block/framed_lever 2 1 0 0
face=floor,facing=east,powered=false framedblocks:block/framed_lever_on 0 1 0 0
face=floor,facing=east,powered=true framedblocks:block/framed_lever 0 1 0 0
face=floor,facing=north,powered=false framedblocks:block/framed_lever_on 0 0 0 0
face=floor,facing=north,powered=true framedblocks:block/framed_lever 0 0 0 0
face=floor,facing=south,powered=false framedblocks:block/framed_lever_on 0 2 0 0
face=floor,facing=south,powered=true framedblocks:block/framed_lever 0 2 0 0
face=floor,facing=west,powered=false framedblocks:block/framed_lever_on 0 3 0 0
face=floor,facing=west,powered=true framedblocks:block/framed_lever 0 3 0 0
face=wall,facing=east,powered=false framedblocks:block/framed_lever_on 1 1 0 0
face=wall,facing=east,powered=true framedblocks:block/framed_lever 1 1 0 0
face=wall,facing=north,powered=false framedblocks:block/framed_lever_on 1 0 0 0
face=wall,facing=north,powered=true framedblocks:block/framed_lever 1 0 0 0
face=wall,facing=south,powered=false framedblocks:block/framed_lever_on 1 2 0 0
face=wall,facing=south,powered=true framedblocks:block/framed_lever 1 2 0 0
face=wall,facing=west,powered=false framedblocks:block/framed_lever_on 1 3 0 0
face=wall,facing=west,powered=true framedblocks:block/framed_lever 1 3 0 0
framedblocks:framed_lightning_rod: solid
framedblocks:framed_obsidian_pressure_plate: base plate
 framedblocks:block/framed_obsidian_cube 0 0 0 0
framedblocks:framed_one_way_window: base window
 framedblocks:block/framed_one_way_window 0 0 0 0
framedblocks:framed_post: solid
framedblocks:framed_powered_rail_slope: rail
framedblocks:framed_rail_slope: rail
framedblocks:framed_redstone_block: base force marked
 framedblocks:block/framed_redstone_block 0 0 0 0
framedblocks:framed_redstone_torch: solid own
lit=false framedblocks:block/framed_redstone_torch_off 0 0 0 0
lit=true framedblocks:block/framed_redstone_torch 0 0 0 0
framedblocks:framed_redstone_wall_torch: solid own
facing=east,lit=false framedblocks:block/framed_redstone_wall_torch_off 0 0 0 0
facing=east,lit=true framedblocks:block/framed_redstone_wall_torch 0 0 0 0
facing=north,lit=false framedblocks:block/framed_redstone_wall_torch_off 0 3 0 0
facing=north,lit=true framedblocks:block/framed_redstone_wall_torch 0 3 0 0
facing=south,lit=false framedblocks:block/framed_redstone_wall_torch_off 0 1 0 0
facing=south,lit=true framedblocks:block/framed_redstone_wall_torch 0 1 0 0
facing=west,lit=false framedblocks:block/framed_redstone_wall_torch_off 0 2 0 0
facing=west,lit=true framedblocks:block/framed_redstone_wall_torch 0 2 0 0
framedblocks:framed_secret_storage: base force
 framedblocks:block/framed_secret_storage 0 0 0 0
framedblocks:framed_shelf: solid shelf
framedblocks:framed_sign: solid
framedblocks:framed_soul_lantern: solid own
hanging=false framedblocks:block/framed_soul_lantern 0 0 0 0
hanging=true framedblocks:block/framed_soul_lantern_hanging 0 0 0 0
chain=metal,hanging=false framedblocks:block/framed_lantern_chain_standing 0 0 0 0
chain=metal,hanging=true framedblocks:block/framed_lantern_chain_hanging 0 0 0 0
framedblocks:framed_soul_torch: solid own
 framedblocks:block/framed_soul_torch 0 0 0 0
framedblocks:framed_soul_wall_torch: solid own
facing=east framedblocks:block/framed_soul_wall_torch 0 0 0 0
facing=north framedblocks:block/framed_soul_wall_torch 0 3 0 0
facing=south framedblocks:block/framed_soul_wall_torch 0 1 0 0
facing=west framedblocks:block/framed_soul_wall_torch 0 2 0 0
framedblocks:framed_stone_button: base button
 framedblocks:block/framed_stone_cube 0 0 0 0
framedblocks:framed_stone_pressure_plate: base plate
 framedblocks:block/framed_stone_cube 0 0 0 0
framedblocks:framed_tank: base force
 framedblocks:block/framed_tank 0 0 0 0
framedblocks:framed_target: target
framedblocks:framed_thick_lattice: solid
framedblocks:framed_torch: solid own
 framedblocks:block/framed_torch 0 0 0 0
framedblocks:framed_wall_hanging_sign: own
facing=east framedblocks:block/framed_wall_hanging_sign 0 3 0 0
facing=north framedblocks:block/framed_wall_hanging_sign 0 2 0 0
facing=south framedblocks:block/framed_wall_hanging_sign 0 0 0 0
facing=west framedblocks:block/framed_wall_hanging_sign 0 1 0 0
framedblocks:framed_wall_sign: solid
framedblocks:framed_wall_torch: solid own
facing=east framedblocks:block/framed_wall_torch 0 0 0 0
facing=north framedblocks:block/framed_wall_torch 0 3 0 0
facing=south framedblocks:block/framed_wall_torch 0 1 0 0
facing=west framedblocks:block/framed_wall_torch 0 2 0 0
";
