//! Made by tools/guideme/search/snowball.py from DanishStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among_b};

#[derive(Default)]
pub struct Danish {
word: Word,
i_x: i32,
i_p1: i32,
s_ch: Vec<u16>,
}

const A_0: &[Among<Danish>] = &[
Among(units!("hed"), -1, 1, None),
Among(units!("ethed"), 0, 1, None),
Among(units!("ered"), -1, 1, None),
Among(units!("e"), -1, 1, None),
Among(units!("erede"), 3, 1, None),
Among(units!("ende"), 3, 1, None),
Among(units!("erende"), 5, 1, None),
Among(units!("ene"), 3, 1, None),
Among(units!("erne"), 3, 1, None),
Among(units!("ere"), 3, 1, None),
Among(units!("en"), -1, 1, None),
Among(units!("heden"), 10, 1, None),
Among(units!("eren"), 10, 1, None),
Among(units!("er"), -1, 1, None),
Among(units!("heder"), 13, 1, None),
Among(units!("erer"), 13, 1, None),
Among(units!("s"), -1, 2, None),
Among(units!("heds"), 16, 1, None),
Among(units!("es"), 16, 1, None),
Among(units!("endes"), 18, 1, None),
Among(units!("erendes"), 19, 1, None),
Among(units!("enes"), 18, 1, None),
Among(units!("ernes"), 18, 1, None),
Among(units!("eres"), 18, 1, None),
Among(units!("ens"), 16, 1, None),
Among(units!("hedens"), 24, 1, None),
Among(units!("erens"), 24, 1, None),
Among(units!("ers"), 16, 1, None),
Among(units!("ets"), 16, 1, None),
Among(units!("erets"), 28, 1, None),
Among(units!("et"), -1, 1, None),
Among(units!("eret"), 30, 1, None),
];
const A_1: &[Among<Danish>] = &[
Among(units!("gd"), -1, -1, None),
Among(units!("dt"), -1, -1, None),
Among(units!("gt"), -1, -1, None),
Among(units!("kt"), -1, -1, None),
];
const A_2: &[Among<Danish>] = &[
Among(units!("ig"), -1, 1, None),
Among(units!("lig"), 0, 1, None),
Among(units!("elig"), 1, 1, None),
Among(units!("els"), -1, 1, None),
Among(units!("løst"), -1, 2, None),
];

const G_C: &[u8] = &[119, 223, 119, 1];
const G_V: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 48, 0, 128];
const G_S_ENDING: &[u8] = &[239, 254, 42, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16];

impl Danish {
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
if !self.word.in_grouping_b(G_S_ENDING, 97, 229) {
return false;
}
self.word.slice_from(&[]);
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
let mut among_var;
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("st")) {
break 'lab0;
}
self.word.bra = self.word.cursor;
if !self.word.eq_s_b(units!("ig")) {
break 'lab0;
}
self.word.slice_from(&[]);
}
self.word.cursor = self.word.limit - v_1;
if self.word.cursor < self.i_p1 {
return false;
}
let v_3 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_2);
if among_var == 0 {
self.word.limit_backward = v_3;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_3;
match among_var {
1 => {
self.word.slice_from(&[]);
let v_4 = self.word.limit - self.word.cursor;
self.r_consonant_pair();
self.word.cursor = self.word.limit - v_4;
}
2 => {
self.word.slice_from(units!("løs"));
}
_ => {}
}
return true;
}

fn r_undouble(&mut self) -> bool {
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
if !self.word.in_grouping_b(G_C, 98, 122) {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.s_ch = self.word.slice();
self.word.limit_backward = v_2;
if !self.word.eq_s_b(&self.s_ch.clone()) {
return false;
}
self.word.slice_from(&[]);
return true;
}

}

impl Program for Danish {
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
let v_5 = self.word.limit - self.word.cursor;
self.r_undouble();
self.word.cursor = self.word.limit - v_5;
self.word.cursor = self.word.limit_backward;
return true;
}
}
