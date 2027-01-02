//! Made by tools/guideme/search/snowball.py from HungarianStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among, find_among_b};

#[derive(Default)]
pub struct Hungarian {
word: Word,
i_p1: i32,
}

const A_0: &[Among<Hungarian>] = &[
Among(units!("cs"), -1, -1, None),
Among(units!("dzs"), -1, -1, None),
Among(units!("gy"), -1, -1, None),
Among(units!("ly"), -1, -1, None),
Among(units!("ny"), -1, -1, None),
Among(units!("sz"), -1, -1, None),
Among(units!("ty"), -1, -1, None),
Among(units!("zs"), -1, -1, None),
];
const A_1: &[Among<Hungarian>] = &[
Among(units!("á"), -1, 1, None),
Among(units!("é"), -1, 2, None),
];
const A_2: &[Among<Hungarian>] = &[
Among(units!("bb"), -1, -1, None),
Among(units!("cc"), -1, -1, None),
Among(units!("dd"), -1, -1, None),
Among(units!("ff"), -1, -1, None),
Among(units!("gg"), -1, -1, None),
Among(units!("jj"), -1, -1, None),
Among(units!("kk"), -1, -1, None),
Among(units!("ll"), -1, -1, None),
Among(units!("mm"), -1, -1, None),
Among(units!("nn"), -1, -1, None),
Among(units!("pp"), -1, -1, None),
Among(units!("rr"), -1, -1, None),
Among(units!("ccs"), -1, -1, None),
Among(units!("ss"), -1, -1, None),
Among(units!("zzs"), -1, -1, None),
Among(units!("tt"), -1, -1, None),
Among(units!("vv"), -1, -1, None),
Among(units!("ggy"), -1, -1, None),
Among(units!("lly"), -1, -1, None),
Among(units!("nny"), -1, -1, None),
Among(units!("tty"), -1, -1, None),
Among(units!("ssz"), -1, -1, None),
Among(units!("zz"), -1, -1, None),
];
const A_3: &[Among<Hungarian>] = &[
Among(units!("al"), -1, 1, None),
Among(units!("el"), -1, 1, None),
];
const A_4: &[Among<Hungarian>] = &[
Among(units!("ba"), -1, -1, None),
Among(units!("ra"), -1, -1, None),
Among(units!("be"), -1, -1, None),
Among(units!("re"), -1, -1, None),
Among(units!("ig"), -1, -1, None),
Among(units!("nak"), -1, -1, None),
Among(units!("nek"), -1, -1, None),
Among(units!("val"), -1, -1, None),
Among(units!("vel"), -1, -1, None),
Among(units!("ul"), -1, -1, None),
Among(units!("nál"), -1, -1, None),
Among(units!("nél"), -1, -1, None),
Among(units!("ból"), -1, -1, None),
Among(units!("ról"), -1, -1, None),
Among(units!("tól"), -1, -1, None),
Among(units!("ül"), -1, -1, None),
Among(units!("ből"), -1, -1, None),
Among(units!("ről"), -1, -1, None),
Among(units!("től"), -1, -1, None),
Among(units!("n"), -1, -1, None),
Among(units!("an"), 19, -1, None),
Among(units!("ban"), 20, -1, None),
Among(units!("en"), 19, -1, None),
Among(units!("ben"), 22, -1, None),
Among(units!("képpen"), 22, -1, None),
Among(units!("on"), 19, -1, None),
Among(units!("ön"), 19, -1, None),
Among(units!("képp"), -1, -1, None),
Among(units!("kor"), -1, -1, None),
Among(units!("t"), -1, -1, None),
Among(units!("at"), 29, -1, None),
Among(units!("et"), 29, -1, None),
Among(units!("ként"), 29, -1, None),
Among(units!("anként"), 32, -1, None),
Among(units!("enként"), 32, -1, None),
Among(units!("onként"), 32, -1, None),
Among(units!("ot"), 29, -1, None),
Among(units!("ért"), 29, -1, None),
Among(units!("öt"), 29, -1, None),
Among(units!("hez"), -1, -1, None),
Among(units!("hoz"), -1, -1, None),
Among(units!("höz"), -1, -1, None),
Among(units!("vá"), -1, -1, None),
Among(units!("vé"), -1, -1, None),
];
const A_5: &[Among<Hungarian>] = &[
Among(units!("án"), -1, 2, None),
Among(units!("én"), -1, 1, None),
Among(units!("ánként"), -1, 2, None),
];
const A_6: &[Among<Hungarian>] = &[
Among(units!("stul"), -1, 1, None),
Among(units!("astul"), 0, 1, None),
Among(units!("ástul"), 0, 2, None),
Among(units!("stül"), -1, 1, None),
Among(units!("estül"), 3, 1, None),
Among(units!("éstül"), 3, 3, None),
];
const A_7: &[Among<Hungarian>] = &[
Among(units!("á"), -1, 1, None),
Among(units!("é"), -1, 1, None),
];
const A_8: &[Among<Hungarian>] = &[
Among(units!("k"), -1, 3, None),
Among(units!("ak"), 0, 3, None),
Among(units!("ek"), 0, 3, None),
Among(units!("ok"), 0, 3, None),
Among(units!("ák"), 0, 1, None),
Among(units!("ék"), 0, 2, None),
Among(units!("ök"), 0, 3, None),
];
const A_9: &[Among<Hungarian>] = &[
Among(units!("éi"), -1, 1, None),
Among(units!("áéi"), 0, 3, None),
Among(units!("ééi"), 0, 2, None),
Among(units!("é"), -1, 1, None),
Among(units!("ké"), 3, 1, None),
Among(units!("aké"), 4, 1, None),
Among(units!("eké"), 4, 1, None),
Among(units!("oké"), 4, 1, None),
Among(units!("áké"), 4, 3, None),
Among(units!("éké"), 4, 2, None),
Among(units!("öké"), 4, 1, None),
Among(units!("éé"), 3, 2, None),
];
const A_10: &[Among<Hungarian>] = &[
Among(units!("a"), -1, 1, None),
Among(units!("ja"), 0, 1, None),
Among(units!("d"), -1, 1, None),
Among(units!("ad"), 2, 1, None),
Among(units!("ed"), 2, 1, None),
Among(units!("od"), 2, 1, None),
Among(units!("ád"), 2, 2, None),
Among(units!("éd"), 2, 3, None),
Among(units!("öd"), 2, 1, None),
Among(units!("e"), -1, 1, None),
Among(units!("je"), 9, 1, None),
Among(units!("nk"), -1, 1, None),
Among(units!("unk"), 11, 1, None),
Among(units!("ánk"), 11, 2, None),
Among(units!("énk"), 11, 3, None),
Among(units!("ünk"), 11, 1, None),
Among(units!("uk"), -1, 1, None),
Among(units!("juk"), 16, 1, None),
Among(units!("ájuk"), 17, 2, None),
Among(units!("ük"), -1, 1, None),
Among(units!("jük"), 19, 1, None),
Among(units!("éjük"), 20, 3, None),
Among(units!("m"), -1, 1, None),
Among(units!("am"), 22, 1, None),
Among(units!("em"), 22, 1, None),
Among(units!("om"), 22, 1, None),
Among(units!("ám"), 22, 2, None),
Among(units!("ém"), 22, 3, None),
Among(units!("o"), -1, 1, None),
Among(units!("á"), -1, 2, None),
Among(units!("é"), -1, 3, None),
];
const A_11: &[Among<Hungarian>] = &[
Among(units!("id"), -1, 1, None),
Among(units!("aid"), 0, 1, None),
Among(units!("jaid"), 1, 1, None),
Among(units!("eid"), 0, 1, None),
Among(units!("jeid"), 3, 1, None),
Among(units!("áid"), 0, 2, None),
Among(units!("éid"), 0, 3, None),
Among(units!("i"), -1, 1, None),
Among(units!("ai"), 7, 1, None),
Among(units!("jai"), 8, 1, None),
Among(units!("ei"), 7, 1, None),
Among(units!("jei"), 10, 1, None),
Among(units!("ái"), 7, 2, None),
Among(units!("éi"), 7, 3, None),
Among(units!("itek"), -1, 1, None),
Among(units!("eitek"), 14, 1, None),
Among(units!("jeitek"), 15, 1, None),
Among(units!("éitek"), 14, 3, None),
Among(units!("ik"), -1, 1, None),
Among(units!("aik"), 18, 1, None),
Among(units!("jaik"), 19, 1, None),
Among(units!("eik"), 18, 1, None),
Among(units!("jeik"), 21, 1, None),
Among(units!("áik"), 18, 2, None),
Among(units!("éik"), 18, 3, None),
Among(units!("ink"), -1, 1, None),
Among(units!("aink"), 25, 1, None),
Among(units!("jaink"), 26, 1, None),
Among(units!("eink"), 25, 1, None),
Among(units!("jeink"), 28, 1, None),
Among(units!("áink"), 25, 2, None),
Among(units!("éink"), 25, 3, None),
Among(units!("aitok"), -1, 1, None),
Among(units!("jaitok"), 32, 1, None),
Among(units!("áitok"), -1, 2, None),
Among(units!("im"), -1, 1, None),
Among(units!("aim"), 35, 1, None),
Among(units!("jaim"), 36, 1, None),
Among(units!("eim"), 35, 1, None),
Among(units!("jeim"), 38, 1, None),
Among(units!("áim"), 35, 2, None),
Among(units!("éim"), 35, 3, None),
];

const G_V: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 17, 36, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1];

impl Hungarian {
fn r_mark_regions(&mut self) -> bool {
self.i_p1 = self.word.limit;
'lab0: {
let v_1 = self.word.cursor;
'lab1: {
if !self.word.in_grouping(G_V, 97, 369) {
break 'lab1;
}
'golab2: loop {
let v_2 = self.word.cursor;
'lab3: {
if !self.word.out_grouping(G_V, 97, 369) {
break 'lab3;
}
self.word.cursor = v_2;
break 'golab2;
}
self.word.cursor = v_2;
if self.word.cursor >= self.word.limit {
break 'lab1;
}
self.word.cursor += 1;
}
'lab4: {
let v_3 = self.word.cursor;
'lab5: {
if find_among(self, A_0) == 0 {
break 'lab5;
}
break 'lab4;
}
self.word.cursor = v_3;
if self.word.cursor >= self.word.limit {
break 'lab1;
}
self.word.cursor += 1;
}
self.i_p1 = self.word.cursor;
break 'lab0;
}
self.word.cursor = v_1;
if !self.word.out_grouping(G_V, 97, 369) {
return false;
}
'golab6: loop {
'lab7: {
if !self.word.in_grouping(G_V, 97, 369) {
break 'lab7;
}
break 'golab6;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
self.i_p1 = self.word.cursor;
}
return true;
}

fn r_r1(&mut self) -> bool {
return self.i_p1 <= self.word.cursor;
}

fn r_v_ending(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_1);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
match among_var {
1 => {
self.word.slice_from(units!("a"));
}
2 => {
self.word.slice_from(units!("e"));
}
_ => {}
}
return true;
}

fn r_double(&mut self) -> bool {
let v_1 = self.word.limit - self.word.cursor;
if find_among_b(self, A_2) == 0 {
return false;
}
self.word.cursor = self.word.limit - v_1;
return true;
}

fn r_undouble(&mut self) -> bool {
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
self.word.ket = self.word.cursor;
{
let c = self.word.cursor - 1;
if c < self.word.limit_backward {
return false;
}
self.word.cursor = c;
}
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_instrum(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_3) == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
if !self.r_double() {
return false;
}
self.word.slice_from(&[]);
if !self.r_undouble() {
return false;
}
return true;
}

fn r_case(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_4) == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
self.word.slice_from(&[]);
if !self.r_v_ending() {
return false;
}
return true;
}

fn r_case_special(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_5);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
match among_var {
1 => {
self.word.slice_from(units!("e"));
}
2 => {
self.word.slice_from(units!("a"));
}
_ => {}
}
return true;
}

fn r_case_other(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_6);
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
_ => {}
}
return true;
}

fn r_factive(&mut self) -> bool {
self.word.ket = self.word.cursor;
if find_among_b(self, A_7) == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
if !self.r_double() {
return false;
}
self.word.slice_from(&[]);
if !self.r_undouble() {
return false;
}
return true;
}

fn r_plural(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_8);
if among_var == 0 {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
match among_var {
1 => {
self.word.slice_from(units!("a"));
}
2 => {
self.word.slice_from(units!("e"));
}
3 => {
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

fn r_owned(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_9);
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
self.word.slice_from(units!("e"));
}
3 => {
self.word.slice_from(units!("a"));
}
_ => {}
}
return true;
}

fn r_sing_owner(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_10);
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
_ => {}
}
return true;
}

fn r_plur_owner(&mut self) -> bool {
let mut among_var;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_11);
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
_ => {}
}
return true;
}

}

impl Program for Hungarian {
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
self.r_instrum();
self.word.cursor = self.word.limit - v_2;
let v_3 = self.word.limit - self.word.cursor;
self.r_case();
self.word.cursor = self.word.limit - v_3;
let v_4 = self.word.limit - self.word.cursor;
self.r_case_special();
self.word.cursor = self.word.limit - v_4;
let v_5 = self.word.limit - self.word.cursor;
self.r_case_other();
self.word.cursor = self.word.limit - v_5;
let v_6 = self.word.limit - self.word.cursor;
self.r_factive();
self.word.cursor = self.word.limit - v_6;
let v_7 = self.word.limit - self.word.cursor;
self.r_owned();
self.word.cursor = self.word.limit - v_7;
let v_8 = self.word.limit - self.word.cursor;
self.r_sing_owner();
self.word.cursor = self.word.limit - v_8;
let v_9 = self.word.limit - self.word.cursor;
self.r_plur_owner();
self.word.cursor = self.word.limit - v_9;
let v_10 = self.word.limit - self.word.cursor;
self.r_plural();
self.word.cursor = self.word.limit - v_10;
self.word.cursor = self.word.limit_backward;
return true;
}
}
