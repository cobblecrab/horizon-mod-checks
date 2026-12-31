package testmodels;

import com.geckolib.animatable.GeoItem;
import com.geckolib.animatable.SingletonGeoAnimatable;
import com.geckolib.animatable.instance.AnimatableInstanceCache;
import com.geckolib.animatable.manager.AnimatableManager;
import com.geckolib.animatable.stateless.StatelessGeoBlockEntity;
import com.geckolib.animatable.stateless.StatelessGeoEntity;
import com.geckolib.animatable.stateless.StatelessGeoReplacedEntity;
import com.geckolib.animatable.stateless.StatelessGeoSingletonAnimatable;
import com.geckolib.animation.RawAnimation;
import com.geckolib.animation.object.LoopType;
import com.geckolib.util.GeckoLibUtil;
import com.mojang.brigadier.arguments.StringArgumentType;
import com.mojang.brigadier.context.CommandContext;
import java.util.function.Supplier;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.network.chat.Component;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.entity.monster.zombie.Husk;
import net.minecraft.world.entity.monster.zombie.Zombie;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.BlockEntityType;
import net.minecraft.world.level.block.state.BlockBehaviour;
import net.minecraft.world.level.block.state.BlockState;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.RegisterCommandsEvent;
import net.neoforged.neoforge.event.entity.EntityAttributeCreationEvent;
import net.neoforged.neoforge.registries.DeferredItem;
import net.neoforged.neoforge.registries.DeferredRegister;

/** The other half is horizon/src/lib.rs. See README.md. */
@Mod("testmodels")
public class TestModels {
    static final DeferredRegister.Blocks BLOCKS = DeferredRegister.createBlocks("testmodels");
    static final DeferredRegister.Items ITEMS = DeferredRegister.createItems("testmodels");
    static final DeferredRegister<BlockEntityType<?>> KINDS = DeferredRegister.create(Registries.BLOCK_ENTITY_TYPE, "testmodels");
    static final DeferredRegister.Entities MOBS = DeferredRegister.createEntities("testmodels");

    static final Supplier<Model> MODEL = BLOCKS.registerBlock("model", Model::new, BlockBehaviour.Properties::of);
    static final Supplier<BlockEntityType<Kept>> KIND = KINDS.register("model", () -> new BlockEntityType<>(Kept::new, MODEL.get()));
    static final Supplier<EntityType<Moving>> MOB = MOBS.registerEntityType("mob", Moving::new, MobCategory.MISC, it -> it.sized(.6f, 1.95f).clientTrackingRange(8));
    static final DeferredItem<Wand> WAND = ITEMS.registerItem("wand", Wand::new, it -> it);
    static final Other OTHER = new Other();

    public TestModels(IEventBus bus) {
        ITEMS.registerSimpleBlockItem("model", MODEL);
        BLOCKS.register(bus);
        ITEMS.register(bus);
        KINDS.register(bus);
        MOBS.register(bus);
        bus.addListener((EntityAttributeCreationEvent event) -> event.put(MOB.get(), Zombie.createAttributes().build()));
        SingletonGeoAnimatable.registerSyncedAnimatable(OTHER);
        NeoForge.EVENT_BUS.addListener((RegisterCommandsEvent event) -> event.getDispatcher().register(Commands.literal("testmodels")
            .then(Commands.argument("what", StringArgumentType.word()).then(Commands.argument("how", StringArgumentType.word()).executes(TestModels::run)))));
    }

    static final RawAnimation LONG = RawAnimation.begin().thenLoop("go").thenWait(300).then("hit", LoopType.PLAY_ONCE).thenPlayAndHold("end");

    /** What a movement is asked of: each kind of thing in GeckoLib has its own way to say it. */
    interface Moves {
        void start(String controller, String animation);
        void end(String controller, String animation);
        void play(RawAnimation animation);
        void still(String animation);
        void still(RawAnimation animation);
    }

    static int run(CommandContext<CommandSourceStack> command) {
        var source = command.getSource();
        var moves = moves(source, StringArgumentType.getString(command, "what"));
        if (moves == null) {
            source.sendFailure(Component.literal("nothing here"));
            return 0;
        }
        switch (StringArgumentType.getString(command, "how")) {
            case "start" -> moves.start("main", "go");
            case "find" -> moves.start(null, "hit");
            case "unknown" -> moves.start("nobody", "nothing \u00e9\ud83d\ude00");
            case "end" -> moves.end("main", "go");
            case "end_controller" -> moves.end("main", null);
            case "end_animation" -> moves.end(null, "go");
            case "end_all" -> moves.end(null, null);
            case "play" -> moves.play(RawAnimation.begin().thenPlay("go"));
            case "once" -> moves.play(RawAnimation.begin().then("go", LoopType.PLAY_ONCE));
            case "loop" -> moves.play(RawAnimation.begin().thenLoop("go"));
            case "hold" -> moves.play(RawAnimation.begin().thenPlayAndHold("go"));
            case "long" -> moves.play(LONG);
            case "empty" -> moves.play(RawAnimation.begin());
            case "still" -> moves.still("go");
            case "still_long" -> moves.still(LONG);
            case "number" -> { }
            default -> {
                source.sendFailure(Component.literal("no such order"));
                return 0;
            }
        }
        source.sendSuccess(() -> Component.literal("done"), false);
        return 1;
    }

    static Moves moves(CommandSourceStack source, String what) {
        var level = source.getLevel();
        var entity = source.getEntity();
        if (what.equals("block")) {
            if (!(level.getBlockEntity(BlockPos.containing(source.getPosition())) instanceof Kept kept)) return null;
            return new Moves() {
                public void start(String controller, String animation) { kept.triggerAnim(controller, animation); }
                public void end(String controller, String animation) { kept.stopTriggeredAnim(controller, animation); }
                public void play(RawAnimation animation) { kept.playAnimation(animation); }
                public void still(String animation) { kept.stopAnimation(animation); }
                public void still(RawAnimation animation) { kept.stopAnimation(animation); }
            };
        }
        if (what.equals("mob") && entity instanceof Moving mob) return new Moves() {
            public void start(String controller, String animation) { mob.triggerAnim(controller, animation); }
            public void end(String controller, String animation) { mob.stopTriggeredAnim(controller, animation); }
            public void play(RawAnimation animation) { mob.playAnimation(animation); }
            public void still(String animation) { mob.stopAnimation(animation); }
            public void still(RawAnimation animation) { mob.stopAnimation(animation); }
        };
        if (what.equals("other") && entity != null) return new Moves() {
            public void start(String controller, String animation) { OTHER.triggerAnim(entity, controller, animation); }
            public void end(String controller, String animation) { OTHER.stopTriggeredAnim(entity, controller, animation); }
            public void play(RawAnimation animation) { OTHER.playAnimation(animation, entity); }
            public void still(String animation) { OTHER.stopAnimation(animation, entity); }
            public void still(RawAnimation animation) { OTHER.stopAnimation(animation, entity); }
        };
        var worn = what.equals("worn");
        if (!worn && !what.equals("item") || !(entity instanceof LivingEntity living)) return null;
        ItemStack stack = living.getItemBySlot(worn ? EquipmentSlot.HEAD : EquipmentSlot.MAINHAND);
        if (!(stack.getItem() instanceof Wand wand)) return null;
        var number = GeoItem.getOrAssignId(stack, level);
        return new Moves() {
            public void start(String controller, String animation) {
                if (worn) wand.triggerArmorAnim(entity, number, controller, animation);
                else wand.triggerAnim(entity, number, controller, animation);
            }
            public void end(String controller, String animation) {
                if (worn) wand.stopTriggeredArmorAnim(entity, number, controller, animation);
                else wand.stopTriggeredAnim(entity, number, controller, animation);
            }
            public void play(RawAnimation animation) { wand.playAnimation(animation, entity, worn ? -number : number); }
            public void still(String animation) { wand.stopAnimation(animation, entity, worn ? -number : number); }
            public void still(RawAnimation animation) { wand.stopAnimation(animation, entity, worn ? -number : number); }
        };
    }

    static class Model extends Block implements EntityBlock {
        Model(Properties properties) { super(properties); }
        @Override public BlockEntity newBlockEntity(BlockPos pos, BlockState state) { return new Kept(pos, state); }
    }

    static class Kept extends BlockEntity implements StatelessGeoBlockEntity {
        final AnimatableInstanceCache cache = GeckoLibUtil.createInstanceCache(this);
        Kept(BlockPos pos, BlockState state) { super(KIND.get(), pos, state); }
        @Override public void registerControllers(AnimatableManager.ControllerRegistrar controllers) { }
        @Override public AnimatableInstanceCache getAnimatableInstanceCache() { return cache; }
    }

    static class Moving extends Husk implements StatelessGeoEntity {
        final AnimatableInstanceCache cache = GeckoLibUtil.createInstanceCache(this);
        Moving(EntityType<? extends Moving> kind, Level level) { super(kind, level); }
        @Override public void registerControllers(AnimatableManager.ControllerRegistrar controllers) { }
        @Override public AnimatableInstanceCache getAnimatableInstanceCache() { return cache; }
    }

    static class Other implements StatelessGeoReplacedEntity {
        final AnimatableInstanceCache cache = GeckoLibUtil.createInstanceCache(this);
        @Override public void registerControllers(AnimatableManager.ControllerRegistrar controllers) { }
        @Override public AnimatableInstanceCache getAnimatableInstanceCache() { return cache; }
    }

    static class Wand extends Item implements GeoItem, StatelessGeoSingletonAnimatable {
        final AnimatableInstanceCache cache = GeckoLibUtil.createInstanceCache(this);
        Wand(Properties properties) {
            super(properties);
            GeoItem.registerSyncedAnimatable(this);
        }
        @Override public void registerControllers(AnimatableManager.ControllerRegistrar controllers) { }
        @Override public AnimatableInstanceCache getAnimatableInstanceCache() { return cache; }
    }
}
