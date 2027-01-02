//! How Java writes the properties of blocks. Made by `tools/guideme/Properties.java`.
pub const TABLE: &str = r#"attachment floor,ceiling,single_wall,double_wall net.minecraft.world.level.block.state.properties.BellAttachType FLOOR, CEILING, SINGLE_WALL, DOUBLE_WALL
axis x,y,z net.minecraft.core.Direction$Axis x, y, z
axis x,z net.minecraft.core.Direction$Axis x, z
copper_golem_pose standing,sitting,running,star net.minecraft.world.level.block.CopperGolemStatueBlock$Pose STANDING, SITTING, RUNNING, STAR
creaking_heart_state uprooted,dormant,awake net.minecraft.world.level.block.state.properties.CreakingHeartState uprooted, dormant, awake
east none,low,tall net.minecraft.world.level.block.state.properties.WallSide none, low, tall
east up,side,none net.minecraft.world.level.block.state.properties.RedstoneSide up, side, none
face floor,wall,ceiling net.minecraft.world.level.block.state.properties.AttachFace FLOOR, WALL, CEILING
facing down,north,south,west,east net.minecraft.core.Direction down, north, south, west, east
facing north,east,south,west,up,down net.minecraft.core.Direction north, east, south, west, up, down
facing north,south,west,east net.minecraft.core.Direction north, south, west, east
half top,bottom net.minecraft.world.level.block.state.properties.Half top, bottom
half upper,lower net.minecraft.world.level.block.state.properties.DoubleBlockHalf upper, lower
hinge left,right net.minecraft.world.level.block.state.properties.DoorHingeSide left, right
instrument harp,basedrum,snare,hat,bass,flute,bell,guitar,chime,xylophone,iron_xylophone,cow_bell,didgeridoo,bit,banjo,pling,trumpet,trumpet_exposed,trumpet_oxidized,trumpet_weathered,zombie,skeleton,creeper,dragon,wither_skeleton,piglin,custom_head net.minecraft.world.level.block.state.properties.NoteBlockInstrument HARP, BASEDRUM, SNARE, HAT, BASS, FLUTE, BELL, GUITAR, CHIME, XYLOPHONE, IRON_XYLOPHONE, COW_BELL, DIDGERIDOO, BIT, BANJO, PLING, TRUMPET, TRUMPET_EXPOSED, TRUMPET_OXIDIZED, TRUMPET_WEATHERED, ZOMBIE, SKELETON, CREEPER, DRAGON, WITHER_SKELETON, PIGLIN, CUSTOM_HEAD
leaves none,small,large net.minecraft.world.level.block.state.properties.BambooLeaves none, small, large
mode compare,subtract net.minecraft.world.level.block.state.properties.ComparatorMode compare, subtract
mode save,load,corner,data net.minecraft.world.level.block.state.properties.StructureMode SAVE, LOAD, CORNER, DATA
mode start,log,fail,accept net.minecraft.world.level.block.state.properties.TestBlockMode START, LOG, FAIL, ACCEPT
north none,low,tall net.minecraft.world.level.block.state.properties.WallSide none, low, tall
north up,side,none net.minecraft.world.level.block.state.properties.RedstoneSide up, side, none
orientation down_east,down_north,down_south,down_west,up_east,up_north,up_south,up_west,west_up,east_up,north_up,south_up net.minecraft.core.FrontAndTop DOWN_EAST, DOWN_NORTH, DOWN_SOUTH, DOWN_WEST, UP_EAST, UP_NORTH, UP_SOUTH, UP_WEST, WEST_UP, EAST_UP, NORTH_UP, SOUTH_UP
part head,foot net.minecraft.world.level.block.state.properties.BedPart head, foot
sculk_sensor_phase inactive,active,cooldown net.minecraft.world.level.block.state.properties.SculkSensorPhase inactive, active, cooldown
shape north_south,east_west,ascending_east,ascending_west,ascending_north,ascending_south net.minecraft.world.level.block.state.properties.RailShape north_south, east_west, ascending_east, ascending_west, ascending_north, ascending_south
shape north_south,east_west,ascending_east,ascending_west,ascending_north,ascending_south,south_east,south_west,north_west,north_east net.minecraft.world.level.block.state.properties.RailShape north_south, east_west, ascending_east, ascending_west, ascending_north, ascending_south, south_east, south_west, north_west, north_east
shape straight,inner_left,inner_right,outer_left,outer_right net.minecraft.world.level.block.state.properties.StairsShape straight, inner_left, inner_right, outer_left, outer_right
side_chain unconnected,right,center,left net.minecraft.world.level.block.state.properties.SideChainPart unconnected, right, center, left
south none,low,tall net.minecraft.world.level.block.state.properties.WallSide none, low, tall
south up,side,none net.minecraft.world.level.block.state.properties.RedstoneSide up, side, none
thickness tip_merge,tip,frustum,middle,base net.minecraft.world.level.block.state.properties.DripstoneThickness tip_merge, tip, frustum, middle, base
tilt none,unstable,partial,full net.minecraft.world.level.block.state.properties.Tilt NONE, UNSTABLE, PARTIAL, FULL
trial_spawner_state inactive,waiting_for_players,active,waiting_for_reward_ejection,ejecting_reward,cooldown net.minecraft.world.level.block.entity.trialspawner.TrialSpawnerState INACTIVE, WAITING_FOR_PLAYERS, ACTIVE, WAITING_FOR_REWARD_EJECTION, EJECTING_REWARD, COOLDOWN
type normal,sticky net.minecraft.world.level.block.state.properties.PistonType normal, sticky
type single,left,right net.minecraft.world.level.block.state.properties.ChestType SINGLE, LEFT, RIGHT
type top,bottom,double net.minecraft.world.level.block.state.properties.SlabType top, bottom, double
vault_state inactive,active,unlocking,ejecting net.minecraft.world.level.block.entity.vault.VaultState INACTIVE, ACTIVE, UNLOCKING, EJECTING
vertical_direction up,down net.minecraft.core.Direction up, down
west none,low,tall net.minecraft.world.level.block.state.properties.WallSide none, low, tall
west up,side,none net.minecraft.world.level.block.state.properties.RedstoneSide up, side, none
"#;
