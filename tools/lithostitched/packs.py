"""packs.py: writes one test pack twice, in 26.1.2's words (packs/java) and in 26.4.1's (packs/ours)."""
import copy, functools, io, json, os, shutil, sys, zipfile
from pathlib import Path
out = Path(sys.argv[2]) if len(sys.argv) > 2 else Path.home() / 'hz/packs'; out.mkdir(parents=True, exist_ok=True)
F = {}
def put(path, value): F[path] = value
L = 'lithostitched:'
only = set(sys.argv[1].split(',')) if len(sys.argv) > 1 else None

# ---- the land: three biomes of our own, and the regions' fourth and fifth
for name, temp in (('warm', 1.0), ('mild', 0.7), ('cold', 0.6), ('new', 0.7), ('newer', 0.7)):
    put(f'try/worldgen/biome/{name}', {'has_precipitation': True, 'temperature': temp, 'downfall': 0.5,
        'effects': {'water_color': '#3f76e4'}, 'attributes': {}, 'spawners': {}, 'spawn_costs': {}, 'carvers': [], 'features': []})
span = lambda a, b: [a, b]
def point(t, biome): return {'biome': biome, 'parameters': {'temperature': t, 'humidity': span(-2, 2), 'continentalness': span(-2, 2),
        'erosion': span(-2, 2), 'depth': 0, 'weirdness': span(-2, 2), 'offset': 0}}
put('minecraft/dimension/overworld', {'type': 'minecraft:overworld', 'generator': {'type': 'minecraft:noise', 'settings': 'minecraft:overworld',
    'biome_source': {'type': 'minecraft:multi_noise', 'biomes': [point(span(-2, -0.1), 'try:cold'), point(span(-0.1, 0.1), 'try:mild'), point(span(0.1, 2), 'try:warm')]}}})
put('try/tags/worldgen/biome/all', {'values': ['try:warm', 'try:mild', 'try:cold', 'try:new', 'try:newer']})

st = lambda name, **p: {'Name': f'minecraft:{name}', **({'Properties': p} if p else {})}
simple = lambda name: {'type': 'minecraft:simple_state_provider', 'state': st(name)}
stone = {'type': 'minecraft:matching_blocks', 'blocks': ['minecraft:stone', 'minecraft:deepslate', 'minecraft:tuff', 'minecraft:andesite']}
air = {'type': 'minecraft:matching_blocks', 'blocks': 'minecraft:air'}
square = {'type': 'minecraft:in_square'}
def height(a, b): return {'type': 'minecraft:height_range', 'height': {'type': 'minecraft:uniform', 'min_inclusive': {'absolute': a}, 'max_inclusive': {'absolute': b}}}
def count(n): return {'type': 'minecraft:count', 'count': n}
top = {'type': 'minecraft:heightmap', 'heightmap': 'WORLD_SURFACE_WG'}
def block(name): return {'type': 'minecraft:simple_block', 'config': {'to_place': simple(name)}}
def placed(feature, *placement): return {'feature': feature, 'placement': list(placement)}
STEPS = {}
def spread(n): return {'type': 'minecraft:uniform', 'min_inclusive': -n, 'max_inclusive': n} if n else 0
def feature(group, step, name, value, *placement):
    if only and group not in only: return
    put(f'try/worldgen/configured_feature/{name}', value)
    put(f'try/worldgen/placed_feature/{name}', placed(f'try:{name}', *placement))
    STEPS.setdefault(step, []).append(f'try:{name}')

feature('vanilla', 'underground_ores', 'vore', {'type': 'minecraft:ore', 'config': {'discard_chance_on_air_exposure': 0.0, 'size': 40, 'targets': [{'state': st('iron_block'), 'target': {'predicate_type': 'minecraft:tag_match', 'tag': 'minecraft:stone_ore_replaceables'}}, {'state': st('gold_block'), 'target': {'predicate_type': 'minecraft:tag_match', 'tag': 'minecraft:deepslate_ore_replaceables'}}]}}, count(12), square, height(-60, 100))
feature('vanilla', 'top_layer_modification', 'vblock', block('red_concrete'), count(64), square, top)
feature('ore1', 'underground_ores', 'ore1', {'type': L + 'ore', 'config': {'size': 40, 'targets': [{'predicate': stone, 'state_provider': simple('iron_block')}]}}, count(12), square, height(-60, 100))
feature('w1', 'underground_ores', 'w1', {'type': L + 'ore', 'config': {'size': 40, 'targets': [{'predicate': {'type': 'minecraft:true'}, 'state_provider': {'type': 'minecraft:weighted_state_provider', 'entries': [{'data': st('iron_block'), 'weight': 2}, {'data': st('gold_block'), 'weight': 1}]}}]}}, count(3), square, height(-60, 100))
feature('big1', 'underground_ores', 'big1', {'type': L + 'ore', 'config': {'size': 128, 'targets': [{'predicate': {'type': 'minecraft:true'}, 'state_provider': simple('lapis_block')}]}}, count(1), square, height(-60, 60))
feature('ch', 'underground_ores', 'ch', {'type': L + 'ore', 'config': {'size': 40, 'targets': [{'predicate': {'type': L + 'random_chance', 'chance': 0.5}, 'state_provider': simple('lapis_block')}]}}, count(3), square, height(-60, 60))
feature('ore2', 'underground_ores', 'ore2', {'type': L + 'ore', 'config': {'size': 40, 'targets': [{'predicate': stone, 'state_provider': simple('iron_block')}, {'predicate': air, 'state_provider': simple('glass')}]}}, count(12), square, height(-60, 100))
feature('ore', 'underground_ores', 'ore', {'type': L + 'ore', 'config': {'size': 40, 'targets': [
    {'predicate': stone, 'state_provider': {'type': 'minecraft:weighted_state_provider', 'entries': [{'data': st('iron_block'), 'weight': 2}, {'data': st('gold_block'), 'weight': 1}]}},
    {'predicate': air, 'state_provider': simple('glass')}]}}, count(2), square, height(-60, 100))
feature('big', 'underground_ores', 'big_ore', {'type': L + 'ore', 'config': {'size': 128, 'targets': [
    {'predicate': {'type': L + 'random_chance', 'chance': 0.5}, 'state_provider': simple('lapis_block')}]}}, count(1), square, height(-60, 60))
feature('dungeon', 'underground_structures', 'dungeon', {'type': L + 'dungeon', 'config': {}}, count(40), square, height(-60, 60))
feature('dungeon', 'underground_structures', 'dungeon2', {'type': L + 'dungeon', 'config': {'radius': 4, 'max_chests': 5, 'min_openings': 1, 'max_openings': 40,
    'spawner_entity': ['minecraft:blaze', 'minecraft:husk'], 'loot_table': 'minecraft:chests/end_city_treasure', 'floor_provider': simple('red_wool'), 'wall_provider': simple('blue_wool')}}, count(20), square, height(-60, 60))
feature('dripstone', 'local_modifications', 'drip', {'type': L + 'large_dripstone', 'config': {'state_provider': simple('quartz_block'), 'replaceable_blocks': '#minecraft:base_stone_overworld',
    'column_radius': {'type': 'minecraft:uniform', 'min_inclusive': 3, 'max_inclusive': 19}, 'height_scale': {'type': 'minecraft:uniform', 'min_inclusive': 0.4, 'max_exclusive': 2.0},
    'max_column_radius_to_cave_height_ratio': 0.33, 'stalactite_bluntness': {'type': 'minecraft:uniform', 'min_inclusive': 0.3, 'max_exclusive': 0.9},
    'stalagmite_bluntness': {'type': 'minecraft:uniform', 'min_inclusive': 0.4, 'max_exclusive': 1.0}, 'wind_speed': {'type': 'minecraft:uniform', 'min_inclusive': 0.0, 'max_exclusive': 0.3},
    'min_radius_for_wind': 4, 'min_bluntness_for_wind': 0.6}}, count(20), square, height(-60, 60))
rare = lambda n: {'type': 'minecraft:rarity_filter', 'chance': n}
def building(group, name, n, place, **config):
    feature(group, 'surface_structures', name, {'type': L + 'structure_template', 'config': {'processors': {'processors': []}, **config}}, rare(n), square, place)
rot = {'processor_type': 'minecraft:block_rot', 'integrity': 0.6}
aged = {'processor_type': 'minecraft:block_age', 'mossiness': 0.5}
building('b_house', 'b_house', 8, top, template='minecraft:village/plains/houses/plains_small_house_1', start_jigsaw_name='minecraft:building_entrance')
building('b_house', 'b_pen', 8, top, template='minecraft:village/plains/houses/plains_animal_pen_1')
building('b_house', 'b_smith', 8, top, template='minecraft:village/plains/houses/plains_weaponsmith_1', rotation='clockwise_90', start_jigsaw_name='minecraft:building_entrance')
building('b_rot', 'b_rot', 6, top, template='minecraft:village/plains/houses/plains_library_1', processors={'processors': [rot, aged]})
building('b_rot', 'b_age', 6, top, template='minecraft:ruined_portal/giant_portal_1', processors={'processors': [aged, {'processor_type': 'minecraft:blackstone_replace'}]}, rotation='180')
building('b_wet', 'b_ship', 6, height(-50, 60), template='minecraft:shipwreck/with_mast', liquid_settings='apply_waterlogging')
building('b_wet', 'b_ruin', 4, height(-50, 60), template='minecraft:underwater_ruin/big_brick_1', liquid_settings='ignore_waterlogging', processors='minecraft:mossify_70_percent')
building('b_wet', 'b_mine', 4, {'type': 'minecraft:heightmap', 'heightmap': 'OCEAN_FLOOR_WG'}, template='minecraft:village/plains/town_centers/plains_fountain_01')
building('b_beast', 'b_beast', 4, top, template='minecraft:village/common/animals/cows_1')
building('b_beast', 'b_none', 4, top, template='try:not_there')

feature('well', 'surface_structures', 'well', {'type': L + 'well', 'config': {'suspicious_block_placements': {'type': 'minecraft:uniform', 'min_inclusive': 1, 'max_inclusive': 4}}},
    {'type': 'minecraft:rarity_filter', 'chance': 4}, square, top)
feature('vines', 'vegetal_decoration', 'vines', {'type': L + 'vines', 'config': {'max_length': {'type': 'minecraft:uniform', 'min_inclusive': 1, 'max_inclusive': 9}}}, count(127), square, height(-60, 100))
two = [placed(block('red_wool')), placed(block('yellow_wool'), {'type': 'minecraft:random_offset', 'xz_spread': spread(2), 'y_spread': spread(1)}, {'type': 'minecraft:block_predicate_filter', 'predicate': air}), placed(block('green_wool'), {'type': 'minecraft:random_offset', 'xz_spread': spread(0), 'y_spread': spread(2)})]
for kind in ('never_cancel', 'cancel_on_failure', 'cancel_on_success'):
    feature('lists', 'underground_decoration', kind, {'type': L + 'composite', 'config': {'features': two, 'placement_type': kind}}, count(8), square, height(-60, 100))
feature('lists', 'underground_decoration', 'select', {'type': L + 'select', 'config': {'features': [{'predicate': air, 'feature': placed(block('orange_wool'))}, {'predicate': {'type': L + 'multiple_of', 'allowed_count': [1, 1], 'predicates': [stone, {'type': L + 'offset', 'offset': [0, 1, 0], 'predicate': stone}]}, 'feature': placed(block('purple_wool'))}, {'predicate': stone, 'feature': placed(block('pink_wool'))}]}}, count(40), square, height(-60, 100))
feature('lists', 'underground_decoration', 'weighted', {'type': L + 'weighted_selector', 'config': {'features': [{'data': placed(block('black_wool')), 'weight': 3}, {'data': placed(block('white_wool')), 'weight': 1}]}}, count(20), square, height(-60, 100))
feature('lists', 'underground_decoration', 'placed', {'type': L + 'placed', 'config': placed(block('gray_wool'), {'type': 'minecraft:random_offset', 'xz_spread': spread(5), 'y_spread': spread(5)})}, count(10), square, height(-60, 100))
feature('lists', 'underground_decoration', 'providers', {'type': 'minecraft:simple_block', 'config': {'to_place': {'type': L + 'weighted', 'entries': [{'data': simple('cyan_wool'), 'weight': 3}, {'data': {'type': L + 'random_block', 'blocks': ['minecraft:brown_wool', 'minecraft:lime_wool', 'minecraft:magenta_wool']}, 'weight': 4}]}}}, count(30), square, height(-60, 100))
def cond(name, value, color, *before):
    feature('conditions', 'top_layer_modification', name, block(color), *(before or (count(64), square, top)), {'type': L + 'condition', 'condition': value})
put('try/lithostitched/fast_noise_config/ridged', {'type': L + 'simplex', 'frequency': 0.02, 'salt': 5, 'fractal_type': 'ridged', 'octaves': 3})
put('try/worldgen/density_function/fast', {'type': L + 'fast_noise', 'config': 'try:ridged', 'xz_scale': 1.0, 'y_scale': 1.0})
fast = 'try:fast'
cond('c_density', {'type': L + 'sample_density', 'density_function': fast, 'min_inclusive': 0.2}, 'red_concrete')
cond('c_router', {'type': L + 'sample_noise_router', 'target': 'continents', 'min_inclusive': -0.11, 'max_inclusive': 0.3}, 'orange_concrete')
cond('c_erosion', {'type': L + 'sample_noise_router', 'target': 'erosion', 'max_inclusive': 0.0}, 'yellow_concrete')
cond('c_height', {'type': L + 'height_filter', 'range_type': 'absolute', 'heightmap': 'OCEAN_FLOOR_WG', 'permitted_range': [50, 63]}, 'lime_concrete')
cond('c_heightmap', {'type': L + 'height_filter', 'range_type': 'heightmap_relative', 'heightmap': 'WORLD_SURFACE_WG', 'permitted_range': [-30, -4]}, 'cyan_concrete', count(64), square, height(-60, 100))
cond('c_biome', {'type': L + 'in_biome', 'biomes': ['try:cold', 'try:new']}, 'blue_concrete')
cond('c_grid', {'type': L + 'grid', 'radius': 3, 'distance_between_points': 8, 'allowed_count': [2, 30], 'condition': {'type': L + 'in_biome', 'biomes': 'try:cold'}}, 'purple_concrete')
cond('c_many', {'type': L + 'multiple_of', 'allowed_count': 1, 'conditions': [{'type': L + 'not', 'condition': {'type': L + 'in_biome', 'biomes': 'try:warm'}}, {'type': L + 'offset', 'offset': [16, 0, 0], 'condition': {'type': L + 'sample_density', 'density_function': fast, 'min_inclusive': 0}}]}, 'magenta_concrete')
feature('conditions', 'top_layer_modification', 'slope', block('black_concrete'), {'type': L + 'noise_slope', 'noise': 'minecraft:surface', 'slope': 20, 'offset': 3, 'xz_scale': 2.0, 'y_scale': 0.0}, square, top)
# A height 40 blocks further up, so also on flat ground a wrong place gives another answer
cond('c_above', {'type': L + 'offset', 'offset': [0, 40, 0], 'condition': {'type': L + 'height_filter', 'range_type': 'absolute', 'permitted_range': [20, 110]}}, 'green_concrete')
feature('conditions', 'top_layer_modification', 'offset', block('white_concrete'), count(9), square, top, {'type': L + 'offset', 'y_offset': {'type': 'minecraft:uniform', 'min_inclusive': 2, 'max_inclusive': 6}, 'x_offset': -3})
# What fresh eyes found in 0.1: this mod's questions and pickers in the game's own features, and functions written out in a condition
class Pair(tuple): pass  # what Java reads, and what 26.4.1 reads
soil = {'type': 'minecraft:matching_blocks', 'blocks': ['minecraft:dirt', 'minecraft:grass_block', 'minecraft:stone', 'minecraft:gravel', 'minecraft:sand']}
disk = {'half_height': 1, 'radius': 3, 'target': {'type': 'minecraft:all_of', 'predicates': [soil, {'type': L + 'random_chance', 'chance': 0.5}]}}
feature('mended', 'vegetal_decoration', 'm_disk', Pair((
    {'type': 'minecraft:disk', 'config': {**disk, 'state_provider': {'type': 'minecraft:rule_based_state_provider', 'fallback': simple('black_wool'), 'rules': []}}},
    {'type': 'minecraft:disk', **disk, 'state_provider': {'id': 'minecraft:black_wool'}})), count(3), square, top)
near = {'seed': 2345, 'scale': 0.05, 'threshold': 0.0, 'high_chance': 0.5}
some = lambda one: {'type': L + 'weighted', 'entries': [{'data': one, 'weight': 3}, {'data': simple('gray_wool'), 'weight': 1}]}
feature('mended', 'vegetal_decoration', 'm_noise', Pair((
    {'type': 'minecraft:simple_block', 'config': {'to_place': some({'type': 'minecraft:noise_threshold_provider', **near, 'noise': {'firstOctave': 0, 'amplitudes': [1.0]},
        'default_state': st('white_wool'), 'high_states': [st('lime_wool')], 'low_states': [st('pink_wool')]})}},
    {'type': 'minecraft:simple_block', 'to_place': some({'type': 'minecraft:noise_threshold', **near, 'noise': {'base_octave': 0, 'base_amplitude': 0.955388882960065},
        'default_state': 'minecraft:white_wool', 'high_states': ['minecraft:lime_wool'], 'low_states': ['minecraft:pink_wool']})})), count(20), square, top)
feature('mended', 'top_layer_modification', 'm_written', block('brown_concrete'), count(64), square, top, {'type': L + 'condition', 'condition': {'type': L + 'sample_density', 'min_inclusive': 0.1,
    'density_function': {'type': L + 'mix', 'input': fast, 'argument1': -1.0, 'argument2': {'type': L + 'sqrt', 'argument': fast}}}})
for step, names in STEPS.items():
    put(f'try/lithostitched/worldgen_modifier/add_{step}', {'type': L + 'add_features', 'biomes': '#try:all', 'features': names, 'step': step})
def group(name): return not only or name in only
if group('terrain'):
    wrapped = {'type': L + 'wrapped_marker'}
    put('try/lithostitched/worldgen_modifier/wrap_erosion', {'type': L + 'wrap_density_function', 'target_function': 'minecraft:overworld/erosion',
        'wrapper_function': {'type': 'minecraft:add', 'argument1': {'type': 'minecraft:mul', 'argument1': wrapped, 'argument2': 0.8}, 'argument2': {'type': 'minecraft:mul', 'argument1': 0.3,
        'argument2': {'type': 'minecraft:flat_cache', 'argument': {'type': L + 'sin', 'argument': {'type': 'minecraft:mul', 'argument1': 0.05, 'argument2': {'type': L + 'axis', 'axis': 'x'}}}}}}})
    put('try/lithostitched/worldgen_modifier/wrap_final', {'type': L + 'wrap_noise_router', 'dimension': 'minecraft:overworld', 'target': 'final_density',
        'wrapper_function': {'type': 'minecraft:max', 'argument1': wrapped, 'argument2': {'type': 'minecraft:add', 'argument1': {'type': 'minecraft:y_clamped_gradient', 'from_y': 60, 'to_y': 100, 'from_value': 0.0, 'to_value': -1.0},
            'argument2': {'type': L + 'cellular', 'grid_dimensions': {'horizontal': 48, 'vertical': 0}, 'jitter': 0.8, 'return_type': 'distance_2_sub', 'salt': 9}}}})
if group('surface'):
    r = lambda name: {'type': 'minecraft:block', 'result_state': st(name)}
    when = lambda c, t: {'type': 'minecraft:condition', 'if_true': c, 'then_run': t}
    floor = {'type': 'minecraft:stone_depth', 'offset': 0, 'surface_type': 'floor', 'add_surface_depth': False, 'secondary_depth_range': 0}
    put('try/lithostitched/bandlands/bands', {'base': st('terracotta'), 'bands': [{'type': L + 'base', 'count': 9, 'size': {'type': 'minecraft:uniform', 'min_inclusive': 1, 'max_inclusive': 3}, 'state': st('red_terracotta')},
        {'type': L + 'repeating', 'interval': {'type': 'minecraft:uniform', 'min_inclusive': 4, 'max_inclusive': 9}, 'size': 2, 'state': st('yellow_terracotta')},
        {'type': L + 'wrapped', 'interval': 12, 'max_count': 9, 'wrapper_chance': 0.5, 'wrapper_state': st('light_gray_terracotta'), 'wrapped_state': st('black_terracotta')}]})
    put('try/lithostitched/surface_rule/bands', when({'type': L + 'biome', 'biomes': '#try:hot'}, {'type': L + 'bandlands', 'options': 'try:bands'}))
    put('try/tags/worldgen/biome/hot', {'values': ['try:warm']})
    rules = [when(floor, {'type': 'minecraft:sequence', 'sequence': [
        when({'type': L + 'slope', 'height_difference': [3, 99]}, r('calcite')),
        when({'type': L + 'all_of', 'conditions': [{'type': L + 'biome', 'biomes': ['try:cold', 'try:mild']}, {'type': L + 'sample_density', 'density_function': fast, 'min_inclusive': 0.1}]}, r('smooth_basalt')),
        when({'type': L + 'any_of', 'conditions': [{'type': 'minecraft:noise_threshold', 'noise': 'minecraft:surface', 'min_threshold': 0.3, 'max_threshold': 9.0}, {'type': 'minecraft:not', 'invert': {'type': 'minecraft:water', 'offset': 0, 'surface_depth_multiplier': 0, 'add_stone_depth': False}}]}, r('blackstone'))]}),
        when({'type': 'minecraft:above_preliminary_surface'}, {'type': L + 'reference', 'rules': 'try:bands'})]
    put('try/lithostitched/worldgen_modifier/rules', {'type': L + 'add_surface_rule', 'levels': ['minecraft:overworld'], 'surface_rule': {'type': 'minecraft:sequence', 'sequence': rules}})
if only and 'vill' in only:
    put('minecraft/worldgen/structure_set/villages', {'placement': {'type': 'minecraft:random_spread', 'salt': 10387312, 'separation': 3, 'spacing': 7}, 'structures': [{'structure': 'minecraft:village_plains', 'weight': 1}]})
    put('minecraft/tags/worldgen/biome/has_structure/village_plains', {'values': ['#try:all']})
if group('mended'):
    # The game's own stripes under a question of this mod's
    put('try/lithostitched/worldgen_modifier/stripes', {'type': L + 'add_surface_rule', 'levels': ['minecraft:overworld'], 'surface_rule': {'type': 'minecraft:condition',
        'if_true': {'type': L + 'slope', 'height_difference': [0, 2]}, 'then_run': {'type': 'minecraft:condition', 'if_true': {'type': L + 'biome', 'biomes': 'try:warm'}, 'then_run': {'type': 'minecraft:bandlands'}}}})
if group('places'):
    # A list of biomes with places of its own, and a mix whose largest value the original counts too small
    dimension = F.pop('minecraft/dimension/overworld')
    put('minecraft/worldgen/multi_noise_biome_source_parameter_list/overworld', {'preset': 'minecraft:overworld', L + 'biomes': dimension['generator']['biome_source']['biomes']})
    put('try/lithostitched/worldgen_modifier/wrap_mix', {'type': L + 'wrap_noise_router', 'dimension': 'minecraft:overworld', 'target': 'final_density', 'wrapper_function':
        {'type': 'minecraft:max', 'argument1': {'type': L + 'wrapped_marker'}, 'argument2': {'type': L + 'mix', 'input': fast, 'argument1': -1.0, 'argument2': 0.5}}})
def pool(name, *elements, fallback='minecraft:empty'):
    put(f'try/worldgen/template_pool/{name}', {'fallback': fallback, 'elements': [{'element': e, 'weight': w} for e, w in elements]})
def single(name, rigid=True, legacy=False, **more): return {'element_type': 'minecraft:legacy_single_pool_element' if legacy else 'minecraft:single_pool_element', 'location': f'try:{name}', 'processors': 'minecraft:empty', 'projection': 'rigid' if rigid else 'terrain_matching', **more}
NONE = {'element_type': 'minecraft:empty_pool_element'}
def jigsaw(name, start, size, spacing, **more):
    put(f'try/worldgen/structure/{name}', {'type': 'minecraft:jigsaw', 'biomes': '#try:all', 'step': 'raw_generation', 'spawn_overrides': {}, 'start_pool': start, 'size': size, 'start_height': {'absolute': 0}, 'max_distance_from_center': 100, 'use_expansion_hack': False, **more})
    put(f'try/worldgen/structure_set/{name}', {'placement': {'type': 'minecraft:random_spread', 'salt': len(name) * 1000 + ord(name[0]), 'spacing': spacing, 'separation': spacing // 3}, 'structures': [{'structure': f'try:{name}', 'weight': 1}]})
def other(name, kind, spacing, condition=None, **more):
    inner = {'type': 'minecraft:' + kind, 'biomes': '#try:all', 'step': 'raw_generation', 'spawn_overrides': {}, **more}
    if condition: put(f'try/worldgen/structure/{name}', {'type': L + 'delegating', 'delegate': inner, 'spawn_condition': condition})
    else: put(f'try/worldgen/structure/{name}', inner)
def oset(name, spacing, *all): put(f'try/worldgen/structure_set/{name}', {'placement': {'type': 'minecraft:random_spread', 'salt': len(name) * 1000 + ord(name[0]) * 7 + ord(name[-1]), 'spacing': spacing, 'separation': 0}, 'structures': [{'structure': f'try:{n}', 'weight': w} for n, w in all]})
if only and 'other' in only:
    C = lambda kind, **p: {'type': L + kind, **p}
    high = lambda lo, hi, **m: C('height_filter', range_type='absolute', permitted_range={'min_inclusive': lo, 'max_inclusive': hi}, **m)
    ODD = {'type': L + 'any_of', 'conditions': [{'type': L + 'height_filter', 'range_type': 'absolute', 'permitted_range': [y, y]} for y in range(-61, 140, 2)]}
    CONDS = [ODD, {'type': L + 'all_of', 'conditions': [{'type': L + 'not', 'condition': {'type': L + 'height_filter', 'range_type': 'absolute', 'permitted_range': [64, 65]}}, {'type': L + 'in_biome', 'biomes': ['try:warm', 'try:mild']}]},
        {'type': L + 'any_of', 'conditions': [{'type': L + 'sample_noise_router', 'target': 'continents', 'min_inclusive': 0.0}, ODD]}, {'type': L + 'offset', 'offset': [3, 1, -5], 'condition': ODD},
        {'type': L + 'multiple_of', 'conditions': [ODD, {'type': L + 'height_filter', 'range_type': 'heightmap_relative', 'heightmap': 'OCEAN_FLOOR_WG', 'permitted_range': [-40, 0]}, {'type': L + 'in_biome', 'biomes': '#try:all'}], 'allowed_count': [1, 2]}]
    kinds = {'pyramid': ('desert_pyramid', {}), 'jungle': ('jungle_temple', {}), 'igloo': ('igloo', {}), 'hut': ('swamp_hut', {}), 'treasure': ('buried_treasure', {}), 'mine': ('mineshaft', {'mineshaft_type': 'normal'}), 'mesa': ('mineshaft', {'mineshaft_type': 'mesa'}),
        'ruin': ('ocean_ruin', {'biome_temp': 'warm', 'large_probability': 0.5, 'cluster_probability': 0.5}), 'wreck': ('shipwreck', {'is_beached': False}), 'beached': ('shipwreck', {'is_beached': True}), 'mansion': ('woodland_mansion', {}), 'city': ('end_city', {}), 'hold': ('stronghold', {}), 'fortress': ('fortress', {}),
        'fossil': ('nether_fossil', {'height': {'type': 'minecraft:uniform', 'min_inclusive': {'absolute': 0}, 'max_inclusive': {'absolute': 60}}}),
        'portal': ('ruined_portal', {'setups': [{'placement': 'on_land_surface', 'air_pocket_probability': 0.5, 'mossiness': 0.2, 'overgrown': False, 'vines': False, 'can_be_cold': True, 'replace_with_blackstone': False, 'weight': 1}]})}
    names = list(kinds)
    for n, (name, (kind, more)) in enumerate(kinds.items()):
        other(name, kind, 6, CONDS[n % len(CONDS)], **more)
    # Every one in a set of its own, and a few that share one: where the first may not stand, the next is asked.
    for name in names: oset(name, 7, (name, 1))
    oset('shared', 3, ('igloo', 5), ('hut', 3), ('portal', 4), ('mine', 1))
if only and only & {'jig', 'roads', 'deep'}:
    import buildings
    F.update(buildings.buildings())
    put('try/worldgen/configured_feature/lamp', block('sea_lantern')); put('try/worldgen/placed_feature/lamp', placed('try:lamp'))
    pool('start', (single('start'), 1)); pool('ends', (single('end'), 1)); pool('ups', (single('tower'), 2), (NONE, 1))
    pool('furniture', (single('table'), 3), ({'element_type': 'minecraft:feature_pool_element', 'feature': 'try:lamp', 'projection': 'rigid'}, 1), (NONE, 1))
    pool('halls', (single('hall'), 5), (single('corner'), 4), (single('room', legacy=True), 5), ({'element_type': 'minecraft:list_pool_element', 'projection': 'rigid', 'elements': [single('hall'), single('end')]}, 2), fallback='try:ends')
    pool('cross', (single('cross', False), 1)); pool('roads', (single('road', False), 4), (single('cross', False), 1))
    pool('houses', (single('house'), 3), (single('shed', liquid_settings='ignore_waterlogging', override_liquid_settings='ignore_waterlogging'), 2), (NONE, 1))
if only and 'limits' in only:
    # One change file puts the same limited piece in two lists: the limit counts for both together, in each building
    import buildings
    F.update(buildings.buildings())
    b = buildings.B(9, 6, 9).shell('stone_bricks', 'polished_andesite', 'spruce_planks')
    F['try/structure/hub'] = b.jig(4, 1, 0, 'north_up', 'try:first').jig(4, 1, 8, 'south_up', 'try:second').data()
    pool('hub', (single('hub'), 1)); pool('first'); pool('second')
    put('try/lithostitched/worldgen_modifier/limit', {'type': L + 'add_template_pool_elements', 'template_pools': ['try:first', 'try:second'], 'priority': 1,
        'elements': [{'element': {'element_type': L + 'limited', 'delegate': single('end'), 'limit': 1}, 'weight': 1}]})
    jigsaw('hub', 'try:hub', 3, 4, project_start_to_heightmap='WORLD_SURFACE_WG')
if only and 'jig' in only: jigsaw('town', 'try:start', 6, 9, project_start_to_heightmap='WORLD_SURFACE_WG', terrain_adaptation='beard_thin', max_distance_from_center=80)
if only and 'roads' in only: jigsaw('street', 'try:cross', 6, 9, project_start_to_heightmap='WORLD_SURFACE_WG', terrain_adaptation='beard_thin', max_distance_from_center=80, use_expansion_hack=True)
def proc(kind, **p): return {'processor_type': kind if ':' in kind else L + kind, **p}
def plist(name, *all): put(f'try/worldgen/processor_list/{name}', {'processors': list(all)})
def cond(kind, **p): return {'type': L + kind, **p}
def rule(block, out, chance=None, **more): return {'input_predicate': {'predicate_type': 'minecraft:random_block_match', 'block': f'minecraft:{block}', 'probability': chance} if chance else {'predicate_type': 'minecraft:block_match', 'block': f'minecraft:{block}'}, 'location_predicate': {'predicate_type': 'minecraft:always_true'}, 'output_state': st(out), **more}
if only and only & {'proc', 'proc2'}:
    import buildings
    F.update(buildings.buildings())
    pool('ends', (single('end', processors='try:end'), 1)); pool('ups', (single('tower', processors='try:tower'), 2), (NONE, 1))
    pool('furniture', (single('table'), 1))
    chance = lambda c: cond('random_chance', chance=c)
    swap = lambda a, b: proc('block_swap', blocks={f'minecraft:{a}': f'minecraft:{b}'})
    put('try/tags/worldgen/processor_list/some', {'values': ['try:one', 'try:two']})
    plist('one', swap('oak_planks', 'acacia_planks')); plist('two', swap('oak_log', 'crimson_stem'), swap('acacia_planks', 'cherry_planks'))
    plist('end', proc('reference', processor_lists='#try:some'), proc('apply_random', processor_lists=[{'data': 'try:one', 'weight': 1}, {'data': [swap('red_wool', 'pink_wool'), swap('stone_brick_stairs', 'lever')], 'weight': 2}, {'data': {'processors': [swap('red_wool', 'lime_wool'), swap('oak_stairs', 'purpur_stairs')]}, 'weight': 3}], mode='per_piece'))
    plist('tower', proc('condition', if_true=[chance(0.4), cond('matching_blocks', blocks=['minecraft:deepslate_bricks'])], then=swap('deepslate_bricks', 'cracked_deepslate_bricks'), **{'else': [proc('condition', random_mode={'mode': 'per_structure', 'name': 'try:x'}, if_true=chance(0.5), then=[swap('tuff_bricks', 'polished_tuff')])]}),
        proc('minecraft:capped', limit=6, delegate=proc('minecraft:rule', rules=[rule('deepslate_bricks', 'glowstone')])))
    plist('start', proc('set_block', state_provider=simple('oak_stairs'), preserve_state=False) if 0 else proc('condition', if_true=cond('matching_blocks', blocks='minecraft:chest'), then=proc('set_block', state_provider=simple('barrel'), block_entity_modifier={'type': L + 'apply_random', 'modifiers': [{'data': {'type': 'minecraft:append_loot', 'loot_table': 'minecraft:chests/igloo_chest'}, 'weight': 1}, {'data': {'type': L + 'apply_all', 'modifiers': [{'type': 'minecraft:append_static', 'data': {'CustomName': 'Hi'}}]}, 'weight': 1}]}), **{'else': []}),
        proc('condition', if_true=cond('matching_blocks', blocks='minecraft:stone_bricks'), then=proc('set_block', random_mode='per_block', state_provider={'type': 'minecraft:weighted_state_provider', 'entries': [{'data': st('stone_bricks'), 'weight': 3}, {'data': st('mossy_stone_bricks'), 'weight': 1}, {'data': st('andesite'), 'weight': 1}]})),
        proc('condition', if_true=cond('matching_blocks', blocks='minecraft:oak_stairs', properties={'waterlogged': 'true'}), then=proc('set_block', state_provider=simple('stone_stairs'))),
        proc('condition', if_true=cond('matching_biomes', biomes=['try:warm', 'try:mild'], position='block'), then=swap('spruce_planks', 'jungle_planks'), **{'else': swap('spruce_planks', 'warped_planks')}))
    far = lambda a, b, lo, hi, **m: {'predicate_type': 'minecraft:axis_aligned_linear_pos' if m else 'minecraft:linear_pos', 'min_dist': a, 'max_dist': b, 'min_chance': lo, 'max_chance': hi, **m}
    plist('room', proc('condition', if_true=cond('any_of', conditions=[cond('position', predicate=far(0, 60, 0.0, 1.0)), cond('all_of', conditions=[cond('true'), cond('not', condition=chance(0.9))])]), then=swap('bricks', 'nether_bricks')), proc('block_swap', blocks={'minecraft:furnace': 'minecraft:dropper', 'minecraft:oak_log': 'minecraft:hay_block', 'minecraft:chest': 'minecraft:trapped_chest'}),
        proc('condition', if_true=cond('position', anchor='piece', predicate=far(0, 8, 0.0, 1.0, axis='x')), then=swap('polished_granite', 'polished_diorite')),
        proc('condition', if_true=cond('matching_blocks', blocks=['minecraft:air', 'minecraft:cave_air'], match_type='location'), then=proc('discard_input'), **{'else': swap('glass', 'glowstone')}),
        proc('minecraft:rule', rules=[rule('nether_bricks', 'red_nether_bricks', 0.3, position_predicate=far(0, 100, 0.0, 1.0, axis='z'))]), proc('minecraft:block_rot', integrity=0.95), proc('schedule_tick'))
    plist('hall', proc('minecraft:block_age', mossiness=0.5), proc('minecraft:rule', rules=[rule('cobblestone', 'stone_bricks', 0.6)]), proc('minecraft:block_age', mossiness=0.3), proc('minecraft:protected_blocks', value='#minecraft:logs'), proc('reference', processor_lists=[]))
    pool('start', (single('start', processors='try:start'), 1))
    pool('halls', (single('hall', processors='try:hall'), 5), (single('corner', processors=[proc('minecraft:blackstone_replace'), proc('discard_input')] if 0 else {'processors': [proc('minecraft:blackstone_replace'), proc('reference', processor_lists='try:one')]}), 4), (single('room', legacy=True, processors='try:room'), 5), ({'element_type': 'minecraft:list_pool_element', 'projection': 'rigid', 'elements': [single('hall', processors='try:end'), single('end')]}, 2), fallback='try:ends')
if only and 'proc' in only: jigsaw('town', 'try:start', 6, 9, project_start_to_heightmap='WORLD_SURFACE_WG', terrain_adaptation='beard_thin', max_distance_from_center=80)
if only and 'proc2' in only: jigsaw('wet', 'try:start', 6, 9, start_height={'absolute': 48}, terrain_adaptation='none', max_distance_from_center=80)
# ---- the game's own structures on flat ground (so nothing hangs on the noise), with every list of blocks filled
FLAT = {'fill', 'pick', 'big', 'plain', 'mines'}
if only and only & FLAT:
    kinds = {'pyramid': ('desert_pyramid', {}), 'jungle': ('jungle_temple', {}), 'igloo': ('igloo', {}), 'hut': ('swamp_hut', {}), 'treasure': ('buried_treasure', {}), 'mine': ('mineshaft', {'mineshaft_type': 'normal'}), 'mesa': ('mineshaft', {'mineshaft_type': 'mesa'}),
        'warm': ('ocean_ruin', {'biome_temp': 'warm', 'large_probability': 0.5, 'cluster_probability': 0.5}), 'cool': ('ocean_ruin', {'biome_temp': 'cold', 'large_probability': 0.5, 'cluster_probability': 0.5}), 'wreck': ('shipwreck', {'is_beached': False}), 'beached': ('shipwreck', {'is_beached': True}),
        'city': ('end_city', {}), 'fossil': ('nether_fossil', {'height': {'type': 'minecraft:uniform', 'min_inclusive': {'absolute': -60}, 'max_inclusive': {'absolute': 60}}}),
        'portal': ('ruined_portal', {'setups': [{'placement': where, 'air_pocket_probability': 0.5, 'mossiness': 0.4, 'overgrown': n % 2 == 1, 'vines': n % 2 == 1, 'can_be_cold': n > 2, 'replace_with_blackstone': n == 4, 'weight': 1} for n, where in enumerate(('on_land_surface', 'partly_buried', 'on_ocean_floor', 'in_mountain', 'underground', 'in_nether'))]})}
    large = {'mansion': ('woodland_mansion', {}), 'hold': ('stronghold', {}), 'fortress': ('fortress', {}), 'monument': ('ocean_monument', {})}
    if 'big' in only: kinds = large
    if 'mines' in only: kinds = {n: kinds[n] for n in ('mine', 'mesa', 'fossil')}
    elif 'big' not in only: kinds.pop('mine'); kinds.pop('mesa'); kinds.pop('fossil')
    for name, (kind, more) in kinds.items(): other(name, kind, 6, **more)
    # One in every square, always in its corner, so that they don't stand in each other: what is later wins, and that's by chance in Java.
    if 'mines' in only: oset('mine', 12, ('mine', 1), ('mesa', 1)); oset('fossil', 2, ('fossil', 1)); apart = (('mine', 11),)
    else: apart = (('all', 12 if 'big' in only else 5),); oset('all', apart[0][1], *[(n, 1) for n in kinds])
    for n, size in apart: F[f'try/worldgen/structure_set/{n}']['placement'].update(separation=size - 1 if n == 'all' else 11)
    put('minecraft/tags/worldgen/biome/required_ocean_monument_surrounding', {'values': ['#try:all']})
    layers = [('bedrock', 1), ('stone', 40), ('soul_sand', 1), ('air', 14), ('netherrack', 30), ('air', 20), ('stone', 25), ('dirt', 3), ('grass_block', 1)]
    put('minecraft/dimension/overworld', {'type': 'minecraft:overworld', 'generator': {'type': 'minecraft:flat', 'settings': {'biome': 'try:mild', 'features': False, 'lakes': False,
        'layers': [{'block': f'minecraft:{b}', 'height': n} for b, n in layers], 'structure_overrides': [f'try:{n}' for n in kinds]}}})
    chance = lambda c, **m: cond('random_chance', chance=c, **m)
    swaps = lambda *all: proc('block_swap', blocks={f'minecraft:{a}': f'minecraft:{b}' for a, b in all})
    wood = [f'{w}_{p}' for w in ('oak', 'spruce', 'dark_oak', 'jungle', 'birch') for p in ('planks', 'stairs', 'slab', 'fence', 'log')]
    to = lambda b, w: b.replace('dark_oak', 'X').replace('spruce', 'X').replace('jungle', 'X').replace('birch', 'X').replace('oak', 'X').replace('X', w)
    stones = [('sandstone', 'red_sandstone'), ('cut_sandstone', 'cut_red_sandstone'), ('chiseled_sandstone', 'chiseled_red_sandstone'), ('sandstone_stairs', 'red_sandstone_stairs'), ('stone_bricks', 'deepslate_bricks'), ('cracked_stone_bricks', 'cracked_deepslate_bricks'), ('stone_brick_stairs', 'deepslate_brick_stairs'),
        ('cobblestone', 'cobbled_deepslate'), ('mossy_cobblestone', 'tuff'), ('cobblestone_stairs', 'cobbled_deepslate_stairs'), ('nether_bricks', 'red_nether_bricks'), ('nether_brick_stairs', 'red_nether_brick_stairs'), ('prismarine', 'dark_prismarine'), ('prismarine_bricks', 'purpur_block'), ('end_stone_bricks', 'mud_bricks'), ('purpur_pillar', 'quartz_pillar'),
        ('bone_block', 'basalt'), ('obsidian', 'crying_obsidian'), ('gold_block', 'raw_gold_block'), ('snow_block', 'packed_ice'), ('iron_bars', 'copper_bars'), ('nether_brick_fence', 'warped_fence'), ('cobweb', 'white_wool'), ('sand', 'red_sand')]
    def fill(name, w):
        plist_at(name, proc('condition', if_true=chance(0.5), then=swaps(*[(b, to(b, w)) for b in wood if not b.startswith(w)])),
            proc('condition', if_true=chance(0.5, ), random_mode='per_piece', then=swaps(*stones), **{'else': swaps(*stones[:3])}),
            proc('condition', random_mode={'mode': 'per_structure', 'name': 'try:all'}, if_true=chance(0.5), then=swaps(('chest', 'barrel'), ('glass', 'tinted_glass'))),
            proc('condition', if_true=cond('position', anchor='piece', predicate={'predicate_type': 'minecraft:linear_pos', 'min_dist': 0, 'max_dist': 30, 'min_chance': 0.0, 'max_chance': 1.0}), then=swaps(('purpur_block', 'magenta_wool'), ('dark_prismarine', 'cyan_wool'), ('red_nether_bricks', 'red_wool'), ('red_sandstone', 'orange_wool'), ('deepslate_bricks', 'gray_wool'))),
            proc('condition', if_true=cond('all_of', conditions=[cond('matching_blocks', blocks=['minecraft:oak_stairs', 'minecraft:torch', 'minecraft:wall_torch', 'minecraft:red_wool', 'minecraft:orange_wool']), chance(0.3)]), then=proc('discard_input')))
    def plist_at(name, *all): put(f'lithostitched/worldgen/processor_list/{name}', {'processors': list(all)})
    if 'plain' not in only:
        for n, name in enumerate(('buried_treasure', 'mineshaft', 'nether_fortress', 'ocean_monument', 'desert_temple', 'jungle_temple', 'swamp_hut', 'stronghold', 'end_city', 'igloo', 'nether_fossil', 'ocean_ruin_warm', 'ocean_ruin_cold', 'ruined_portal', 'shipwreck', 'woodland_mansion')):
            fill(name, ('cherry', 'acacia', 'mangrove', 'crimson' if 0 else 'pale_oak')[n % 4])
        put('lithostitched/tags/block/supports_mineshaft_extension', {'values': ['minecraft:netherrack', 'minecraft:oak_planks']})
        put('lithostitched/tags/block/supports_ruined_portal_leaves', {'values': ['minecraft:netherrack', 'minecraft:grass_block', 'minecraft:stone']})
    if ('pick' in only or 'big' in only) and 'plain' not in only:
        T = 'lithostitched/lithostitched/template_list/'
        put(T + 'nether_fossil', ['minecraft:nether_fossils/fossil_3', 'minecraft:igloo/top', 'minecraft:end_city/ship'])
        put(T + 'ruined_portal/giant', ['minecraft:ruined_portal/giant_portal_2', 'minecraft:ruined_portal/portal_4', 'minecraft:end_city/base_floor'])
        put(T + 'ruined_portal/standard', ['minecraft:ruined_portal/portal_1', 'minecraft:ruined_portal/portal_9', 'minecraft:igloo/bottom'])
        put(T + 'shipwreck/ocean', ['minecraft:shipwreck/with_mast', 'minecraft:igloo/top']); put(T + 'shipwreck/beached', ['minecraft:shipwreck/upsidedown_full', 'minecraft:ruined_portal/portal_2'])
        M = 'minecraft:woodland_mansion/'
        put(T + 'woodland_mansion/first_floor/1x1', [M + '1x1_a1', M + '1x1_b2', 'minecraft:igloo/bottom']); put(T + 'woodland_mansion/second_floor/2x2', [M + '2x2_b1', M + '2x2_a4']); put(T + 'woodland_mansion/third_floor/1x1', [M + '1x1_a2', M + '1x1_b3'])

HOW = next((h for h in ('bury', 'beard_thin', 'beard_box', 'encapsulate', 'none') if only and h in only), None)
if only and ('bend' in only or HOW):
    import buildings
    F.update(buildings.buildings())
    over = lambda e, how: {'element_type': L + 'delegating', 'delegate': e, 'override_terrain_adaptation': HOW or how}
    pool('start', (over(single('start'), 'beard_box'), 1)); pool('ends', (over(single('end'), 'bury'), 1)); pool('ups', (single('tower'), 2), (NONE, 1))
    pool('furniture', (single('table'), 3), (NONE, 1))
    pool('halls', (over(single('hall'), 'encapsulate'), 5), (over(single('corner'), 'none'), 4), (over(single('room', legacy=True), 'bury'), 5), (over({'element_type': 'minecraft:list_pool_element', 'projection': 'rigid', 'elements': [single('hall'), single('end')]}, 'beard_box'), 2), fallback='try:ends')
    jigsaw('town', 'try:start', 6, 9, project_start_to_heightmap='WORLD_SURFACE_WG', terrain_adaptation='beard_thin', max_distance_from_center=80)
    jigsaw('sunk', 'try:start', 4, 11, start_height={'absolute': 40}, terrain_adaptation='bury', max_distance_from_center=80)

if only and 'deep' in only:
    def wrap(e, kind='delegating', **more): return {'element_type': L + kind, 'delegate': e, **more}
    pool('first', (single('start'), 1))
    pool('mixed', (wrap(single('hall'), allowed_depth={'min_inclusive': 1, 'max_inclusive': 5}), 5), (wrap(single('corner'), 'limited', limit=3), 4), (wrap(single('room'), 'guaranteed', count=2, min_depth=2), 1), (wrap(single('room'), max_count=2, allow_bounding_box_collisions=True, other_pieces_can_intersect=True), 6), fallback='try:ends')
    jigsaw('deep', 'try:first', {'type': 'minecraft:uniform', 'min_inclusive': 4, 'max_inclusive': 9}, 9, type=L + 'jigsaw', start_height={'type': 'minecraft:uniform', 'min_inclusive': {'absolute': -30}, 'max_inclusive': {'absolute': 30}}, terrain_adaptation='bury', max_distance_from_center={'horizontal': 80, 'vertical': 40}, dimension_padding={'bottom': 5, 'top': 10}, start_jigsaw_name='try:door',
        pool_aliases=[{'type': 'minecraft:direct', 'alias': 'try:halls', 'target': 'try:mixed'}, {'type': 'minecraft:random', 'alias': 'try:ups', 'targets': [{'data': 'try:ups', 'weight': 1}, {'data': 'try:ends', 'weight': 1}]}])
if group('biomes'):
    put('try/lithostitched/region/one', {'dimension': 'minecraft:overworld', 'biomes': ['try:mild', 'try:cold', 'try:warm'], 'weight': 100})
    put('try/lithostitched/biome_injector/force', {'type': L + 'force_placement', 'dimension': 'minecraft:overworld', 'biome': 'try:newer', 'parameters': {'erosion': {'min_inclusive': 0.35}}})
    put('try/lithostitched/biome_injector/partly', {'type': L + 'replace_partially', 'dimension': 'minecraft:overworld', 'targets': ['try:cold', 'try:warm'], 'replacement': 'try:new', 'region': 'try:one', 'parameters': {'weirdness': [-0.5, 2.0], 'try:fast': {'min_inclusive': -0.9}}})
for n, extra in (('b_w', {'parameters': {'weirdness': [-0.5, 2.0]}}), ('b_r', {'region': 'try:one', 'parameters': {}}), ('b_f', {'parameters': {'try:fast': {'min_inclusive': -0.2}}}), ('b_e', {'parameters': {'erosion': {'min_inclusive': 0.0}}})):
    if only and n in only:
        put('try/lithostitched/region/one', {'dimension': 'minecraft:overworld', 'biomes': ['try:mild', 'try:cold', 'try:warm'], 'weight': 100})
        put('try/lithostitched/biome_injector/partly', {'type': L + 'replace_partially', 'dimension': 'minecraft:overworld', 'targets': ['try:cold', 'try:warm'], 'replacement': 'try:new', **extra})
def spot(biome, t, w): return {'biome': biome, 'parameters': {'temperature': t, 'humidity': [-2, 2], 'continentalness': [-2, 2], 'erosion': [-2, 2], 'depth': 0, 'weirdness': w, 'offset': 0}}
for n, kind, more in (('b_pts', 'add_points', {'points': [spot('try:newer', [-0.1, 0.1], [0.0, 2]), spot('try:new', [-2, -0.05], [0.1, 2])]}),
        ('b_alt', 'dispatch_alternate_layout', {'parameters': {'erosion': {'min_inclusive': 0.0}}, 'points': [spot('try:newer', [-2, 0.0], [-2, 2]), spot('try:new', [0.0, 2], [-2, 2])]}),
        ('b_full', 'replace_fully', {'targets': ['try:cold', 'try:warm'], 'replacement': 'try:new'})):
    if only and n in only: put('try/lithostitched/biome_injector/it', {'type': L + kind, 'dimension': 'minecraft:overworld', **more})
if only and 'b_pts' in only:
    for one in F['minecraft/dimension/overworld']['generator']['biome_source']['biomes']: one['parameters']['offset'] = 0.05
if group('climate'):
    put('try/lithostitched/worldgen_modifier/freeze', {'type': L + 'replace_climate', 'biomes': 'try:cold', 'climate': {'temperature': -0.5, 'downfall': 0.9, 'has_precipitation': True}})
    STEPS['x'] = 1
    put('try/lithostitched/worldgen_modifier/snow', {'type': L + 'add_features', 'biomes': '#try:all', 'features': 'minecraft:freeze_top_layer', 'step': 'top_layer_modification'})

# ---- trees: the game's own in the words of each version, with branches or roots of this mod put on them
def raw(name): return tuple(json.loads(data(version).read(f'data/minecraft/worldgen/{folder}/{name}.json')) for version, folder in (('26.1.2', 'configured_feature'), ('26.4.1', 'feature')))
@functools.lru_cache(None)
def data(version):
    """The game's own files, read out of Mojang's server on this computer: LITHO_SERVERS says where both are."""
    jar = dict(one.split('=', 1) for one in os.environ['LITHO_SERVERS'].split(';'))[version]
    with zipfile.ZipFile(jar) as whole: return zipfile.ZipFile(io.BytesIO(whole.read(f'META-INF/versions/{version}/server-{version}.jar')))
JUNGLE = {'type': L + 'branched_jungle', 'height': 2, 'offset': 0, 'radius': {'type': 'minecraft:uniform', 'min_inclusive': 2, 'max_inclusive': 4}}
PINE = {'type': L + 'branched_mega_pine', 'crown_height': {'type': 'minecraft:uniform', 'max_inclusive': 14, 'min_inclusive': 3}, 'offset': 0, 'radius': {'type': 'minecraft:uniform', 'min_inclusive': 0, 'max_inclusive': 2}}
def tree(group, name, of, n, extra=(), **change):
    if only and group not in only: return
    java, ours = raw(of); more = list(extra)
    for to in (java['config'], ours):
        to['decorators'] = to['decorators'] + more
        for key, value in change.items(): to[key] = value
    feature(group, 'vegetal_decoration', name, Pair((java, ours)), {'type': 'minecraft:rarity_filter', 'chance': int(os.environ['RARE'])} if 'RARE' in os.environ else count(n), square, {'type': 'minecraft:heightmap', 'heightmap': 'OCEAN_FLOOR'})
def roots(java=True):
    r = raw('mangrove')[0 if java else 1]; r = copy.deepcopy((r['config'] if java else r)['root_placer']); r['type'] = L + 'large_mangrove'; r['trunk_offset_y'] = {'type': 'minecraft:uniform', 'min_inclusive': 0, 'max_inclusive': 5}; r['mangrove_root_placement']['muddy_roots_in'] = ['minecraft:dirt', 'minecraft:grass_block']; return r
tree('t_jungle', 't_jungle', 'mega_jungle_tree', 3, foliage_placer=JUNGLE)
tree('t_lists', 't_lists', 'mega_jungle_tree', 3, foliage_placer=JUNGLE, trunk_provider={'type': L + 'weighted', 'entries': [{'data': simple('cyan_wool'), 'weight': 3}, {'data': {'type': L + 'random_block', 'blocks': ['minecraft:brown_wool', 'minecraft:lime_wool', 'minecraft:magenta_wool']}, 'weight': 4}]})
tree('t_wool', 't_wool', 'mega_jungle_tree', 3, foliage_placer=JUNGLE, trunk_provider=simple('cyan_wool'))
tree('t_woolp', 't_woolp', 'mega_jungle_tree', 3, trunk_provider=simple('cyan_wool'))
tree('t_pine', 't_pine', 'mega_pine', 3, foliage_placer=PINE)
tree('t_pale', 't_pale', 'pale_oak', 3, foliage_placer=JUNGLE)
tree('t_heart', 't_heart', 'pale_oak_creaking', 3, foliage_placer=PINE)
for of in ('fancy_oak', 'cherry', 'acacia', 'azalea_tree', 'oak', 'dark_oak'): tree('t_trunks', 't_' + of, of, 1, foliage_placer=JUNGLE)
BEES = [{'type': 'minecraft:beehive', 'probability': 1.0}]
tree('t_decor', 't_decor', 'jungle_tree', 3, BEES + [{'type': 'minecraft:cocoa', 'probability': 1.0}, {'type': 'minecraft:trunk_vine'}], foliage_placer=JUNGLE)
for of in ('birch_bees_0002_leaf_litter', 'fancy_oak_leaf_litter'): tree('t_litter', 't_' + of, of, 2, [{'type': 'minecraft:attached_to_logs', 'block_provider': simple('red_mushroom'), 'directions': ['up', 'north'], 'probability': 0.4}], foliage_placer=PINE)
for group, all in (('s_one', ('mangrove', 'cherry_bees_005', 'fancy_oak_bees', 'azalea_tree', 'spruce', 'pine')), ('s_two', ('jungle_bush', 'pale_oak_creaking', 'birch_bees_0002_leaf_litter', 'super_birch_bees', 'swamp_oak', 'tall_mangrove')), ('s_three', ('mega_pine', 'mega_spruce', 'acacia', 'dark_oak_leaf_litter', 'jungle_tree', 'oak'))):
    for of in all: tree(group, 's_' + of, of, 1)
tree('t_plain', 't_plain', 'mega_jungle_tree', 3)
tree('t_plain2', 't_plain2', 'pale_oak', 3)
if only and only & {'t_root', 't_roots'}:
    for group, of, n in (('t_root', 'mega_jungle_tree', 3), ('t_roots', 'tall_mangrove', 3)):
        tree(group, group, of, n)
        if group in only:
            p = F[f'try/worldgen/configured_feature/{group}']; p[0]['config']['root_placer'] = roots(); p[1]['root_placer'] = roots(False)
if only and any(g[:2] in ('t_', 's_') for g in only):
    put('try/lithostitched/worldgen_modifier/add_trees', {'type': L + 'add_features', 'biomes': '#try:all', 'features': STEPS['vegetal_decoration'], 'step': 'vegetal_decoration'})

def modern(v):
    if isinstance(v, list): return [modern(x) for x in v]
    if not isinstance(v, dict): return v
    if set(v) <= {'Name', 'Properties'} and 'Name' in v: return {'id': v['Name'], **({'properties': v['Properties']} if 'Properties' in v else {})}
    t = v.get('type')
    if t == 'minecraft:simple_state_provider': return modern(v['state'])
    if t == 'minecraft:random_offset': return {'type': 'minecraft:offset', **{k: v[n] for k, n in (('x', 'xz_spread'), ('y', 'y_spread'), ('z', 'xz_spread'))}}
    if t == 'minecraft:y_clamped_gradient': return {'type': 'minecraft:gradient', 'axis': 'y', 'from_coordinate': v['from_y'], 'to_coordinate': v['to_y'], 'from_value': v['from_value'], 'to_value': v['to_value']}
    v = {k: modern(x) for k, x in v.items()}
    if t == 'minecraft:weighted_state_provider': v['type'] = 'minecraft:weighted'
    if t in ('minecraft:flat_cache', 'minecraft:cache_2d', 'minecraft:cache_once', 'minecraft:interpolated'): return {'type': 'minecraft:cache', 'input': v['argument']}
    if t in ('minecraft:add', 'minecraft:mul', 'minecraft:max', 'minecraft:min') : v['left'], v['right'] = v.pop('argument1'), v.pop('argument2')
    if 'config' in v and isinstance(v['config'], dict) and t != L + 'fast_noise': v.update(v.pop('config'))
    return v
def biome(v):
    v = copy.deepcopy(v); v.pop('spawners'); v.pop('spawn_costs'); return v
for kind, version in (('java', 101), ('ours', 129)):
    if (out / kind).exists(): shutil.rmtree(out / kind)
    for path, value in F.items():
        ns, rest = path.split('/', 1)
        if isinstance(value, bytes):
            p = out / kind / 'data' / ns / (rest + '.nbt'); p.parent.mkdir(parents=True, exist_ok=True); p.write_bytes(value); continue
        if isinstance(value, Pair):
            value = value[0 if kind == 'java' else 1]
            if kind == 'ours': value = modern(value); rest = rest.replace('worldgen/configured_feature', 'worldgen/feature')
        elif kind == 'ours':
            value = biome(value) if 'worldgen/biome/' in rest and 'tags' not in rest else modern(value)
            rest = rest.replace('worldgen/configured_feature', 'worldgen/feature')
        p = out / kind / 'data' / ns / (rest + '.json'); p.parent.mkdir(parents=True, exist_ok=True); p.write_text(json.dumps(value, indent=1))
    (out / kind / 'pack.mcmeta').write_text(json.dumps({'pack': {'description': 'try', 'min_format': version, 'max_format': version}}))
