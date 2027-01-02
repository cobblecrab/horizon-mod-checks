use super::*;

/// Forward through everything ends where it began, back undoes each step, and no state comes by twice.
#[test]
fn choosing_goes_round() {
    let mut all = 0;
    for (number, block) in tables().blocks.iter().enumerate() {
        let Some(choice) = block.choice.as_ref().filter(|_| block.own_item()) else { continue };
        let first = Chosen { block: number as u16, state: choice.first, active: true };
        let (mut now, mut seen) = (first, std::collections::BTreeSet::new());
        loop {
            assert!(seen.insert((now.block, now.state)), "{} comes by twice", block.id);
            assert!(lines(now).len() > 1, "{}", block.id);
            let after = next(now, true);
            assert_eq!(next(after, false), now, "{}", block.id);
            now = after;
            if now == first {
                break;
            }
        }
        all += seen.len();
    }
    // `/tmp/dump2/out/cycles.jsonl` says so too: all states of the original's 176 items.
    assert_eq!(all, 2533);
}

#[test]
fn choices_are_kept() {
    let slab = tables().number("framedblocks:framed_slab").unwrap();
    let block = &tables().blocks[usize::from(slab)];
    let chosen = Chosen { block: slab, state: block.with(block.default_state(), "top", "true"), active: true };
    let choices: Choices = Arc::new([(slab, chosen)].into());
    assert_eq!(decode(&encode(&choices).unwrap()).unwrap(), choices);
}
