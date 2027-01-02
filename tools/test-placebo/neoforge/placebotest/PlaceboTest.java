package placebotest;

import com.google.gson.JsonParser;
import com.mojang.brigadier.arguments.StringArgumentType;
import com.mojang.serialization.Codec;
import com.mojang.serialization.JsonOps;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import dev.shadowsoffire.placebo.codec.CodecProvider;
import dev.shadowsoffire.placebo.config.Configuration;
import dev.shadowsoffire.placebo.dynreg.RegistrySerializer;
import dev.shadowsoffire.placebo.dynreg.WeightedDynamicRegistry;
import dev.shadowsoffire.placebo.dynreg.tag.DynamicHolderSet;
import dev.shadowsoffire.placebo.dynreg.tag.DynamicTagKey;
import dev.shadowsoffire.placebo.events.AnvilLandEvent;
import dev.shadowsoffire.placebo.json.ChancedEffectInstance;
import dev.shadowsoffire.placebo.json.RandomAttributeModifier;
import dev.shadowsoffire.placebo.payloads.ButtonClickPayload;
import dev.shadowsoffire.placebo.systems.gear.GearSet;
import dev.shadowsoffire.placebo.systems.gear.GearSetRegistry;
import dev.shadowsoffire.placebo.util.CachedObject;
import dev.shadowsoffire.placebo.util.EnchantmentUtils;
import dev.shadowsoffire.placebo.util.PlaceboTaskQueue;
import dev.shadowsoffire.placebo.util.StepFunction;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import java.util.stream.Collectors;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.EntityArgument;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.RandomSource;
import net.minecraft.world.SimpleContainer;
import net.minecraft.world.SimpleMenuProvider;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.inventory.ChestMenu;
import net.minecraft.world.inventory.MenuType;
import net.minecraft.world.item.ItemStack;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.event.lifecycle.FMLCommonSetupEvent;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.RegisterCommandsEvent;
import net.neoforged.neoforge.event.tick.ServerTickEvent;
import org.slf4j.LoggerFactory;

/** Calls every part of Placebo that a server can show. The other half is ../../horizon/src/lib.rs, and ../../README.md has what each does. */
@Mod("placebotest")
public class PlaceboTest {
    interface Thing extends CodecProvider<Thing>, WeightedDynamicRegistry.ILuckyWeighted, WeightedDynamicRegistry.IDimensional {
        String told();
    }

    record Plain(int weight, float quality, List<Identifier> in, DynamicHolderSet<GearSet> sets) implements Thing {
        static final Codec<Plain> CODEC = RecordCodecBuilder.create(i -> i.group(
            Codec.INT.fieldOf("weight").forGetter(Plain::weight),
            Codec.FLOAT.optionalFieldOf("quality", 0F).forGetter(Plain::quality),
            Identifier.CODEC.listOf().optionalFieldOf("dimensions", List.of()).forGetter(Plain::in),
            DynamicHolderSet.codec(GearSetRegistry.INSTANCE).optionalFieldOf("sets", DynamicHolderSet.empty()).forGetter(Plain::sets)).apply(i, Plain::new));

        public Codec<? extends Thing> getCodec() { return CODEC; }
        public int getWeight() { return this.weight; }
        public float getQuality() { return this.quality; }
        public Set<Identifier> getDimensions() { return new HashSet<>(this.in); }
        public String told() { return "plain " + this.weight + " of " + names(this.sets); }
    }

    record Numbered(int number) implements Thing {
        static final Codec<Numbered> CODEC = RecordCodecBuilder.create(i -> i.group(Codec.INT.fieldOf("number").forGetter(Numbered::number)).apply(i, Numbered::new));

        public Codec<? extends Thing> getCodec() { return CODEC; }
        public int getWeight() { return this.number; }
        public float getQuality() { return 0; }
        public Set<Identifier> getDimensions() { return null; }
        public String told() { return "numbered " + this.number; }
    }

    static class Things extends WeightedDynamicRegistry<Thing> {
        static final Things INSTANCE = new Things();

        Things() {
            super(LoggerFactory.getLogger("placebotest"), id("things"), RegistrySerializer.<Thing>subtypedSynced("Thing")
                .register(id("plain"), Plain.CODEC).registerDefault(id("numbered"), Numbered.CODEC));
        }
    }

    static class Window extends ChestMenu implements ButtonClickPayload.IButtonContainer {
        final Player player;

        Window(int id, Inventory bag, Player player) {
            super(MenuType.GENERIC_9x1, id, bag, new SimpleContainer(9), 1);
            this.player = player;
        }

        public void onButtonClick(int button) { CLICKED.computeIfAbsent(this.player.getUUID(), k -> new ArrayList<>()).add(button); }
    }

    static final Map<UUID, List<Integer>> CLICKED = new HashMap<>();
    static final Map<String, List<Integer>> TOLD = new HashMap<>();
    static final Map<String, List<String>> LANDED = new HashMap<>();
    static int ticks, worked;
    static String settings;

    static Identifier id(String path) { return Identifier.fromNamespaceAndPath("placebotest", path); }
    static String names(DynamicHolderSet<GearSet> sets) { return sets.stream().map(one -> one.getId().toString()).collect(Collectors.joining(",")); }
    static DynamicTagKey<GearSet> tag(String name) { return DynamicTagKey.create(GearSetRegistry.INSTANCE, Identifier.parse(name)); }

    static <T> T read(CommandSourceStack source, Codec<T> codec, String json) {
        return codec.parse(source.registryAccess().createSerializationContext(JsonOps.INSTANCE), JsonParser.parseString(json)).getOrThrow();
    }

    static void settings() {
        Configuration file = new Configuration("placebotest");
        file.setTitle("Test Settings");
        file.setComment("For the twin run.\nTwo lines.");
        file.setCategoryComment("numbers", "All the numbers");
        StringBuilder all = new StringBuilder();
        all.append(file.getBoolean("On", "general", true, "Yes or no")).append(' ');
        all.append(file.getInt("Whole", "numbers", 5, -10, 10, "A whole number")).append(' ');
        all.append(file.getFloat("Part", "numbers", 0.5F, 0F, 2F, "A part")).append(' ');
        all.append(file.getString("Name", "general.names", "one two", "A name")).append(' ');
        all.append(String.join("|", file.getStringList("Names", "general.names", new String[] { "a", "b c" }, "Some names")));
        if (file.hasChanged()) file.save();
        settings = all.toString();
    }

    static String picks(java.util.function.Supplier<String> one) {
        StringBuilder all = new StringBuilder();
        for (int i = 0; i < 20; i++) all.append(one.get()).append(' ');
        return all.toString();
    }

    static String ask(CommandSourceStack source, String what, String with) throws Exception {
        GearSetRegistry sets = GearSetRegistry.INSTANCE;
        String[] words = with.split(" ");
        switch (what) {
            case "sets":
                return sets.getKeys().stream().map(one -> one + "=" + sets.getValue(one).getWeight() + "/" + sets.getValue(one).getQuality()).collect(Collectors.joining(" "));
            case "things":
                return Things.INSTANCE.getKeys().stream().map(one -> one + "=" + Things.INSTANCE.getValue(one).told()).collect(Collectors.joining("; "));
            case "tag":
                return sets.getTag(tag(with)).map(PlaceboTest::names).orElse("no such tag");
            case "holder":
                return String.valueOf(sets.holder(Identifier.parse(with)).isBound());
            case "pick": {
                RandomSource random = RandomSource.create(Long.parseLong(words[0]));
                float luck = Float.parseFloat(words[1]);
                DynamicHolderSet<GearSet> only = words.length < 3 ? null
                    : read(source, DynamicHolderSet.codec(sets), words[2].startsWith("#") ? '"' + words[2] + '"' : "[\"" + words[2].replace(",", "\",\"") + "\"]");
                return picks(() -> {
                    GearSet one = sets.getRandomSet(random, luck, only);
                    return one == null ? "-" : sets.getKey(one).toString();
                });
            }
            case "pick_things": {
                RandomSource random = RandomSource.create(Long.parseLong(words[0]));
                return picks(() -> {
                    Thing one = Things.INSTANCE.getRandomItem(random, Float.parseFloat(words[1]), WeightedDynamicRegistry.IDimensional.createPredicate(Identifier.parse(words[2])));
                    return one == null ? "-" : Things.INSTANCE.getKey(one).toString();
                });
            }
            case "task": {
                int start = ticks, times = Integer.parseInt(words[2]);
                List<Integer> told = new ArrayList<>();
                TOLD.put(words[0], told);
                PlaceboTaskQueue.Task task = () -> {
                    told.add(ticks - start);
                    return told.size() < times ? PlaceboTaskQueue.Status.RUNNING : PlaceboTaskQueue.Status.COMPLETED;
                };
                int delay = Integer.parseInt(words[1]);
                if (delay == 0) PlaceboTaskQueue.submitTask(id(words[0]), task);
                else PlaceboTaskQueue.submitDelayedTask(id(words[0]), delay, task);
                return "handed in";
            }
            case "broken": {
                List<Integer> told = new ArrayList<>();
                TOLD.put(words[0], told);
                PlaceboTaskQueue.submitDelayedTask(id(words[0]), Integer.parseInt(words[1]), () -> {
                    told.add(-1);
                    throw new IllegalStateException("on purpose");
                });
                return "handed in";
            }
            case "told":
                return with + ": " + TOLD.getOrDefault(with, List.of());
            case "landed":
                return "landed: " + LANDED.getOrDefault(with, List.of());
            case "step": {
                StepFunction step = read(source, StepFunction.CODEC, with);
                StringBuilder all = new StringBuilder();
                for (float level : new float[] { 0F, 0.2F, 0.5F, 0.77F, 1F }) all.append(Float.floatToIntBits(step.get(level))).append('/').append(step.getInt(level)).append(' ');
                return all.toString();
            }
            case "settings":
                return settings;
            case "file":
                return Files.exists(Path.of(with)) ? Files.readString(Path.of(with)).replace("\r", "") : "no such file";
            case "files":
                try (var all = Files.list(Path.of(with))) {
                    return all.map(one -> one.getFileName().toString().replaceAll("[0-9]+", "N")).filter(one -> one.startsWith("placebo")).sorted().collect(Collectors.joining(" "));
                }
            default:
                return "unknown";
        }
    }

    static String to(CommandSourceStack source, LivingEntity who, String what, String with) {
        GearSetRegistry sets = GearSetRegistry.INSTANCE;
        switch (what) {
            case "gear":
                sets.getValue(Identifier.parse(with)).apply(who);
                return "wears " + with;
            case "gear_of": {
                String[] words = with.split(" ");
                GearSet one = sets.getRandomFromTag(tag(words[1]), RandomSource.create(Long.parseLong(words[0])), 0F);
                if (one != null) one.apply(who);
                return "wears " + (one == null ? "-" : sets.getKey(one));
            }
            case "modify":
                read(source, RandomAttributeModifier.CODEC, with).apply(RandomSource.create(42), who);
                return "changed";
            case "effect":
                who.addEffect(read(source, ChancedEffectInstance.CODEC, with).create(RandomSource.create(7), 1000));
                return "given";
            case "pay": {
                Player player = (Player) who;
                int had = EnchantmentUtils.getExperience(player);
                boolean paid = EnchantmentUtils.chargeExperience(player, Integer.parseInt(with));
                int left = EnchantmentUtils.getExperience(player);
                return had + " " + paid + " " + left + " is level " + EnchantmentUtils.getLevelForExperience(left);
            }
            case "held": {
                int before = worked;
                String name = null;
                for (int i = 0; i < 2; i++) {
                    name = CachedObject.CachedObjectSource.getOrCreate(who.getMainHandItem(), id("name"), PlaceboTest::name, CachedObject.hashComponents(DataComponents.CUSTOM_NAME));
                }
                return name + ", worked out " + (worked - before);
            }
            case "window":
                CLICKED.remove(who.getUUID());
                ((Player) who).openMenu(new SimpleMenuProvider((id, bag, player) -> new Window(id, bag, player), Component.literal("Buttons")));
                return "open";
            case "clicked":
                return "clicked " + CLICKED.getOrDefault(who.getUUID(), List.of());
            default:
                return "unknown";
        }
    }

    static String name(ItemStack stack) {
        worked++;
        Component name = stack.get(DataComponents.CUSTOM_NAME);
        return name == null ? "no name" : name.getString();
    }

    interface Answer { String get() throws Exception; }

    static int say(CommandSourceStack source, Answer answer) {
        String text;
        try {
            text = answer.get();
        } catch (Exception error) {
            text = "refused";
        }
        String said = "pt: " + text;
        source.sendSuccess(() -> Component.literal(said), false);
        return 1;
    }

    static void commands(RegisterCommandsEvent event) {
        event.getDispatcher().register(Commands.literal("pt")
            .then(Commands.literal("ask").then(Commands.argument("what", StringArgumentType.word())
                .executes(c -> say(c.getSource(), () -> ask(c.getSource(), StringArgumentType.getString(c, "what"), "")))
                .then(Commands.argument("with", StringArgumentType.greedyString())
                    .executes(c -> say(c.getSource(), () -> ask(c.getSource(), StringArgumentType.getString(c, "what"), StringArgumentType.getString(c, "with")))))))
            .then(Commands.literal("to").then(Commands.argument("who", EntityArgument.entity()).then(Commands.argument("what", StringArgumentType.word())
                .executes(c -> { var who = (LivingEntity) EntityArgument.getEntity(c, "who"); return say(c.getSource(), () -> to(c.getSource(), who, StringArgumentType.getString(c, "what"), "")); })
                .then(Commands.argument("with", StringArgumentType.greedyString())
                    .executes(c -> { var who = (LivingEntity) EntityArgument.getEntity(c, "who"); return say(c.getSource(), () -> to(c.getSource(), who, StringArgumentType.getString(c, "what"), StringArgumentType.getString(c, "with"))); }))))));
    }

    public PlaceboTest(IEventBus bus) {
        settings();
        // After Placebo's own, as in a mod that needs Placebo.
        bus.addListener((FMLCommonSetupEvent event) -> event.enqueueWork(Things.INSTANCE::registerToBus));
        NeoForge.EVENT_BUS.addListener(PlaceboTest::commands);
        NeoForge.EVENT_BUS.addListener((ServerTickEvent.Pre event) -> ticks++);
        NeoForge.EVENT_BUS.addListener((AnvilLandEvent event) -> LANDED.computeIfAbsent(event.getPos().getX() + " " + event.getPos().getY() + " " + event.getPos().getZ(), k -> new ArrayList<>())
            .add(BuiltInRegistries.BLOCK.getKey(event.getNewState().getBlock()).toString()));
    }
}
