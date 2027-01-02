use super::*;

use mod_api::prelude::*;

#[test]
fn recipes_are_read_and_written_the_same() {
    let rotate = r##"{"block":"framedblocks:framed_stairs","category":"building","result":{"id":"framedblocks:framed_vertical_stairs"},"tool":"#c:tools/wrench"}"##;
    let value = Rotate.decode(rotate).unwrap();
    assert_eq!(value, (vec!["#c:tools/wrench".into()], vec!["framedblocks:framed_stairs".into()], "framedblocks:framed_vertical_stairs".into(), 1));
    assert_eq!(Rotate.decode(&Rotate.write(&value).unwrap()).unwrap(), value);
    let tool = Apply.decode(r#"{"copy_tool":["brush","minecraft:stick"]}"#).unwrap();
    assert_eq!(tool, ["minecraft:brush", "minecraft:stick"]);
    assert_eq!(Apply.decode(&Apply.write(&tool).unwrap()).unwrap(), tool);
}

#[test]
fn a_wrong_recipe_is_refused() {
    for json in [
        "{}",
        r#"{"tool":"a","block":"b"}"#,
        r#"{"tool":"a","block":"b","result":{"id":"c","count":0}}"#,
        r#"{"tool":[],"block":"b","result":{"id":"c"}}"#,
        r#"{"tool":"a","block":"b","result":{"id":"c","components":{}}}"#,
    ] {
        assert!(Rotate.decode(json).is_err(), "{json}");
    }
    assert!(Apply.decode(r#"{"copy_tool":5}"#).is_err());
}

#[test]
fn the_four_places_may_lie_anywhere_in_the_grid() {
    let mut host = mod_api::testing::FakeHost::new();
    let name = Identifier::parse("minecraft:stone").unwrap();
    host.registries.resolve_items([name.clone()]).unwrap();
    let item = host.item_key(&name).unwrap();
    let all = || Some(ItemStack::of(item));
    let grid = |cells: [Option<ItemStack>; 9]| CraftingGrid::new(3, 3, cells.into()).unwrap();
    let corner = grid([None, None, None, None, all(), all(), None, all(), None]);
    let places = Places::find(&corner).unwrap();
    assert_eq!(places.at, [4, 5, 7, 8]);
    assert!(places.camos[0].is_some() && places.camos[1].is_none());
    let wide = grid([all(), None, all(), None, None, None, all(), None, None]);
    assert!(Places::find(&wide).is_none());
    assert!(Places::find(&grid([const { None }; 9])).is_none());
    let row = grid([all(), all(), None, None, None, None, None, None, None]);
    assert!(Places::find(&row).is_none());
}
