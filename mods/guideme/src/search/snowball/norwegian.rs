//! Made by tools/guideme/search/snowball.py from NorwegianStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among_b};

#[derive(Default)]
pub struct Norwegian {
word: Word,
i_x: i32,
i_p1: i32,
}

const A_0: &[Among<Norwegian>] = &[
Among(units!("a"), -1, 1, None),
Among(units!("e"), -1, 1, None),
Among(units!("ede"), 1, 1, None),
Among(units!("ande"), 1, 1, None),
Among(units!("ende"), 1, 1, None),
Among(units!("ane"), 1, 1, None),
Among(units!("ene"), 1, 1, None),
Among(units!("hetene"), 6, 1, None),
Among(units!("erte"), 1, 3, None),
Among(units!("en"), -1, 1, None),
Among(units!("heten"), 9, 1, None),
Among(units!("ar"), -1, 1, None),
Among(units!("er"), -1, 1, None),
Among(units!("heter"), 12, 1, None),
Among(units!("s"), -1, 2, None),
Among(units!("as"), 14, 1, None),
Among(units!("es"), 14, 1, None),
Among(units!("edes"), 16, 1, None),
Among(units!("endes"), 16, 1, None),
Among(units!("enes"), 16, 1, None),
Among(units!("hetenes"), 19, 1, None),
Among(units!("ens"), 14, 1, None),
Among(units!("hetens"), 21, 1, None),
Among(units!("ers"), 14, 1, None),
Among(units!("ets"), 14, 1, None),
Among(units!("et"), -1, 1, None),
Among(units!("het"), 25, 1, None),
Among(units!("ert"), -1, 3, None),
Among(units!("ast"), -1, 1, None),
];
const A_1: &[Among<Norwegian>] = &[
Among(units!("dt"), -1, -1, None),
Among(units!("vt"), -1, -1, None),
];
const A_2: &[Among<Norwegian>] = &[
Among(units!("leg"), -1, 1, None),
Among(units!("eleg"), 0, 1, None),
Among(units!("ig"), -1, 1, None),
Among(units!("eig"), 2, 1, None),
Among(units!("lig"), 2, 1, None),
Among(units!("elig"), 4, 1, None),
Among(units!("els"), -1, 1, None),
Among(units!("lov"), -1, 1, None),
Among(units!("elov"), 7, 1, None),
Among(units!("slov"), 7, 1, None),
Among(units!("hetslov"), 9, 1, None),
];

const G_V: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 0, 128];
const G_S_ENDING: &[u8] = &[119, 125, 149, 1];

impl Norwegian {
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
if !self.word.in_grouping(G_V, 97, 248) {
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
if !self.word.out_grouping(G_V, 97, 248) {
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
'lab0: {
let v_3 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.in_grouping_b(G_S_ENDING, 98, 122) {
break 'lab1;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_3;
if !self.word.eq_s_b(units!("k")) {
return false;
}
if !self.word.out_grouping_b(G_V, 97, 248) {
return false;
}
}
self.word.slice_from(&[]);
}
3 => {
self.word.slice_from(units!("er"));
}
_ => {}
}
return true;
}

fn r_consonant_pair(&mut self) -> bool {
let v_1 = self.word.limit - self.word.cursor;
if self.word.cursor < self.i_p1 {
return false;
}
let v_3 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
if find_among_b(self, A_1) == 0 {
self.word.limit_backward = v_3;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_3;
self.word.cursor = self.word.limit - v_1;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_other_suffix(&mut self) -> bool {
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
if find_among_b(self, A_2) == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
self.word.slice_from(&[]);
return true;
}

}

impl Program for Norwegian {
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
