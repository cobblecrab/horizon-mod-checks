//! Made by tools/guideme/search/snowball.py from SwedishStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among_b};

#[derive(Default)]
pub struct Swedish {
word: Word,
i_x: i32,
i_p1: i32,
}

const A_0: &[Among<Swedish>] = &[
Among(units!("a"), -1, 1, None),
Among(units!("arna"), 0, 1, None),
Among(units!("erna"), 0, 1, None),
Among(units!("heterna"), 2, 1, None),
Among(units!("orna"), 0, 1, None),
Among(units!("ad"), -1, 1, None),
Among(units!("e"), -1, 1, None),
Among(units!("ade"), 6, 1, None),
Among(units!("ande"), 6, 1, None),
Among(units!("arne"), 6, 1, None),
Among(units!("are"), 6, 1, None),
Among(units!("aste"), 6, 1, None),
Among(units!("en"), -1, 1, None),
Among(units!("anden"), 12, 1, None),
Among(units!("aren"), 12, 1, None),
Among(units!("heten"), 12, 1, None),
Among(units!("ern"), -1, 1, None),
Among(units!("ar"), -1, 1, None),
Among(units!("er"), -1, 1, None),
Among(units!("heter"), 18, 1, None),
Among(units!("or"), -1, 1, None),
Among(units!("s"), -1, 2, None),
Among(units!("as"), 21, 1, None),
Among(units!("arnas"), 22, 1, None),
Among(units!("ernas"), 22, 1, None),
Among(units!("ornas"), 22, 1, None),
Among(units!("es"), 21, 1, None),
Among(units!("ades"), 26, 1, None),
Among(units!("andes"), 26, 1, None),
Among(units!("ens"), 21, 1, None),
Among(units!("arens"), 29, 1, None),
Among(units!("hetens"), 29, 1, None),
Among(units!("erns"), 21, 1, None),
Among(units!("at"), -1, 1, None),
Among(units!("andet"), -1, 1, None),
Among(units!("het"), -1, 1, None),
Among(units!("ast"), -1, 1, None),
];
const A_1: &[Among<Swedish>] = &[
Among(units!("dd"), -1, -1, None),
Among(units!("gd"), -1, -1, None),
Among(units!("nn"), -1, -1, None),
Among(units!("dt"), -1, -1, None),
Among(units!("gt"), -1, -1, None),
Among(units!("kt"), -1, -1, None),
Among(units!("tt"), -1, -1, None),
];
const A_2: &[Among<Swedish>] = &[
Among(units!("ig"), -1, 1, None),
Among(units!("lig"), 0, 1, None),
Among(units!("els"), -1, 1, None),
Among(units!("fullt"), -1, 3, None),
Among(units!("öst"), -1, 2, None),
];

const G_V: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24, 0, 32];
const G_S_ENDING: &[u8] = &[119, 127, 149];
const G_OST_ENDING: &[u8] = &[173, 58];

impl Swedish {
fn r_mark_regions(&mut self) -> bool {
self.i_p1 = self.word.limit;
let v_1 = self.word.cursor;
{
let c = self.word.cursor + 3;
if c > self.word.limit {
return false;
}
self.word.cursor = c;
}
self.i_x = self.word.cursor;
self.word.cursor = v_1;
'golab0: loop {
let v_2 = self.word.cursor;
'lab1: {
if !self.word.in_grouping(G_V, 97, 246) {
break 'lab1;
}
self.word.cursor = v_2;
break 'golab0;
}
self.word.cursor = v_2;
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
'golab2: loop {
'lab3: {
if !self.word.out_grouping(G_V, 97, 246) {
break 'lab3;
}
break 'golab2;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
self.i_p1 = self.word.cursor;
'lab4: {
if self.i_p1 >= self.i_x {
break 'lab4;
}
self.i_p1 = self.i_x;
}
return true;
}

fn r_main_suffix(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_0);
if among_var == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
match among_var {
1 => {
self.word.slice_from(&[]);
}
2 => {
if !self.word.in_grouping_b(G_S_ENDING, 98, 121) {
return false;
}
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

fn r_consonant_pair(&mut self) -> bool {
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
let v_3 = self.word.limit - self.word.cursor;
if find_among_b(self, A_1) == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.cursor = self.word.limit - v_3;
self.word.ket = self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
self.word.limit_backward = v_2;
return false;
}
self.word.cursor -= 1;
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
self.word.limit_backward = v_2;
return true;
}

fn r_other_suffix(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_2);
if among_var == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
match among_var {
1 => {
self.word.slice_from(&[]);
}
2 => {
if !self.word.in_grouping_b(G_OST_ENDING, 105, 118) {
return false;
}
self.word.slice_from(units!("ös"));
}
3 => {
self.word.slice_from(units!("full"));
}
_ => {}
}
return true;
}

}

impl Program for Swedish {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
let v_1 = self.word.cursor;
self.r_mark_regions();
self.word.cursor = v_1;
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
let v_2 = self.word.limit - self.word.cursor;
self.r_main_suffix();
self.word.cursor = self.word.limit - v_2;
let v_3 = self.word.limit - self.word.cursor;
self.r_consonant_pair();
self.word.cursor = self.word.limit - v_3;
let v_4 = self.word.limit - self.word.cursor;
self.r_other_suffix();
self.word.cursor = self.word.limit - v_4;
self.word.cursor = self.word.limit_backward;
return true;
}
}
