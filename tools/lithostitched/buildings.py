"""templates.py: small buildings for the test packs, as the game's structure files."""
import struct, gzip
def s(t): b = t.encode(); return struct.pack('>H', len(b)) + b
def tag(v):
    if isinstance(v, bool): return 1, struct.pack('>b', v)
    if isinstance(v, int): return 3, struct.pack('>i', v)
    if isinstance(v, float): return 6, struct.pack('>d', v)
    if isinstance(v, str): return 8, s(v)
    if isinstance(v, list):
        all = [tag(x) for x in v]; k = all[0][0] if all else 0
        return 9, struct.pack('>bi', k, len(all)) + b''.join(x for _, x in all)
    return 10, b''.join(bytes([k]) + s(n) + d for n, (k, d) in ((n, tag(x)) for n, x in v.items())) + b'\0'
def write(value): k, d = tag(value); return gzip.compress(bytes([k]) + s('') + d, mtime=0)
class Building:
    def __init__(self, w, h, d): self.size = [w, h, d]; self.blocks = {}; self.entities = []
    def put(self, x, y, z, name, nbt=None, **p): self.blocks[x, y, z] = (('minecraft:' + name, tuple(sorted(p.items()))), nbt); return self
    def shell(self, wall, floor, roof=None):
        w, h, d = self.size
        for x in range(w):
            for y in range(h):
                for z in range(d):
                    n = floor if y == 0 else (roof or wall) if y == h - 1 else wall if x in (0, w - 1) or z in (0, d - 1) else 'air'
                    self.put(x, y, z, n)
        return self
    def jig(self, x, y, z, way, pool, name='try:door', target='try:door', state='minecraft:air', joint=None, place=0, select=0):
        joint = joint or ('rollable' if way.startswith(('up', 'down')) else 'aligned')
        return self.put(x, y, z, 'jigsaw', {'id': 'minecraft:jigsaw', 'pool': pool, 'name': name, 'target': target, 'final_state': state, 'joint': joint, 'placement_priority': place, 'selection_priority': select}, orientation=way)
    def data(self):
        pal = []; out = []
        for (x, y, z), (st, nbt) in self.blocks.items():
            if st not in pal: pal.append(st)
            out.append({'pos': [x, y, z], 'state': pal.index(st), **({'nbt': nbt} if nbt else {})})
        return write({'DataVersion': 4790, 'size': self.size, 'palette': [{'Name': n, **({'Properties': dict(p)} if p else {})} for n, p in pal], 'blocks': out, 'entities': self.entities})
B = Building
def chest(b, x, y, z, **p): return b.put(x, y, z, 'chest', {'id': 'minecraft:chest', 'LootTable': 'minecraft:chests/simple_dungeon'}, **p)
def buildings(halls='try:halls'):
    out = {}
    b = B(9, 6, 9).shell('stone_bricks', 'polished_andesite', 'spruce_planks')
    for x, z, way in ((4, 0, 'north_up'), (8, 4, 'east_up'), (4, 8, 'south_up'), (0, 4, 'west_up')): b.jig(x, 1, z, way, halls)
    b.jig(6, 5, 6, 'up_north', 'try:ups', 'try:roof', 'try:roof', 'minecraft:gold_block', place=1, select=2)
    chest(b, 2, 1, 2, facing='east'); b.put(6, 1, 2, 'oak_stairs', facing='north', half='bottom', shape='straight', waterlogged='true')
    b.put(2, 1, 6, 'magenta_glazed_terracotta', facing='south'); out['start'] = b
    b = B(3, 4, 7).shell('cobblestone', 'oak_planks'); b.jig(1, 1, 0, 'north_up', halls); b.jig(1, 1, 6, 'south_up', halls, select=1)
    b.put(1, 2, 3, 'oak_log', axis='x'); b.put(1, 1, 3, 'oak_fence', waterlogged='false'); b.entities.append({'pos': [1.25, 1.0, 2.5], 'blockPos': [1, 1, 2], 'nbt': {'id': 'minecraft:armor_stand', 'Rotation': 0} if 0 else {'id': 'minecraft:armor_stand'}}); out['hall'] = b
    b = B(5, 4, 5).shell('mossy_cobblestone', 'birch_planks'); b.jig(2, 1, 0, 'north_up', halls, place=2); b.jig(4, 1, 2, 'east_up', halls); out['corner'] = b
    b = B(9, 7, 9).shell('bricks', 'polished_granite', 'glass'); b.jig(4, 1, 0, 'north_up', halls); b.jig(0, 3, 4, 'west_up', halls); b.jig(8, 1, 6, 'east_up', halls)
    b.jig(3, 0, 5, 'up_east', 'try:furniture', 'try:stand', 'try:stand', 'minecraft:iron_block'); b.jig(6, 0, 2, 'up_north', 'try:furniture', 'try:stand', 'try:stand', 'minecraft:iron_block', joint='aligned', select=3)
    chest(b, 7, 1, 7, facing='west'); out['room'] = b
    b = B(2, 3, 1); b.jig(0, 0, 0, 'down_south', 'minecraft:empty', 'try:stand', 'try:stand', 'minecraft:furnace[facing=east]'); b.put(1, 0, 0, 'cyan_glazed_terracotta', facing='north').put(0, 1, 0, 'oak_fence').put(0, 2, 0, 'lantern', hanging='false'); out['table'] = b
    b = B(3, 4, 1)
    for x in range(3):
        for y in range(4): b.put(x, y, 0, 'red_wool')
    b.jig(1, 1, 0, 'south_up', 'minecraft:empty', state='minecraft:blue_wool'); out['end'] = b
    b = B(5, 8, 5).shell('deepslate_bricks', 'tuff_bricks'); b.jig(2, 0, 2, 'down_north', 'minecraft:empty', 'try:roof', 'try:roof', 'minecraft:diamond_block'); b.put(0, 3, 2, 'white_glazed_terracotta', facing='east'); b.jig(2, 7, 2, 'up_north', 'try:ups', 'try:roof', 'try:roof'); out['tower'] = b
    b = B(5, 1, 16)
    for x in range(5):
        for z in range(16): b.put(x, 0, z, 'dirt_path' if 0 < x < 4 else 'gravel')
    b.jig(2, 0, 0, 'north_up', 'try:roads', 'try:road', 'try:road', 'minecraft:gravel'); b.jig(2, 0, 15, 'south_up', 'try:roads', 'try:road', 'try:road', 'minecraft:gravel')
    b.jig(0, 0, 7, 'west_up', 'try:houses', 'try:out', 'try:front', 'minecraft:structure_void'); b.jig(4, 0, 4, 'east_up', 'try:houses', 'try:out', 'try:front', 'minecraft:oak_planks'); out['road'] = b
    b = B(7, 6, 7).shell('white_concrete', 'oak_planks', 'dark_oak_planks'); b.jig(3, 0, 0, 'north_up', 'minecraft:empty', 'try:front', 'try:out', 'minecraft:stone'); b.put(3, 1, 0, 'air'); chest(b, 3, 1, 5, facing='north'); b.entities.append({'pos': [3.5, 1.0, 3.5], 'blockPos': [3, 1, 3], 'nbt': {'id': 'minecraft:armor_stand'}}); out['house'] = b
    b = B(5, 4, 5).shell('yellow_concrete', 'sand'); b.jig(2, 1, 0, 'north_up', 'minecraft:empty', 'try:front', 'try:out', 'minecraft:stone'); out['shed'] = b
    b = B(5, 1, 5)
    for x in range(5):
        for z in range(5): b.put(x, 0, z, 'coarse_dirt')
    for x, z, way in ((2, 0, 'north_up'), (4, 2, 'east_up'), (2, 4, 'south_up'), (0, 2, 'west_up')): b.jig(x, 0, z, way, 'try:roads', 'try:road', 'try:road', 'minecraft:coarse_dirt')
    out['cross'] = b
    return {f'try/structure/{k}': v.data() for k, v in out.items()}
