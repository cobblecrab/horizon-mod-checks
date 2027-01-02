//! Made by tools/guideme/search/snowball.py from RomanianStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among, find_among_b};

#[derive(Default)]
pub struct Romanian {
word: Word,
i_p2: i32,
i_p1: i32,
i_p_v: i32,
b_standard_suffix_removed: bool,
}

const A_0: &[Among<Romanian>] = &[
Among(units!("ş"), -1, 1, None),
Among(units!("ţ"), -1, 2, None),
];
const A_1: &[Among<Romanian>] = &[
Among(units!(""), -1, 3, None),
Among(units!("I"), 0, 1, None),
Among(units!("U"), 0, 2, None),
];
const A_2: &[Among<Romanian>] = &[
Among(units!("ea"), -1, 3, None),
Among(units!("ația"), -1, 7, None),
Among(units!("aua"), -1, 2, None),
Among(units!("iua"), -1, 4, None),
Among(units!("ație"), -1, 7, None),
Among(units!("ele"), -1, 3, None),
Among(units!("ile"), -1, 5, None),
Among(units!("iile"), 6, 4, None),
Among(units!("iei"), -1, 4, None),
Among(units!("atei"), -1, 6, None),
Among(units!("ii"), -1, 4, None),
Among(units!("ului"), -1, 1, None),
Among(units!("ul"), -1, 1, None),
Among(units!("elor"), -1, 3, None),
Among(units!("ilor"), -1, 4, None),
Among(units!("iilor"), 14, 4, None),
];
const A_3: &[Among<Romanian>] = &[
Among(units!("icala"), -1, 4, None),
Among(units!("iciva"), -1, 4, None),
Among(units!("ativa"), -1, 5, None),
Among(units!("itiva"), -1, 6, None),
Among(units!("icale"), -1, 4, None),
Among(units!("ațiune"), -1, 5, None),
Among(units!("ițiune"), -1, 6, None),
Among(units!("atoare"), -1, 5, None),
Among(units!("itoare"), -1, 6, None),
Among(units!("ătoare"), -1, 5, None),
Among(units!("icitate"), -1, 4, None),
Among(units!("abilitate"), -1, 1, None),
Among(units!("ibilitate"), -1, 2, None),
Among(units!("ivitate"), -1, 3, None),
Among(units!("icive"), -1, 4, None),
Among(units!("ative"), -1, 5, None),
Among(units!("itive"), -1, 6, None),
Among(units!("icali"), -1, 4, None),
Among(units!("atori"), -1, 5, None),
Among(units!("icatori"), 18, 4, None),
Among(units!("itori"), -1, 6, None),
Among(units!("ători"), -1, 5, None),
Among(units!("icitati"), -1, 4, None),
Among(units!("abilitati"), -1, 1, None),
Among(units!("ivitati"), -1, 3, None),
Among(units!("icivi"), -1, 4, None),
Among(units!("ativi"), -1, 5, None),
Among(units!("itivi"), -1, 6, None),
Among(units!("icităi"), -1, 4, None),
Among(units!("abilităi"), -1, 1, None),
Among(units!("ivităi"), -1, 3, None),
Among(units!("icități"), -1, 4, None),
Among(units!("abilități"), -1, 1, None),
Among(units!("ivități"), -1, 3, None),
Among(units!("ical"), -1, 4, None),
Among(units!("ator"), -1, 5, None),
Among(units!("icator"), 35, 4, None),
Among(units!("itor"), -1, 6, None),
Among(units!("ător"), -1, 5, None),
Among(units!("iciv"), -1, 4, None),
Among(units!("ativ"), -1, 5, None),
Among(units!("itiv"), -1, 6, None),
Among(units!("icală"), -1, 4, None),
Among(units!("icivă"), -1, 4, None),
Among(units!("ativă"), -1, 5, None),
Among(units!("itivă"), -1, 6, None),
];
const A_4: &[Among<Romanian>] = &[
Among(units!("ica"), -1, 1, None),
Among(units!("abila"), -1, 1, None),
Among(units!("ibila"), -1, 1, None),
Among(units!("oasa"), -1, 1, None),
Among(units!("ata"), -1, 1, None),
Among(units!("ita"), -1, 1, None),
Among(units!("anta"), -1, 1, None),
Among(units!("ista"), -1, 3, None),
Among(units!("uta"), -1, 1, None),
Among(units!("iva"), -1, 1, None),
Among(units!("ic"), -1, 1, None),
Among(units!("ice"), -1, 1, None),
Among(units!("abile"), -1, 1, None),
Among(units!("ibile"), -1, 1, None),
Among(units!("isme"), -1, 3, None),
Among(units!("iune"), -1, 2, None),
Among(units!("oase"), -1, 1, None),
Among(units!("ate"), -1, 1, None),
Among(units!("itate"), 17, 1, None),
Among(units!("ite"), -1, 1, None),
Among(units!("ante"), -1, 1, None),
Among(units!("iste"), -1, 3, None),
Among(units!("ute"), -1, 1, None),
Among(units!("ive"), -1, 1, None),
Among(units!("ici"), -1, 1, None),
Among(units!("abili"), -1, 1, None),
Among(units!("ibili"), -1, 1, None),
Among(units!("iuni"), -1, 2, None),
Among(units!("atori"), -1, 1, None),
Among(units!("osi"), -1, 1, None),
Among(units!("ati"), -1, 1, None),
Among(units!("itati"), 30, 1, None),
Among(units!("iti"), -1, 1, None),
Among(units!("anti"), -1, 1, None),
Among(units!("isti"), -1, 3, None),
Among(units!("uti"), -1, 1, None),
Among(units!("iști"), -1, 3, None),
Among(units!("ivi"), -1, 1, None),
Among(units!("ităi"), -1, 1, None),
Among(units!("oși"), -1, 1, None),
Among(units!("ități"), -1, 1, None),
Among(units!("abil"), -1, 1, None),
Among(units!("ibil"), -1, 1, None),
Among(units!("ism"), -1, 3, None),
Among(units!("ator"), -1, 1, None),
Among(units!("os"), -1, 1, None),
Among(units!("at"), -1, 1, None),
Among(units!("it"), -1, 1, None),
Among(units!("ant"), -1, 1, None),
Among(units!("ist"), -1, 3, None),
Among(units!("ut"), -1, 1, None),
Among(units!("iv"), -1, 1, None),
Among(units!("ică"), -1, 1, None),
Among(units!("abilă"), -1, 1, None),
Among(units!("ibilă"), -1, 1, None),
Among(units!("oasă"), -1, 1, None),
Among(units!("ată"), -1, 1, None),
Among(units!("ită"), -1, 1, None),
Among(units!("antă"), -1, 1, None),
Among(units!("istă"), -1, 3, None),
Among(units!("ută"), -1, 1, None),
Among(units!("ivă"), -1, 1, None),
];
const A_5: &[Among<Romanian>] = &[
Among(units!("ea"), -1, 1, None),
Among(units!("ia"), -1, 1, None),
Among(units!("esc"), -1, 1, None),
Among(units!("ăsc"), -1, 1, None),
Among(units!("ind"), -1, 1, None),
Among(units!("ând"), -1, 1, None),
Among(units!("are"), -1, 1, None),
Among(units!("ere"), -1, 1, None),
Among(units!("ire"), -1, 1, None),
Among(units!("âre"), -1, 1, None),
Among(units!("se"), -1, 2, None),
Among(units!("ase"), 10, 1, None),
Among(units!("sese"), 10, 2, None),
Among(units!("ise"), 10, 1, None),
Among(units!("use"), 10, 1, None),
Among(units!("âse"), 10, 1, None),
Among(units!("ește"), -1, 1, None),
Among(units!("ăște"), -1, 1, None),
Among(units!("eze"), -1, 1, None),
Among(units!("ai"), -1, 1, None),
Among(units!("eai"), 19, 1, None),
Among(units!("iai"), 19, 1, None),
Among(units!("sei"), -1, 2, None),
Among(units!("ești"), -1, 1, None),
Among(units!("ăști"), -1, 1, None),
Among(units!("ui"), -1, 1, None),
Among(units!("ezi"), -1, 1, None),
Among(units!("âi"), -1, 1, None),
Among(units!("ași"), -1, 1, None),
Among(units!("seși"), -1, 2, None),
Among(units!("aseși"), 29, 1, None),
Among(units!("seseși"), 29, 2, None),
Among(units!("iseși"), 29, 1, None),
Among(units!("useși"), 29, 1, None),
Among(units!("âseși"), 29, 1, None),
Among(units!("iși"), -1, 1, None),
Among(units!("uși"), -1, 1, None),
Among(units!("âși"), -1, 1, None),
Among(units!("ați"), -1, 2, None),
Among(units!("eați"), 38, 1, None),
Among(units!("iați"), 38, 1, None),
Among(units!("eți"), -1, 2, None),
Among(units!("iți"), -1, 2, None),
Among(units!("âți"), -1, 2, None),
Among(units!("arăți"), -1, 1, None),
Among(units!("serăți"), -1, 2, None),
Among(units!("aserăți"), 45, 1, None),
Among(units!("seserăți"), 45, 2, None),
Among(units!("iserăți"), 45, 1, None),
Among(units!("userăți"), 45, 1, None),
Among(units!("âserăți"), 45, 1, None),
Among(units!("irăți"), -1, 1, None),
Among(units!("urăți"), -1, 1, None),
Among(units!("ârăți"), -1, 1, None),
Among(units!("am"), -1, 1, None),
Among(units!("eam"), 54, 1, None),
Among(units!("iam"), 54, 1, None),
Among(units!("em"), -1, 2, None),
Among(units!("asem"), 57, 1, None),
Among(units!("sesem"), 57, 2, None),
Among(units!("isem"), 57, 1, None),
Among(units!("usem"), 57, 1, None),
Among(units!("âsem"), 57, 1, None),
Among(units!("im"), -1, 2, None),
Among(units!("âm"), -1, 2, None),
Among(units!("ăm"), -1, 2, None),
Among(units!("arăm"), 65, 1, None),
Among(units!("serăm"), 65, 2, None),
Among(units!("aserăm"), 67, 1, None),
Among(units!("seserăm"), 67, 2, None),
Among(units!("iserăm"), 67, 1, None),
Among(units!("userăm"), 67, 1, None),
Among(units!("âserăm"), 67, 1, None),
Among(units!("irăm"), 65, 1, None),
Among(units!("urăm"), 65, 1, None),
Among(units!("ârăm"), 65, 1, None),
Among(units!("au"), -1, 1, None),
Among(units!("eau"), 76, 1, None),
Among(units!("iau"), 76, 1, None),
Among(units!("indu"), -1, 1, None),
Among(units!("ându"), -1, 1, None),
Among(units!("ez"), -1, 1, None),
Among(units!("ească"), -1, 1, None),
Among(units!("ară"), -1, 1, None),
Among(units!("seră"), -1, 2, None),
Among(units!("aseră"), 84, 1, None),
Among(units!("seseră"), 84, 2, None),
Among(units!("iseră"), 84, 1, None),
Among(units!("useră"), 84, 1, None),
Among(units!("âseră"), 84, 1, None),
Among(units!("iră"), -1, 1, None),
Among(units!("ură"), -1, 1, None),
Among(units!("âră"), -1, 1, None),
Among(units!("ează"), -1, 1, None),
];
const A_6: &[Among<Romanian>] = &[
Among(units!("a"), -1, 1, None),
Among(units!("e"), -1, 1, None),
Among(units!("ie"), 1, 1, None),
Among(units!("i"), -1, 1, None),
Among(units!("ă"), -1, 1, None),
];

const G_V: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 32, 0, 0, 4];

impl Romanian {
fn r_norm(&mut self) -> bool {
let mut among_var;
let v_1 = self.word.cursor;
'lab0: {
'again3: loop {
let v_2 = self.word.cursor;
'lab1: {
'golab2: loop {
let v_3 = self.word.cursor;
'lab3: {
self.word.bra = self.word.cursor;
among_var = find_among(self, A_0);
if among_var == 0 {
break 'lab3;
}
self.word.ket = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(units!("ș"));
}
2 => {
self.word.slice_from(units!("ț"));
}
_ => {}
}
self.word.cursor = v_3;
break 'golab2;
}
self.word.cursor = v_3;
if self.word.cursor >= self.word.limit {
break 'lab1;
}
self.word.cursor += 1;
}
continue 'again3;
}
self.word.cursor = v_2;
break;
}
}
self.word.cursor = v_1;
return true;
}

fn r_prelude(&mut self) -> bool {
'again0: loop {
let v_1 = self.word.cursor;
'lab0: {
'golab1: loop {
let v_2 = self.word.cursor;
'lab2: {
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab2;
}
self.word.bra = self.word.cursor;
'lab3: {
let v_3 = self.word.cursor;
'lab4: {
if !self.word.eq_s(units!("u")) {
break 'lab4;
}
self.word.ket = self.word.cursor;
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab4;
}
self.word.slice_from(units!("U"));
break 'lab3;
}
self.word.cursor = v_3;
if !self.word.eq_s(units!("i")) {
break 'lab2;
}
self.word.ket = self.word.cursor;
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab2;
}
self.word.slice_from(units!("I"));
}
self.word.cursor = v_2;
break 'golab1;
}
self.word.cursor = v_2;
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
continue 'again0;
}
self.word.cursor = v_1;
break;
}
return true;
}

fn r_mark_regions(&mut self) -> bool {
self.i_p_v = self.word.limit;
self.i_p1 = self.word.limit;
self.i_p2 = self.word.limit;
let v_1 = self.word.cursor;
'lab0: {
'lab1: {
let v_2 = self.word.cursor;
'lab2: {
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab2;
}
'lab3: {
let v_3 = self.word.cursor;
'lab4: {
if !self.word.out_grouping(G_V, 97, 259) {
break 'lab4;
}
'golab5: loop {
'lab6: {
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab6;
}
break 'golab5;
}
if self.word.cursor >= self.word.limit {
break 'lab4;
}
self.word.cursor += 1;
}
break 'lab3;
}
self.word.cursor = v_3;
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab2;
}
'golab7: loop {
'lab8: {
if !self.word.out_grouping(G_V, 97, 259) {
break 'lab8;
}
break 'golab7;
}
if self.word.cursor >= self.word.limit {
break 'lab2;
}
self.word.cursor += 1;
}
}
break 'lab1;
}
self.word.cursor = v_2;
if !self.word.out_grouping(G_V, 97, 259) {
break 'lab0;
}
'lab9: {
let v_6 = self.word.cursor;
'lab10: {
if !self.word.out_grouping(G_V, 97, 259) {
break 'lab10;
}
'golab11: loop {
'lab12: {
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab12;
}
break 'golab11;
}
if self.word.cursor >= self.word.limit {
break 'lab10;
}
self.word.cursor += 1;
}
break 'lab9;
}
self.word.cursor = v_6;
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab0;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
}
self.i_p_v = self.word.cursor;
}
self.word.cursor = v_1;
let v_8 = self.word.cursor;
'lab13: {
'golab14: loop {
'lab15: {
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab15;
}
break 'golab14;
}
if self.word.cursor >= self.word.limit {
break 'lab13;
}
self.word.cursor += 1;
}
'golab16: loop {
'lab17: {
if !self.word.out_grouping(G_V, 97, 259) {
break 'lab17;
}
break 'golab16;
}
if self.word.cursor >= self.word.limit {
break 'lab13;
}
self.word.cursor += 1;
}
self.i_p1 = self.word.cursor;
'golab18: loop {
'lab19: {
if !self.word.in_grouping(G_V, 97, 259) {
break 'lab19;
}
break 'golab18;
}
if self.word.cursor >= self.word.limit {
break 'lab13;
}
self.word.cursor += 1;
}
'golab20: loop {
'lab21: {
if !self.word.out_grouping(G_V, 97, 259) {
break 'lab21;
}
break 'golab20;
}
if self.word.cursor >= self.word.limit {
break 'lab13;
}
self.word.cursor += 1;
}
self.i_p2 = self.word.cursor;
}
self.word.cursor = v_8;
return true;
}

fn r_postlude(&mut self) -> bool {
let mut among_var;
'again1: loop {
let v_1 = self.word.cursor;
'lab0: {
self.word.bra = self.word.cursor;
among_var = find_among(self, A_1);
self.word.ket = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(units!("i"));
}
2 => {
self.word.slice_from(units!("u"));
}
3 => {
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
_ => {}
}
continue 'again1;
}
self.word.cursor = v_1;
break;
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

fn r_step_0(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_2);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
match among_var {
1 => {
self.word.slice_from(&[]);
}
2 => {
self.word.slice_from(units!("a"));
}
3 => {
self.word.slice_from(units!("e"));
}
4 => {
self.word.slice_from(units!("i"));
}
5 => {
{
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
if !self.word.eq_s_b(units!("ab")) {
break 'lab0;
}
return false;
}
self.word.cursor = self.word.limit - v_1;
}
self.word.slice_from(units!("i"));
}
6 => {
self.word.slice_from(units!("at"));
}
7 => {
self.word.slice_from(units!("ați"));
}
_ => {}
}
return true;
}

fn r_combo_suffix(&mut self) -> bool {
let mut among_var;
let v_1 = self.word.limit - self.word.cursor;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_3);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
match among_var {
1 => {
self.word.slice_from(units!("abil"));
}
2 => {
self.word.slice_from(units!("ibil"));
}
3 => {
self.word.slice_from(units!("iv"));
}
4 => {
self.word.slice_from(units!("ic"));
}
5 => {
self.word.slice_from(units!("at"));
}
6 => {
self.word.slice_from(units!("it"));
}
_ => {}
}
self.b_standard_suffix_removed = true;
self.word.cursor = self.word.limit - v_1;
return true;
}

fn r_standard_suffix(&mut self) -> bool {
let mut among_var;
self.b_standard_suffix_removed = false;
'again2: loop {
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
if !self.r_combo_suffix() {
break 'lab0;
}
continue 'again2;
}
self.word.cursor = self.word.limit - v_1;
break;
}
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_4);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r2() {
return false;
}
match among_var {
1 => {
self.word.slice_from(&[]);
}
2 => {
if !self.word.eq_s_b(units!("ț")) {
return false;
}
self.word.bra = self.word.cursor;
self.word.slice_from(units!("t"));
}
3 => {
self.word.slice_from(units!("ist"));
}
_ => {}
}
self.b_standard_suffix_removed = true;
return true;
}

fn r_verb_suffix(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p_v {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p_v;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_5);
if among_var == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
'lab0: {
let v_3 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.out_grouping_b(G_V, 97, 259) {
break 'lab1;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_3;
if !self.word.eq_s_b(units!("u")) {
self.word.limit_backward = v_2;
return false;
}
}
self.word.slice_from(&[]);
}
2 => {
self.word.slice_from(&[]);
}
_ => {}
}
self.word.limit_backward = v_2;
return true;
}

fn r_vowel_suffix(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_6) == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_rv() {
return false;
}
self.word.slice_from(&[]);
return true;
}

}

impl Program for Romanian {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
self.r_norm();
let v_2 = self.word.cursor;
self.r_prelude();
self.word.cursor = v_2;
self.r_mark_regions();
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
let v_4 = self.word.limit - self.word.cursor;
self.r_step_0();
self.word.cursor = self.word.limit - v_4;
let v_5 = self.word.limit - self.word.cursor;
self.r_standard_suffix();
self.word.cursor = self.word.limit - v_5;
let v_6 = self.word.limit - self.word.cursor;
'lab0: {
'lab1: {
let v_7 = self.word.limit - self.word.cursor;
'lab2: {
if !self.b_standard_suffix_removed {
break 'lab2;
}
break 'lab1;
}
self.word.cursor = self.word.limit - v_7;
if !self.r_verb_suffix() {
break 'lab0;
}
}
}
self.word.cursor = self.word.limit - v_6;
let v_8 = self.word.limit - self.word.cursor;
self.r_vowel_suffix();
self.word.cursor = self.word.limit - v_8;
self.word.cursor = self.word.limit_backward;
let v_9 = self.word.cursor;
self.r_postlude();
self.word.cursor = v_9;
return true;
}
}
