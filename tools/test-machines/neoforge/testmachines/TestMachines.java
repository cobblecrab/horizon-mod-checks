package testmachines;

import com.mojang.serialization.Codec;
import java.util.function.Supplier;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.component.DataComponentType;
import net.minecraft.core.registries.Registries;
import net.minecraft.network.codec.ByteBufCodecs;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.BlockEntityTicker;
import net.minecraft.world.level.block.entity.BlockEntityType;
import net.minecraft.world.level.block.state.BlockBehaviour;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.Fluids;
import net.minecraft.world.level.storage.ValueInput;
import net.minecraft.world.level.storage.ValueOutput;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.capabilities.Capabilities;
import net.neoforged.neoforge.capabilities.RegisterCapabilitiesEvent;
import net.neoforged.neoforge.registries.DeferredItem;
import net.neoforged.neoforge.registries.DeferredRegister;
import net.neoforged.neoforge.transfer.energy.ItemAccessEnergyHandler;
import net.neoforged.neoforge.transfer.fluid.FluidResource;
import net.neoforged.neoforge.transfer.fluid.FluidStacksResourceHandler;
import net.neoforged.neoforge.transfer.transaction.Transaction;

/** The other half is horizon/src/lib.rs. See README.md. */
@Mod("testmachines")
public class TestMachines {
    static final DeferredRegister.Blocks BLOCKS = DeferredRegister.createBlocks("testmachines");
    static final DeferredRegister.Items ITEMS = DeferredRegister.createItems("testmachines");
    static final DeferredRegister<BlockEntityType<?>> KINDS = DeferredRegister.create(Registries.BLOCK_ENTITY_TYPE, "testmachines");
    static final DeferredRegister.DataComponents COMPONENTS =
        DeferredRegister.createDataComponents(Registries.DATA_COMPONENT_TYPE, "testmachines");

    static final Supplier<DataComponentType<Integer>> ENERGY = COMPONENTS.registerComponentType(
        "energy", it -> it.persistent(Codec.INT).networkSynchronized(ByteBufCodecs.VAR_INT));

    static final Supplier<Machine> TESTER = BLOCKS.registerBlock("power_tester", Machine::new, BlockBehaviour.Properties::of);
    static final Supplier<BlockEntityType<Kept>> KIND =
        KINDS.register("power_tester", () -> new BlockEntityType<>(Kept::new, TESTER.get()));

    static final Supplier<LiquidMachine> LIQUIDS = BLOCKS.registerBlock("liquid_tester", LiquidMachine::new, BlockBehaviour.Properties::of);
    static final Supplier<BlockEntityType<LiquidKept>> LIQUID_KIND =
        KINDS.register("liquid_tester", () -> new BlockEntityType<>(LiquidKept::new, LIQUIDS.get()));

    static final Supplier<Tank> TANK = BLOCKS.registerBlock("liquid_tank", Tank::new, BlockBehaviour.Properties::of);
    static final Supplier<BlockEntityType<TankKept>> TANK_KIND =
        KINDS.register("liquid_tank", () -> new BlockEntityType<>(TankKept::new, TANK.get()));

    static final DeferredItem<Item> BATTERY = ITEMS.registerItem("battery", Item::new, it -> it.stacksTo(1));
    static final DeferredItem<Item> SLOW = ITEMS.registerItem("slow_battery", Item::new, it -> it.stacksTo(1));
    static final DeferredItem<Item> DEEP = ITEMS.registerItem("deep_battery", Item::new, it -> it.stacksTo(1));
    static final DeferredItem<Item> SMALL = ITEMS.registerItem("small_battery", Item::new, it -> it.stacksTo(16));
    static final DeferredItem<Item> COAL = ITEMS.registerItem("coal_battery", Item::new, it -> it.stacksTo(1));

    public TestMachines(IEventBus bus) {
        for (var name : new String[] {"ash", "twig"}) ITEMS.registerItem(name, Item::new, it -> it);
        ITEMS.registerItem("jar", Item::new, it -> it.stacksTo(16).craftRemainder(Items.GLASS_BOTTLE));
        ITEMS.registerSimpleBlockItem("power_tester", TESTER);
        ITEMS.registerSimpleBlockItem("liquid_tester", LIQUIDS);
        ITEMS.registerSimpleBlockItem("liquid_tank", TANK);
        BLOCKS.register(bus);
        ITEMS.register(bus);
        KINDS.register(bus);
        COMPONENTS.register(bus);
        bus.addListener(TestMachines::capabilities);
    }

    static void capabilities(RegisterCapabilitiesEvent event) {
        event.registerBlockEntity(Capabilities.Fluid.BLOCK, TANK_KIND.get(), (kept, side) -> kept.held);
        holds(event, BATTERY, 10_000, 10_000);
        holds(event, SLOW, 1_000, 30);
        holds(event, DEEP, 2_000_000_000, 2_000_000_000);
        holds(event, SMALL, 1_000, 1_000);
        holds(event, COAL, 10_000, 10_000);
    }

    static void holds(RegisterCapabilitiesEvent event, DeferredItem<Item> item, int most, int atOnce) {
        event.registerItem(Capabilities.Energy.ITEM, (stack, access) -> new ItemAccessEnergyHandler(access, ENERGY.get(), most, atOnce, most), item);
    }

    static class Machine extends Block implements EntityBlock {
        Machine(Properties properties) {
            super(properties);
        }

        @Override
        public BlockEntity newBlockEntity(BlockPos pos, BlockState state) {
            return new Kept(pos, state);
        }

        @Override
        public <T extends BlockEntity> BlockEntityTicker<T> getTicker(Level level, BlockState state, BlockEntityType<T> type) {
            return level.isClientSide() ? null : (l, pos, s, kept) -> ((Kept) kept).tick(l, pos);
        }
    }

    static class Kept extends BlockEntity {
        int push, pushed, pull, pulled, amount = -1, capacity = -1;

        Kept(BlockPos pos, BlockState state) {
            this(KIND.get(), pos, state);
        }

        Kept(BlockEntityType<?> kind, BlockPos pos, BlockState state) {
            super(kind, pos, state);
        }

        void tick(Level level, BlockPos pos) {
            for (var side : Direction.values()) {
                var there = level.getCapability(Capabilities.Energy.BLOCK, pos.relative(side), side.getOpposite());
                if (there == null) continue;
                try (var move = Transaction.openRoot()) {
                    if (push > 0) pushed += there.insert(push, move);
                    if (pull > 0) pulled += there.extract(pull, move);
                    move.commit();
                }
            }
            var below = level.getCapability(Capabilities.Energy.BLOCK, pos.below(), null);
            amount = below == null ? -1 : (int) below.getAmountAsLong();
            capacity = below == null ? -1 : (int) below.getCapacityAsLong();
            setChanged();
        }

        @Override
        protected void loadAdditional(ValueInput input) {
            super.loadAdditional(input);
            push = input.getIntOr("push", 0);
            pushed = input.getIntOr("pushed", 0);
            pull = input.getIntOr("pull", 0);
            pulled = input.getIntOr("pulled", 0);
            amount = input.getIntOr("amount", -1);
            capacity = input.getIntOr("capacity", -1);
        }

        @Override
        protected void saveAdditional(ValueOutput output) {
            super.saveAdditional(output);
            output.putInt("push", push);
            output.putInt("pushed", pushed);
            output.putInt("pull", pull);
            output.putInt("pulled", pulled);
            output.putInt("amount", amount);
            output.putInt("capacity", capacity);
        }
    }

    static class LiquidMachine extends Machine {
        LiquidMachine(Properties properties) {
            super(properties);
        }

        @Override
        public BlockEntity newBlockEntity(BlockPos pos, BlockState state) {
            return new LiquidKept(pos, state);
        }
    }

    static class LiquidKept extends Kept {
        LiquidKept(BlockPos pos, BlockState state) {
            super(LIQUID_KIND.get(), pos, state);
        }

        @Override
        void tick(Level level, BlockPos pos) {
            var water = FluidResource.of(Fluids.WATER);
            for (var side : Direction.values()) {
                var there = level.getCapability(Capabilities.Fluid.BLOCK, pos.relative(side), side.getOpposite());
                if (there == null) continue;
                try (var move = Transaction.openRoot()) {
                    if (push > 0) pushed += there.insert(0, water, push, move);
                    var held = there.getResource(0);
                    if (pull > 0 && !held.isEmpty()) pulled += there.extract(0, held, pull, move);
                    move.commit();
                }
            }
            var below = level.getCapability(Capabilities.Fluid.BLOCK, pos.below(), null);
            amount = below == null ? -1 : below.getAmountAsInt(0);
            capacity = below == null ? -1 : below.getCapacityAsInt(0, water);
            setChanged();
        }
    }

    static class Tank extends Block implements EntityBlock {
        Tank(Properties properties) {
            super(properties);
        }

        @Override
        public BlockEntity newBlockEntity(BlockPos pos, BlockState state) {
            return new TankKept(pos, state);
        }
    }

    static class TankKept extends BlockEntity {
        final FluidStacksResourceHandler held = new FluidStacksResourceHandler(1, 5000) {
            @Override
            protected void onContentsChanged(int index, net.neoforged.neoforge.fluids.FluidStack before) {
                setChanged();
            }
        };

        TankKept(BlockPos pos, BlockState state) {
            super(TANK_KIND.get(), pos, state);
        }

        @Override
        protected void loadAdditional(ValueInput input) {
            super.loadAdditional(input);
            held.deserialize(input);
        }

        @Override
        protected void saveAdditional(ValueOutput output) {
            super.saveAdditional(output);
            held.serialize(output);
        }
    }
}
