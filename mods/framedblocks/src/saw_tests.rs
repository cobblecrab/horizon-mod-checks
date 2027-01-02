use super::*;

fn item(number: u32) -> ItemKey {
    mod_api::__private::parts_installation::item_key(number)
}

fn recipe(material: i32, count: u32, additives: &[i32]) -> Recipe {
    let additives = additives.iter().map(|count| Additive { ingredient: Ingredient::of(Vec::new()), items: Vec::new(), count: *count, tag: None }).collect();
    Recipe { id: String::new(), material, additives, result: ItemStack::new(item(1), count).unwrap(), most: 64 }
}

#[test]
fn numbers_are_the_originals() {
    let all: Vec<Fit> = (0..17).filter_map(Fit::from_number).collect();
    assert_eq!(all.len(), 17);
    assert!(all.iter().enumerate().all(|(at, fit)| fit.number() == at as i32));
    assert_eq!((Fit::from_number(-1), Fit::from_number(17)), (None, None));
    assert_eq!(Fit::Insufficient(2).name(), "insufficient_additive_2");
    assert_eq!(Fit::from_number(16), Some(Fit::Insufficient(2)));
}

#[test]
fn what_one_turn_takes() {
    // A cube is 6144: one gives two slabs, and three of 4096 give two cubes.
    let slab = recipe(3072, 1, &[]);
    let turn = Turn::new(&slab, 6144);
    assert_eq!((turn.input(), turn.output(&slab)), (1, 2));
    let cube = recipe(6144, 1, &[2]);
    let turn = Turn::new(&cube, 4096);
    assert_eq!((turn.input(), turn.output(&cube), turn.additive(&cube.additives[0])), (3, 2, 4));
}

#[test]
fn why_it_cannot_be_made() {
    let cube = recipe(6144, 1, &[2]);
    let (none, few, right, wrong) = (None, Some((1, true)), Some((4, true)), Some((9, false)));
    let fit = |input, value, first| cube.fit(input, value, [first, None, None]);
    assert_eq!(fit(None, 4096, none), Fit::MaterialValue);
    assert_eq!(fit(Some((3, true)), 4096, right), Fit::CamoPresent);
    assert_eq!(fit(Some((1, false)), 4096, right), Fit::MaterialValue);
    assert_eq!(fit(Some((64, false)), -1, right), Fit::MaterialValue);
    assert_eq!(fit(Some((2, false)), 4096, right), Fit::MaterialLcm);
    assert_eq!(fit(Some((3, false)), 4096, none), Fit::Missing(0));
    assert_eq!(fit(Some((3, false)), 4096, wrong), Fit::Incorrect(0));
    assert_eq!(fit(Some((3, false)), 4096, few), Fit::Insufficient(0));
    assert_eq!(fit(Some((3, false)), 4096, right), Fit::Success);
    assert_eq!(cube.fit(Some((3, false)), 4096, [right, right, None]), Fit::Unexpected(1));
    let mut tiny = recipe(64, 1, &[]);
    tiny.most = 16;
    assert_eq!(tiny.fit(Some((1, false)), 6144, [None; 3]), Fit::OutputSize);
}

#[test]
fn ours_come_first() {
    let mut names = ["zeta", ID, "alpha"];
    names.sort_by(|a, b| spaces(a, b));
    assert_eq!(names, [ID, "alpha", "zeta"]);
}
