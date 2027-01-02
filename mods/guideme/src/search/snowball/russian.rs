//! Made by tools/guideme/search/snowball.py from RussianStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among_b};

#[derive(Default)]
pub struct Russian {
word: Word,
i_p2: i32,
i_p_v: i32,
}

const A_0: &[Among<Russian>] = &[
Among(units!("в"), -1, 1, None),
Among(units!("ив"), 0, 2, None),
Among(units!("ыв"), 0, 2, None),
Among(units!("вши"), -1, 1, None),
Among(units!("ивши"), 3, 2, None),
Among(units!("ывши"), 3, 2, None),
Among(units!("вшись"), -1, 1, None),
Among(units!("ившись"), 6, 2, None),
Among(units!("ывшись"), 6, 2, None),
];
const A_1: &[Among<Russian>] = &[
Among(units!("ее"), -1, 1, None),
Among(units!("ие"), -1, 1, None),
Among(units!("ое"), -1, 1, None),
Among(units!("ые"), -1, 1, None),
Among(units!("ими"), -1, 1, None),
Among(units!("ыми"), -1, 1, None),
Among(units!("ей"), -1, 1, None),
Among(units!("ий"), -1, 1, None),
Among(units!("ой"), -1, 1, None),
Among(units!("ый"), -1, 1, None),
Among(units!("ем"), -1, 1, None),
Among(units!("им"), -1, 1, None),
Among(units!("ом"), -1, 1, None),
Among(units!("ым"), -1, 1, None),
Among(units!("его"), -1, 1, None),
Among(units!("ого"), -1, 1, None),
Among(units!("ему"), -1, 1, None),
Among(units!("ому"), -1, 1, None),
Among(units!("их"), -1, 1, None),
Among(units!("ых"), -1, 1, None),
Among(units!("ею"), -1, 1, None),
Among(units!("ою"), -1, 1, None),
Among(units!("ую"), -1, 1, None),
Among(units!("юю"), -1, 1, None),
Among(units!("ая"), -1, 1, None),
Among(units!("яя"), -1, 1, None),
];
const A_2: &[Among<Russian>] = &[
Among(units!("ем"), -1, 1, None),
Among(units!("нн"), -1, 1, None),
Among(units!("вш"), -1, 1, None),
Among(units!("ивш"), 2, 2, None),
Among(units!("ывш"), 2, 2, None),
Among(units!("щ"), -1, 1, None),
Among(units!("ющ"), 5, 1, None),
Among(units!("ующ"), 6, 2, None),
];
const A_3: &[Among<Russian>] = &[
Among(units!("сь"), -1, 1, None),
Among(units!("ся"), -1, 1, None),
];
const A_4: &[Among<Russian>] = &[
Among(units!("ла"), -1, 1, None),
Among(units!("ила"), 0, 2, None),
Among(units!("ыла"), 0, 2, None),
Among(units!("на"), -1, 1, None),
Among(units!("ена"), 3, 2, None),
Among(units!("ете"), -1, 1, None),
Among(units!("ите"), -1, 2, None),
Among(units!("йте"), -1, 1, None),
Among(units!("ейте"), 7, 2, None),
Among(units!("уйте"), 7, 2, None),
Among(units!("ли"), -1, 1, None),
Among(units!("или"), 10, 2, None),
Among(units!("ыли"), 10, 2, None),
Among(units!("й"), -1, 1, None),
Among(units!("ей"), 13, 2, None),
Among(units!("уй"), 13, 2, None),
Among(units!("л"), -1, 1, None),
Among(units!("ил"), 16, 2, None),
Among(units!("ыл"), 16, 2, None),
Among(units!("ем"), -1, 1, None),
Among(units!("им"), -1, 2, None),
Among(units!("ым"), -1, 2, None),
Among(units!("н"), -1, 1, None),
Among(units!("ен"), 22, 2, None),
Among(units!("ло"), -1, 1, None),
Among(units!("ило"), 24, 2, None),
Among(units!("ыло"), 24, 2, None),
Among(units!("но"), -1, 1, None),
Among(units!("ено"), 27, 2, None),
Among(units!("нно"), 27, 1, None),
Among(units!("ет"), -1, 1, None),
Among(units!("ует"), 30, 2, None),
Among(units!("ит"), -1, 2, None),
Among(units!("ыт"), -1, 2, None),
Among(units!("ют"), -1, 1, None),
Among(units!("уют"), 34, 2, None),
Among(units!("ят"), -1, 2, None),
Among(units!("ны"), -1, 1, None),
Among(units!("ены"), 37, 2, None),
Among(units!("ть"), -1, 1, None),
Among(units!("ить"), 39, 2, None),
Among(units!("ыть"), 39, 2, None),
Among(units!("ешь"), -1, 1, None),
Among(units!("ишь"), -1, 2, None),
Among(units!("ю"), -1, 2, None),
Among(units!("ую"), 44, 2, None),
];
const A_5: &[Among<Russian>] = &[
Among(units!("а"), -1, 1, None),
Among(units!("ев"), -1, 1, None),
Among(units!("ов"), -1, 1, None),
Among(units!("е"), -1, 1, None),
Among(units!("ие"), 3, 1, None),
Among(units!("ье"), 3, 1, None),
Among(units!("и"), -1, 1, None),
Among(units!("еи"), 6, 1, None),
Among(units!("ии"), 6, 1, None),
Among(units!("ами"), 6, 1, None),
Among(units!("ями"), 6, 1, None),
Among(units!("иями"), 10, 1, None),
Among(units!("й"), -1, 1, None),
Among(units!("ей"), 12, 1, None),
Among(units!("ией"), 13, 1, None),
Among(units!("ий"), 12, 1, None),
Among(units!("ой"), 12, 1, None),
Among(units!("ам"), -1, 1, None),
Among(units!("ем"), -1, 1, None),
Among(units!("ием"), 18, 1, None),
Among(units!("ом"), -1, 1, None),
Among(units!("ям"), -1, 1, None),
Among(units!("иям"), 21, 1, None),
Among(units!("о"), -1, 1, None),
Among(units!("у"), -1, 1, None),
Among(units!("ах"), -1, 1, None),
Among(units!("ях"), -1, 1, None),
Among(units!("иях"), 26, 1, None),
Among(units!("ы"), -1, 1, None),
Among(units!("ь"), -1, 1, None),
Among(units!("ю"), -1, 1, None),
Among(units!("ию"), 30, 1, None),
Among(units!("ью"), 30, 1, None),
Among(units!("я"), -1, 1, None),
Among(units!("ия"), 33, 1, None),
Among(units!("ья"), 33, 1, None),
];
const A_6: &[Among<Russian>] = &[
Among(units!("ост"), -1, 1, None),
Among(units!("ость"), -1, 1, None),
];
const A_7: &[Among<Russian>] = &[
Among(units!("ейше"), -1, 1, None),
Among(units!("н"), -1, 2, None),
Among(units!("ейш"), -1, 1, None),
Among(units!("ь"), -1, 3, None),
];

const G_V: &[u8] = &[33, 65, 8, 232];

impl Russian {
fn r_mark_regions(&mut self) -> bool {
self.i_p_v = self.word.limit;
self.i_p2 = self.word.limit;
let v_1 = self.word.cursor;
'lab0: {
'golab1: loop {
'lab2: {
if !self.word.in_grouping(G_V, 1072, 1103) {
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
if !self.word.out_grouping(G_V, 1072, 1103) {
break 'lab4;
}
break 'golab3;
}
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
'golab5: loop {
'lab6: {
if !self.word.in_grouping(G_V, 1072, 1103) {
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
if !self.word.out_grouping(G_V, 1072, 1103) {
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

fn r_r2(&mut self) -> bool {
return self.i_p2 <= self.word.cursor;
}

fn r_perfective_gerund(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_0);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.eq_s_b(units!("а")) {
break 'lab1;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
if !self.word.eq_s_b(units!("я")) {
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
return true;
}

fn r_adjective(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_1) == 0 {
return false;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_adjectival(&mut self) -> bool {
let mut among_var;
if !self.r_adjective() {
return false;
}
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_2);
if among_var == 0 {
self.word.cursor = self.word.limit - v_1;
break 'lab0;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
'lab1: {
let v_2 = self.word.limit - self.word.cursor;
'lab2: {
if !self.word.eq_s_b(units!("а")) {
break 'lab2;
}
break 'lab1;
}
self.word.cursor = self.word.limit - v_2;
if !self.word.eq_s_b(units!("я")) {
self.word.cursor = self.word.limit - v_1;
break 'lab0;
}
}
self.word.slice_from(&[]);
}
2 => {
self.word.slice_from(&[]);
}
_ => {}
}
}
return true;
}

fn r_reflexive(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_3) == 0 {
return false;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_verb(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_4);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
'lab0: {
let v_1 = self.word.limit - self.word.cursor;
'lab1: {
if !self.word.eq_s_b(units!("а")) {
break 'lab1;
}
break 'lab0;
}
self.word.cursor = self.word.limit - v_1;
if !self.word.eq_s_b(units!("я")) {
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
return true;
}

fn r_noun(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_5) == 0 {
return false;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_derivational(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_6) == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r2() {
return false;
}
self.word.slice_from(&[]);
return true;
}

fn r_tidy_up(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_7);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(&[]);
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("н")) {
return false;
}
self.word.bra = self.word.cursor;
if !self.word.eq_s_b(units!("н")) {
return false;
}
self.word.slice_from(&[]);
}
2 => {
if !self.word.eq_s_b(units!("н")) {
return false;
}
self.word.slice_from(&[]);
}
3 => {
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

}

impl Program for Russian {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
let v_1 = self.word.cursor;
'lab0: {
'again2: loop {
let v_2 = self.word.cursor;
'lab1: {
'golab2: loop {
let v_3 = self.word.cursor;
'lab3: {
self.word.bra = self.word.cursor;
if !self.word.eq_s(units!("ё")) {
break 'lab3;
}
self.word.ket = self.word.cursor;
self.word.cursor = v_3;
break 'golab2;
}
self.word.cursor = v_3;
if self.word.cursor >= self.word.limit {
break 'lab1;
}
self.word.cursor += 1;
}
self.word.slice_from(units!("е"));
continue 'again2;
}
self.word.cursor = v_2;
break;
}
}
self.word.cursor = v_1;
self.r_mark_regions();
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
if self.word.cursor < self.i_p_v {
return false;
}
let v_6 = self.word.limit_backward;
self.word.limit_backward = self.i_p_v;
let v_7 = self.word.limit - self.word.cursor;
'lab4: {
'lab5: {
let v_8 = self.word.limit - self.word.cursor;
'lab6: {
if !self.r_perfective_gerund() {
break 'lab6;
}
break 'lab5;
}
self.word.cursor = self.word.limit - v_8;
let v_9 = self.word.limit - self.word.cursor;
'lab7: {
if !self.r_reflexive() {
self.word.cursor = self.word.limit - v_9;
break 'lab7;
}
}
'lab8: {
let v_10 = self.word.limit - self.word.cursor;
'lab9: {
if !self.r_adjectival() {
break 'lab9;
}
break 'lab8;
}
self.word.cursor = self.word.limit - v_10;
'lab10: {
if !self.r_verb() {
break 'lab10;
}
break 'lab8;
}
self.word.cursor = self.word.limit - v_10;
if !self.r_noun() {
break 'lab4;
}
}
}
}
self.word.cursor = self.word.limit - v_7;
let v_11 = self.word.limit - self.word.cursor;
'lab11: {
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("и")) {
self.word.cursor = self.word.limit - v_11;
break 'lab11;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
}
let v_12 = self.word.limit - self.word.cursor;
self.r_derivational();
self.word.cursor = self.word.limit - v_12;
let v_13 = self.word.limit - self.word.cursor;
self.r_tidy_up();
self.word.cursor = self.word.limit - v_13;
self.word.limit_backward = v_6;
self.word.cursor = self.word.limit_backward;
return true;
}
}
