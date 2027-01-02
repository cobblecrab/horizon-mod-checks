//! Made by tools/guideme/search/snowball.py from DutchStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among, find_among_b};

#[derive(Default)]
pub struct Dutch {
word: Word,
i_p2: i32,
i_p1: i32,
b_e_found: bool,
}

const A_0: &[Among<Dutch>] = &[
Among(units!(""), -1, 6, None),
Among(units!("á"), 0, 1, None),
Among(units!("ä"), 0, 1, None),
Among(units!("é"), 0, 2, None),
Among(units!("ë"), 0, 2, None),
Among(units!("í"), 0, 3, None),
Among(units!("ï"), 0, 3, None),
Among(units!("ó"), 0, 4, None),
Among(units!("ö"), 0, 4, None),
Among(units!("ú"), 0, 5, None),
Among(units!("ü"), 0, 5, None),
];
const A_1: &[Among<Dutch>] = &[
Among(units!(""), -1, 3, None),
Among(units!("I"), 0, 2, None),
Among(units!("Y"), 0, 1, None),
];
const A_2: &[Among<Dutch>] = &[
Among(units!("dd"), -1, -1, None),
Among(units!("kk"), -1, -1, None),
Among(units!("tt"), -1, -1, None),
];
const A_3: &[Among<Dutch>] = &[
Among(units!("ene"), -1, 2, None),
Among(units!("se"), -1, 3, None),
Among(units!("en"), -1, 2, None),
Among(units!("heden"), 2, 1, None),
Among(units!("s"), -1, 3, None),
];
const A_4: &[Among<Dutch>] = &[
Among(units!("end"), -1, 1, None),
Among(units!("ig"), -1, 2, None),
Among(units!("ing"), -1, 1, None),
Among(units!("lijk"), -1, 3, None),
Among(units!("baar"), -1, 4, None),
Among(units!("bar"), -1, 5, None),
];
const A_5: &[Among<Dutch>] = &[
Among(units!("aa"), -1, -1, None),
Among(units!("ee"), -1, -1, None),
Among(units!("oo"), -1, -1, None),
Among(units!("uu"), -1, -1, None),
];

const G_V: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128];
const G_V_I: &[u8] = &[1, 0, 0, 17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128];
const G_V_J: &[u8] = &[17, 67, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128];

impl Dutch {
fn r_prelude(&mut self) -> bool {
let mut among_var;
let v_1 = self.word.cursor;
'again2: loop {
let v_2 = self.word.cursor;
'lab0: {
self.word.bra = self.word.cursor;
among_var = find_among(self, A_0);
self.word.ket = self.word.cursor;
match among_var {
1 => {
self.word.slice_from(units!("a"));
}
2 => {
self.word.slice_from(units!("e"));
}
3 => {
self.word.slice_from(units!("i"));
}
4 => {
self.word.slice_from(units!("o"));
}
5 => {
self.word.slice_from(units!("u"));
}
6 => {
if self.word.cursor >= self.word.limit {
break 'lab0;
}
self.word.cursor += 1;
}
_ => {}
}
continue 'again2;
}
self.word.cursor = v_2;
break;
}
self.word.cursor = v_1;
let v_3 = self.word.cursor;
'lab1: {
self.word.bra = self.word.cursor;
if !self.word.eq_s(units!("y")) {
self.word.cursor = v_3;
break 'lab1;
}
self.word.ket = self.word.cursor;
self.word.slice_from(units!("Y"));
}
'again48: loop {
let v_4 = self.word.cursor;
'lab2: {
'golab3: loop {
let v_5 = self.word.cursor;
'lab4: {
if !self.word.in_grouping(G_V, 97, 232) {
break 'lab4;
}
self.word.bra = self.word.cursor;
'lab5: {
let v_6 = self.word.cursor;
'lab6: {
if !self.word.eq_s(units!("i")) {
break 'lab6;
}
self.word.ket = self.word.cursor;
if !self.word.in_grouping(G_V, 97, 232) {
break 'lab6;
}
self.word.slice_from(units!("I"));
break 'lab5;
}
self.word.cursor = v_6;
if !self.word.eq_s(units!("y")) {
break 'lab4;
}
self.word.ket = self.word.cursor;
self.word.slice_from(units!("Y"));
}
self.word.cursor = v_5;
break 'golab3;
}
self.word.cursor = v_5;
if self.word.cursor >= self.word.limit {
break 'lab2;
}
self.word.cursor += 1;
}
continue 'again48;
}
self.word.cursor = v_4;
break;
}
return true;
}

fn r_mark_regions(&mut self) -> bool {
self.i_p1 = self.word.limit;
self.i_p2 = self.word.limit;
'golab0: loop {
'lab1: {
if !self.word.in_grouping(G_V, 97, 232) {
break 'lab1;
}
break 'golab0;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
'golab2: loop {
'lab3: {
if !self.word.out_grouping(G_V, 97, 232) {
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
if self.i_p1 >= 3 {
break 'lab4;
}
self.i_p1 = 3;
}
'golab5: loop {
'lab6: {
if !self.word.in_grouping(G_V, 97, 232) {
break 'lab6;
}
break 'golab5;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
'golab7: loop {
'lab8: {
if !self.word.out_grouping(G_V, 97, 232) {
break 'lab8;
}
break 'golab7;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
self.i_p2 = self.word.cursor;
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
self.word.slice_from(units!("y"));
}
2 => {
self.word.slice_from(units!("i"));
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

fn r_r1(&mut self) -> bool {
return self.i_p1 <= self.word.cursor;
}

fn r_r2(&mut self) -> bool {
return self.i_p2 <= self.word.cursor;
}

fn r_undouble(&mut self) -> bool {
let v_1 = self.word.limit - self.word.cursor;
if find_among_b(self, A_2) == 0 {
return false;
}
self.word.cursor = self.word.limit - v_1;
self.word.ket = self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
return true;
}

fn r_e_ending(&mut self) -> bool {
self.b_e_found = false;
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("e")) {
return false;
}
self.word.bra = self.word.cursor;
if !self.r_r1() {
return false;
}
let v_1 = self.word.limit - self.word.cursor;
if !self.word.out_grouping_b(G_V, 97, 232) {
return false;
}
self.word.cursor = self.word.limit - v_1;
self.word.slice_from(&[]);
self.b_e_found = true;
if !self.r_undouble() {
return false;
}
return true;
}

fn r_en_ending(&mut self) -> bool {
if !self.r_r1() {
return false;
}
let v_1 = self.word.limit - self.word.cursor;
if !self.word.out_grouping_b(G_V, 97, 232) {
return false;
}
self.word.cursor = self.word.limit - v_1;
{
let v_2 = self.word.limit - self.word.cursor;
'lab0: {
if !self.word.eq_s_b(units!("gem")) {
break 'lab0;
}
return false;
}
self.word.cursor = self.word.limit - v_2;
}
self.word.slice_from(&[]);
if !self.r_undouble() {
return false;
}
return true;
}

fn r_standard_suffix(&mut self) -> bool {
let mut among_var;
let v_1 = self.word.limit - self.word.cursor;
'lab0: {
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_3);
if among_var == 0 {
break 'lab0;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r1() {
break 'lab0;
}
self.word.slice_from(units!("heid"));
}
2 => {
if !self.r_en_ending() {
break 'lab0;
}
}
3 => {
if !self.r_r1() {
break 'lab0;
}
if !self.word.out_grouping_b(G_V_J, 97, 232) {
break 'lab0;
}
self.word.slice_from(&[]);
}
_ => {}
}
}
self.word.cursor = self.word.limit - v_1;
let v_2 = self.word.limit - self.word.cursor;
self.r_e_ending();
self.word.cursor = self.word.limit - v_2;
let v_3 = self.word.limit - self.word.cursor;
'lab1: {
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("heid")) {
break 'lab1;
}
self.word.bra = self.word.cursor;
if !self.r_r2() {
break 'lab1;
}
{
let v_4 = self.word.limit - self.word.cursor;
'lab2: {
if !self.word.eq_s_b(units!("c")) {
break 'lab2;
}
break 'lab1;
}
self.word.cursor = self.word.limit - v_4;
}
self.word.slice_from(&[]);
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("en")) {
break 'lab1;
}
self.word.bra = self.word.cursor;
if !self.r_en_ending() {
break 'lab1;
}
}
self.word.cursor = self.word.limit - v_3;
let v_5 = self.word.limit - self.word.cursor;
'lab3: {
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_4);
if among_var == 0 {
break 'lab3;
}
self.word.bra = self.word.cursor;
match among_var {
1 => {
if !self.r_r2() {
break 'lab3;
}
self.word.slice_from(&[]);
'lab4: {
let v_6 = self.word.limit - self.word.cursor;
'lab5: {
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("ig")) {
break 'lab5;
}
self.word.bra = self.word.cursor;
if !self.r_r2() {
break 'lab5;
}
{
let v_7 = self.word.limit - self.word.cursor;
'lab6: {
if !self.word.eq_s_b(units!("e")) {
break 'lab6;
}
break 'lab5;
}
self.word.cursor = self.word.limit - v_7;
}
self.word.slice_from(&[]);
break 'lab4;
}
self.word.cursor = self.word.limit - v_6;
if !self.r_undouble() {
break 'lab3;
}
}
}
2 => {
if !self.r_r2() {
break 'lab3;
}
{
let v_8 = self.word.limit - self.word.cursor;
'lab7: {
if !self.word.eq_s_b(units!("e")) {
break 'lab7;
}
break 'lab3;
}
self.word.cursor = self.word.limit - v_8;
}
self.word.slice_from(&[]);
}
3 => {
if !self.r_r2() {
break 'lab3;
}
self.word.slice_from(&[]);
if !self.r_e_ending() {
break 'lab3;
}
}
4 => {
if !self.r_r2() {
break 'lab3;
}
self.word.slice_from(&[]);
}
5 => {
if !self.r_r2() {
break 'lab3;
}
if !self.b_e_found {
break 'lab3;
}
self.word.slice_from(&[]);
}
_ => {}
}
}
self.word.cursor = self.word.limit - v_5;
let v_9 = self.word.limit - self.word.cursor;
'lab8: {
if !self.word.out_grouping_b(G_V_I, 73, 232) {
break 'lab8;
}
let v_10 = self.word.limit - self.word.cursor;
if find_among_b(self, A_5) == 0 {
break 'lab8;
}
if !self.word.out_grouping_b(G_V, 97, 232) {
break 'lab8;
}
self.word.cursor = self.word.limit - v_10;
self.word.ket = self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
break 'lab8;
}
self.word.cursor -= 1;
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
}
self.word.cursor = self.word.limit - v_9;
return true;
}

}

impl Program for Dutch {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
let v_1 = self.word.cursor;
self.r_prelude();
self.word.cursor = v_1;
let v_2 = self.word.cursor;
self.r_mark_regions();
self.word.cursor = v_2;
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
self.r_standard_suffix();
self.word.cursor = self.word.limit_backward;
let v_4 = self.word.cursor;
self.r_postlude();
self.word.cursor = v_4;
return true;
}
}
