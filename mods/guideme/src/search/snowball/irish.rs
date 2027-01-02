//! Made by tools/guideme/search/snowball.py from IrishStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among, find_among_b};

#[derive(Default)]
pub struct Irish {
word: Word,
i_p2: i32,
i_p1: i32,
i_p_v: i32,
}

const A_0: &[Among<Irish>] = &[
Among(units!("b'"), -1, 1, None),
Among(units!("bh"), -1, 4, None),
Among(units!("bhf"), 1, 2, None),
Among(units!("bp"), -1, 8, None),
Among(units!("ch"), -1, 5, None),
Among(units!("d'"), -1, 1, None),
Among(units!("d'fh"), 5, 2, None),
Among(units!("dh"), -1, 6, None),
Among(units!("dt"), -1, 9, None),
Among(units!("fh"), -1, 2, None),
Among(units!("gc"), -1, 5, None),
Among(units!("gh"), -1, 7, None),
Among(units!("h-"), -1, 1, None),
Among(units!("m'"), -1, 1, None),
Among(units!("mb"), -1, 4, None),
Among(units!("mh"), -1, 10, None),
Among(units!("n-"), -1, 1, None),
Among(units!("nd"), -1, 6, None),
Among(units!("ng"), -1, 7, None),
Among(units!("ph"), -1, 8, None),
Among(units!("sh"), -1, 3, None),
Among(units!("t-"), -1, 1, None),
Among(units!("th"), -1, 9, None),
Among(units!("ts"), -1, 3, None),
];
const A_1: &[Among<Irish>] = &[
Among(units!("íochta"), -1, 1, None),
Among(units!("aíochta"), 0, 1, None),
Among(units!("ire"), -1, 2, None),
Among(units!("aire"), 2, 2, None),
Among(units!("abh"), -1, 1, None),
Among(units!("eabh"), 4, 1, None),
Among(units!("ibh"), -1, 1, None),
Among(units!("aibh"), 6, 1, None),
Among(units!("amh"), -1, 1, None),
Among(units!("eamh"), 8, 1, None),
Among(units!("imh"), -1, 1, None),
Among(units!("aimh"), 10, 1, None),
Among(units!("íocht"), -1, 1, None),
Among(units!("aíocht"), 12, 1, None),
Among(units!("irí"), -1, 2, None),
Among(units!("airí"), 14, 2, None),
];
const A_2: &[Among<Irish>] = &[
Among(units!("óideacha"), -1, 6, None),
Among(units!("patacha"), -1, 5, None),
Among(units!("achta"), -1, 1, None),
Among(units!("arcachta"), 2, 2, None),
Among(units!("eachta"), 2, 1, None),
Among(units!("grafaíochta"), -1, 4, None),
Among(units!("paite"), -1, 5, None),
Among(units!("ach"), -1, 1, None),
Among(units!("each"), 7, 1, None),
Among(units!("óideach"), 8, 6, None),
Among(units!("gineach"), 8, 3, None),
Among(units!("patach"), 7, 5, None),
Among(units!("grafaíoch"), -1, 4, None),
Among(units!("pataigh"), -1, 5, None),
Among(units!("óidigh"), -1, 6, None),
Among(units!("achtúil"), -1, 1, None),
Among(units!("eachtúil"), 15, 1, None),
Among(units!("gineas"), -1, 3, None),
Among(units!("ginis"), -1, 3, None),
Among(units!("acht"), -1, 1, None),
Among(units!("arcacht"), 19, 2, None),
Among(units!("eacht"), 19, 1, None),
Among(units!("grafaíocht"), -1, 4, None),
Among(units!("arcachtaí"), -1, 2, None),
Among(units!("grafaíochtaí"), -1, 4, None),
];
const A_3: &[Among<Irish>] = &[
Among(units!("imid"), -1, 1, None),
Among(units!("aimid"), 0, 1, None),
Among(units!("ímid"), -1, 1, None),
Among(units!("aímid"), 2, 1, None),
Among(units!("adh"), -1, 2, None),
Among(units!("eadh"), 4, 2, None),
Among(units!("faidh"), -1, 1, None),
Among(units!("fidh"), -1, 1, None),
Among(units!("áil"), -1, 2, None),
Among(units!("ain"), -1, 2, None),
Among(units!("tear"), -1, 2, None),
Among(units!("tar"), -1, 2, None),
];

const G_V: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 17, 4, 2];

impl Irish {
fn r_mark_regions(&mut self) -> bool {
self.i_p_v = self.word.limit;
self.i_p1 = self.word.limit;
self.i_p2 = self.word.limit;
let v_1 = self.word.cursor;
'lab0: {
'golab1: loop {
'lab2: {
if !self.word.in_grouping(G_V, 97, 250) {
break 'lab2;
}
break 'golab1;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
self.i_p_v = self.word.cursor;
'golab3: loop {
'lab4: {
if !self.word.out_grouping(G_V, 97, 250) {
break 'lab4;
}
break 'golab3;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
self.i_p1 = self.word.cursor;
'golab5: loop {
'lab6: {
if !self.word.in_grouping(G_V, 97, 250) {
break 'lab6;
}
break 'golab5;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
'golab7: loop {
'lab8: {
if !self.word.out_grouping(G_V, 97, 250) {
break 'lab8;
}
break 'golab7;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
self.i_p2 = self.word.cursor;
}
self.word.cursor = v_1;
return true;
}

fn r_initial_morph(&mut self) -> bool {
let mut among_var;
self.word.bra = self.word.cursor;
among_var = find_among(self, A_0);
if among_var == 0 {
return false;
}
self.word.ket = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(&[]);
}
2 => {
self.word.slice_from(units!("f"));
}
3 => {
self.word.slice_from(units!("s"));
}
4 => {
self.word.slice_from(units!("b"));
}
5 => {
self.word.slice_from(units!("c"));
}
6 => {
self.word.slice_from(units!("d"));
}
7 => {
self.word.slice_from(units!("g"));
}
8 => {
self.word.slice_from(units!("p"));
}
9 => {
self.word.slice_from(units!("t"));
}
10 => {
self.word.slice_from(units!("m"));
}
_ => {}
}
return true;
}

fn r_rv(&mut self) -> bool {
return self.i_p_v <= self.word.cursor;
}

fn r_r1(&mut self) -> bool {
return self.i_p1 <= self.word.cursor;
}

fn r_r2(&mut self) -> bool {
return self.i_p2 <= self.word.cursor;
}

fn r_noun_sfx(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_1);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
}
2 => {
if !self.r_r2() {
return false;
}
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

fn r_deriv(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_2);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r2() {
return false;
}
self.word.slice_from(&[]);
}
2 => {
self.word.slice_from(units!("arc"));
}
3 => {
self.word.slice_from(units!("gin"));
}
4 => {
self.word.slice_from(units!("graf"));
}
5 => {
self.word.slice_from(units!("paite"));
}
6 => {
self.word.slice_from(units!("óid"));
}
_ => {}
}
return true;
}

fn r_verb_sfx(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_3);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_rv() {
return false;
}
self.word.slice_from(&[]);
}
2 => {
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

}

impl Program for Irish {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
let v_1 = self.word.cursor;
self.r_initial_morph();
self.word.cursor = v_1;
self.r_mark_regions();
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
let v_3 = self.word.limit - self.word.cursor;
self.r_noun_sfx();
self.word.cursor = self.word.limit - v_3;
let v_4 = self.word.limit - self.word.cursor;
self.r_deriv();
self.word.cursor = self.word.limit - v_4;
let v_5 = self.word.limit - self.word.cursor;
self.r_verb_sfx();
self.word.cursor = self.word.limit - v_5;
self.word.cursor = self.word.limit_backward;
return true;
}
}
