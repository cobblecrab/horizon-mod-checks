//! Made by tools/guideme/search/snowball.py from FinnishStemmer.java of Lucene 10.3.2. Never change it by hand.
use super::{Among, Program, Word, find_among_b};

#[derive(Default)]
pub struct Finnish {
word: Word,
i_p2: i32,
i_p1: i32,
b_ending_removed: bool,
s_x: Vec<u16>,
}

const A_0: &[Among<Finnish>] = &[
Among(units!("pa"), -1, 1, None),
Among(units!("sti"), -1, 2, None),
Among(units!("kaan"), -1, 1, None),
Among(units!("han"), -1, 1, None),
Among(units!("kin"), -1, 1, None),
Among(units!("hän"), -1, 1, None),
Among(units!("kään"), -1, 1, None),
Among(units!("ko"), -1, 1, None),
Among(units!("pä"), -1, 1, None),
Among(units!("kö"), -1, 1, None),
];
const A_1: &[Among<Finnish>] = &[
Among(units!("lla"), -1, -1, None),
Among(units!("na"), -1, -1, None),
Among(units!("ssa"), -1, -1, None),
Among(units!("ta"), -1, -1, None),
Among(units!("lta"), 3, -1, None),
Among(units!("sta"), 3, -1, None),
];
const A_2: &[Among<Finnish>] = &[
Among(units!("llä"), -1, -1, None),
Among(units!("nä"), -1, -1, None),
Among(units!("ssä"), -1, -1, None),
Among(units!("tä"), -1, -1, None),
Among(units!("ltä"), 3, -1, None),
Among(units!("stä"), 3, -1, None),
];
const A_3: &[Among<Finnish>] = &[
Among(units!("lle"), -1, -1, None),
Among(units!("ine"), -1, -1, None),
];
const A_4: &[Among<Finnish>] = &[
Among(units!("nsa"), -1, 3, None),
Among(units!("mme"), -1, 3, None),
Among(units!("nne"), -1, 3, None),
Among(units!("ni"), -1, 2, None),
Among(units!("si"), -1, 1, None),
Among(units!("an"), -1, 4, None),
Among(units!("en"), -1, 6, None),
Among(units!("än"), -1, 5, None),
Among(units!("nsä"), -1, 3, None),
];
const A_5: &[Among<Finnish>] = &[
Among(units!("aa"), -1, -1, None),
Among(units!("ee"), -1, -1, None),
Among(units!("ii"), -1, -1, None),
Among(units!("oo"), -1, -1, None),
Among(units!("uu"), -1, -1, None),
Among(units!("ää"), -1, -1, None),
Among(units!("öö"), -1, -1, None),
];
const A_6: &[Among<Finnish>] = &[
Among(units!("a"), -1, 8, None),
Among(units!("lla"), 0, -1, None),
Among(units!("na"), 0, -1, None),
Among(units!("ssa"), 0, -1, None),
Among(units!("ta"), 0, -1, None),
Among(units!("lta"), 4, -1, None),
Among(units!("sta"), 4, -1, None),
Among(units!("tta"), 4, 2, None),
Among(units!("lle"), -1, -1, None),
Among(units!("ine"), -1, -1, None),
Among(units!("ksi"), -1, -1, None),
Among(units!("n"), -1, 7, None),
Among(units!("han"), 11, 1, None),
Among(units!("den"), 11, -1, Some(Finnish::r_vi)),
Among(units!("seen"), 11, -1, Some(Finnish::r_long)),
Among(units!("hen"), 11, 2, None),
Among(units!("tten"), 11, -1, Some(Finnish::r_vi)),
Among(units!("hin"), 11, 3, None),
Among(units!("siin"), 11, -1, Some(Finnish::r_vi)),
Among(units!("hon"), 11, 4, None),
Among(units!("hän"), 11, 5, None),
Among(units!("hön"), 11, 6, None),
Among(units!("ä"), -1, 8, None),
Among(units!("llä"), 22, -1, None),
Among(units!("nä"), 22, -1, None),
Among(units!("ssä"), 22, -1, None),
Among(units!("tä"), 22, -1, None),
Among(units!("ltä"), 26, -1, None),
Among(units!("stä"), 26, -1, None),
Among(units!("ttä"), 26, 2, None),
];
const A_7: &[Among<Finnish>] = &[
Among(units!("eja"), -1, -1, None),
Among(units!("mma"), -1, 1, None),
Among(units!("imma"), 1, -1, None),
Among(units!("mpa"), -1, 1, None),
Among(units!("impa"), 3, -1, None),
Among(units!("mmi"), -1, 1, None),
Among(units!("immi"), 5, -1, None),
Among(units!("mpi"), -1, 1, None),
Among(units!("impi"), 7, -1, None),
Among(units!("ejä"), -1, -1, None),
Among(units!("mmä"), -1, 1, None),
Among(units!("immä"), 10, -1, None),
Among(units!("mpä"), -1, 1, None),
Among(units!("impä"), 12, -1, None),
];
const A_8: &[Among<Finnish>] = &[
Among(units!("i"), -1, -1, None),
Among(units!("j"), -1, -1, None),
];
const A_9: &[Among<Finnish>] = &[
Among(units!("mma"), -1, 1, None),
Among(units!("imma"), 0, -1, None),
];

const G_AEI: &[u8] = &[17, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8];
const G_C: &[u8] = &[119, 223, 119, 1];
const G_V1: &[u8] = &[17, 65, 16, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32];
const G_V2: &[u8] = &[17, 65, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32];
const G_PARTICLE_END: &[u8] = &[17, 97, 24, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 32];

impl Finnish {
fn r_mark_regions(&mut self) -> bool {
self.i_p1 = self.word.limit;
self.i_p2 = self.word.limit;
'golab0: loop {
let v_1 = self.word.cursor;
'lab1: {
if !self.word.in_grouping(G_V1, 97, 246) {
break 'lab1;
}
self.word.cursor = v_1;
break 'golab0;
}
self.word.cursor = v_1;
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
'golab2: loop {
'lab3: {
if !self.word.out_grouping(G_V1, 97, 246) {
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
'golab4: loop {
let v_3 = self.word.cursor;
'lab5: {
if !self.word.in_grouping(G_V1, 97, 246) {
break 'lab5;
}
self.word.cursor = v_3;
break 'golab4;
}
self.word.cursor = v_3;
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
'golab6: loop {
'lab7: {
if !self.word.out_grouping(G_V1, 97, 246) {
break 'lab7;
}
break 'golab6;
}
if self.word.cursor >= self.word.limit {
return false;
}
self.word.cursor += 1;
}
self.i_p2 = self.word.cursor;
return true;
}

fn r_r2(&mut self) -> bool {
return self.i_p2 <= self.word.cursor;
}

fn r_particle_etc(&mut self) -> bool {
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
if !self.word.in_grouping_b(G_PARTICLE_END, 97, 246) {
return false;
}
}
2 => {
if !self.r_r2() {
return false;
}
}
_ => {}
}
self.word.slice_from(&[]);
return true;
}

fn r_possessive(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_4);
if among_var == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
match among_var {
1 => {
{
let v_3 = self.word.limit - self.word.cursor;
'lab0: {
if !self.word.eq_s_b(units!("k")) {
break 'lab0;
}
return false;
}
self.word.cursor = self.word.limit - v_3;
}
self.word.slice_from(&[]);
}
2 => {
self.word.slice_from(&[]);
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("kse")) {
return false;
}
self.word.bra = self.word.cursor;
self.word.slice_from(units!("ksi"));
}
3 => {
self.word.slice_from(&[]);
}
4 => {
if find_among_b(self, A_1) == 0 {
return false;
}
self.word.slice_from(&[]);
}
5 => {
if find_among_b(self, A_2) == 0 {
return false;
}
self.word.slice_from(&[]);
}
6 => {
if find_among_b(self, A_3) == 0 {
return false;
}
self.word.slice_from(&[]);
}
_ => {}
}
return true;
}

fn r_long(&mut self) -> bool {
if find_among_b(self, A_5) == 0 {
return false;
}
return true;
}

fn r_vi(&mut self) -> bool {
if !self.word.eq_s_b(units!("i")) {
return false;
}
if !self.word.in_grouping_b(G_V2, 97, 246) {
return false;
}
return true;
}

fn r_case_ending(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_6);
if among_var == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
match among_var {
1 => {
if !self.word.eq_s_b(units!("a")) {
return false;
}
}
2 => {
if !self.word.eq_s_b(units!("e")) {
return false;
}
}
3 => {
if !self.word.eq_s_b(units!("i")) {
return false;
}
}
4 => {
if !self.word.eq_s_b(units!("o")) {
return false;
}
}
5 => {
if !self.word.eq_s_b(units!("ä")) {
return false;
}
}
6 => {
if !self.word.eq_s_b(units!("ö")) {
return false;
}
}
7 => {
let v_3 = self.word.limit - self.word.cursor;
'lab0: {
let v_4 = self.word.limit - self.word.cursor;
'lab1: {
let v_5 = self.word.limit - self.word.cursor;
'lab2: {
if !self.r_long() {
break 'lab2;
}
break 'lab1;
}
self.word.cursor = self.word.limit - v_5;
if !self.word.eq_s_b(units!("ie")) {
self.word.cursor = self.word.limit - v_3;
break 'lab0;
}
}
self.word.cursor = self.word.limit - v_4;
if self.word.cursor <= self.word.limit_backward {
self.word.cursor = self.word.limit - v_3;
break 'lab0;
}
self.word.cursor -= 1;
self.word.bra = self.word.cursor;
}
}
8 => {
if !self.word.in_grouping_b(G_V1, 97, 246) {
return false;
}
if !self.word.in_grouping_b(G_C, 98, 122) {
return false;
}
}
_ => {}
}
self.word.slice_from(&[]);
self.b_ending_removed = true;
return true;
}

fn r_other_endings(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p2 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p2;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_7);
if among_var == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
match among_var {
1 => {
{
let v_3 = self.word.limit - self.word.cursor;
'lab0: {
if !self.word.eq_s_b(units!("po")) {
break 'lab0;
}
return false;
}
self.word.cursor = self.word.limit - v_3;
}
}
_ => {}
}
self.word.slice_from(&[]);
return true;
}

fn r_i_plural(&mut self) -> bool {
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
if find_among_b(self, A_8) == 0 {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_2;
self.word.slice_from(&[]);
return true;
}

fn r_t_plural(&mut self) -> bool {
let mut among_var;
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("t")) {
self.word.limit_backward = v_2;
return false;
}
self.word.bra = self.word.cursor;
let v_3 = self.word.limit - self.word.cursor;
if !self.word.in_grouping_b(G_V1, 97, 246) {
self.word.limit_backward = v_2;
return false;
}
self.word.cursor = self.word.limit - v_3;
self.word.slice_from(&[]);
self.word.limit_backward = v_2;
if self.word.cursor < self.i_p2 {
return false;
}
let v_5 = self.word.limit_backward;
self.word.limit_backward = self.i_p2;
self.word.ket = self.word.cursor;
among_var = find_among_b(self, A_9);
if among_var == 0 {
self.word.limit_backward = v_5;
return false;
}
self.word.bra = self.word.cursor;
self.word.limit_backward = v_5;
match among_var {
1 => {
{
let v_6 = self.word.limit - self.word.cursor;
'lab0: {
if !self.word.eq_s_b(units!("po")) {
break 'lab0;
}
return false;
}
self.word.cursor = self.word.limit - v_6;
}
}
_ => {}
}
self.word.slice_from(&[]);
return true;
}

fn r_tidy(&mut self) -> bool {
if self.word.cursor < self.i_p1 {
return false;
}
let v_2 = self.word.limit_backward;
self.word.limit_backward = self.i_p1;
let v_3 = self.word.limit - self.word.cursor;
'lab0: {
let v_4 = self.word.limit - self.word.cursor;
if !self.r_long() {
break 'lab0;
}
self.word.cursor = self.word.limit - v_4;
self.word.ket = self.word.cursor;
if self.word.cursor <= self.word.limit_backward {
break 'lab0;
}
self.word.cursor -= 1;
self.word.bra = self.word.cursor;
self.word.slice_from(&[]);
}
self.word.cursor = self.word.limit - v_3;
let v_5 = self.word.limit - self.word.cursor;
'lab1: {
self.word.ket = self.word.cursor;
if !self.word.in_grouping_b(G_AEI, 97, 228) {
break 'lab1;
}
self.word.bra = self.word.cursor;
if !self.word.in_grouping_b(G_C, 98, 122) {
break 'lab1;
}
self.word.slice_from(&[]);
}
self.word.cursor = self.word.limit - v_5;
let v_6 = self.word.limit - self.word.cursor;
'lab2: {
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("j")) {
break 'lab2;
}
self.word.bra = self.word.cursor;
'lab3: {
let v_7 = self.word.limit - self.word.cursor;
'lab4: {
if !self.word.eq_s_b(units!("o")) {
break 'lab4;
}
break 'lab3;
}
self.word.cursor = self.word.limit - v_7;
if !self.word.eq_s_b(units!("u")) {
break 'lab2;
}
}
self.word.slice_from(&[]);
}
self.word.cursor = self.word.limit - v_6;
let v_8 = self.word.limit - self.word.cursor;
'lab5: {
self.word.ket = self.word.cursor;
if !self.word.eq_s_b(units!("o")) {
break 'lab5;
}
self.word.bra = self.word.cursor;
if !self.word.eq_s_b(units!("j")) {
break 'lab5;
}
self.word.slice_from(&[]);
}
self.word.cursor = self.word.limit - v_8;
self.word.limit_backward = v_2;
'golab6: loop {
let v_9 = self.word.limit - self.word.cursor;
'lab7: {
if !self.word.out_grouping_b(G_V1, 97, 246) {
break 'lab7;
}
self.word.cursor = self.word.limit - v_9;
break 'golab6;
}
self.word.cursor = self.word.limit - v_9;
if self.word.cursor <= self.word.limit_backward {
return false;
}
self.word.cursor -= 1;
}
self.word.ket = self.word.cursor;
if !self.word.in_grouping_b(G_C, 98, 122) {
return false;
}
self.word.bra = self.word.cursor;
self.s_x = self.word.slice();
if !self.word.eq_s_b(&self.s_x.clone()) {
return false;
}
self.word.slice_from(&[]);
return true;
}

}

impl Program for Finnish {
fn word(&mut self) -> &mut Word {
&mut self.word
}

fn run(&mut self) -> bool {
let v_1 = self.word.cursor;
self.r_mark_regions();
self.word.cursor = v_1;
self.b_ending_removed = false;
self.word.limit_backward = self.word.cursor;
self.word.cursor = self.word.limit;
let v_2 = self.word.limit - self.word.cursor;
self.r_particle_etc();
self.word.cursor = self.word.limit - v_2;
let v_3 = self.word.limit - self.word.cursor;
self.r_possessive();
self.word.cursor = self.word.limit - v_3;
let v_4 = self.word.limit - self.word.cursor;
self.r_case_ending();
self.word.cursor = self.word.limit - v_4;
let v_5 = self.word.limit - self.word.cursor;
self.r_other_endings();
self.word.cursor = self.word.limit - v_5;
'lab0: {
'lab1: {
if !self.b_ending_removed {
break 'lab1;
}
let v_7 = self.word.limit - self.word.cursor;
self.r_i_plural();
self.word.cursor = self.word.limit - v_7;
break 'lab0;
}
let v_8 = self.word.limit - self.word.cursor;
self.r_t_plural();
self.word.cursor = self.word.limit - v_8;
}
let v_9 = self.word.limit - self.word.cursor;
self.r_tidy();
self.word.cursor = self.word.limit - v_9;
self.word.cursor = self.word.limit_backward;
return true;
}
}
