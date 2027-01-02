//! Beside real Java: `corners.bin` holds what the original made of the sides of a block of stone, for every different cut.
use super::{Dir, Quad};
use crate::tables::tables;

/// A side of the stone the original was tried with. Its top and bottom lay turned around.
fn stone(facing: Dir) -> Quad {
    let around = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [a, b, c, d];
    let (o, l) = (0.0, 1.0);
    let positions = match facing {
        Dir::Down => around([o, o, l], [o, o, o], [l, o, o], [l, o, l]),
        Dir::Up => around([o, l, o], [o, l, l], [l, l, l], [l, l, o]),
        Dir::North => around([l, l, o], [l, o, o], [o, o, o], [o, l, o]),
        Dir::South => around([o, l, l], [o, o, l], [l, o, l], [l, l, l]),
        Dir::West => around([o, l, o], [o, o, o], [o, o, l], [o, l, l]),
        Dir::East => around([l, l, l], [l, o, l], [l, o, o], [l, l, o]),
    };
    let mut uvs = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    if facing.axis() == 1 {
        uvs = uvs.map(|[u, v]| [1.0 - u, 1.0 - v]);
    }
    Quad::new(positions, uvs, facing, 0)
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| if crc & 1 != 0 { crc >> 1 ^ 0xEDB8_8320 } else { crc >> 1 })
    })
}

#[test]
fn every_cut_is_the_same_as_in_java() {
    let cuts: std::collections::HashMap<_, _> = tables()
        .pictures
        .iter()
        .flat_map(|picture| &picture.quads)
        .map(|cut| ((cut.from as u8, cut.ops.as_ptr()), cut))
        .collect();
    let lists = &tables().ops;
    let (mut seen, mut wrong) = (0, Vec::new());
    for row in include_bytes!("../tests/corners.bin").chunks_exact(23) {
        let from = Dir::ALL[usize::from(row[0])];
        let list = &lists[usize::from(u16::from_le_bytes([row[1], row[2]]))];
        let mark = u32::from_le_bytes([row[3], row[4], row[5], row[6]]);
        let mut quad = stone(from);
        assert!(quad.apply(list), "{from:?} {list:?}");
        let bytes: Vec<u8> = quad.positions.iter().flatten().flat_map(|v| (v + 0.0).to_le_bytes()).collect();
        let uvs = row[7..].as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 4096.0);
        let off = quad.uvs.iter().flatten().zip(uvs).any(|(own, java)| (own - java).abs() > 0.002);
        if crc32(&bytes) != mark || off {
            wrong.push(format!("{from:?} {list:?}\n  {:?}\n  {:?} {off}", quad.positions, quad.uvs));
        }
        seen += 1;
    }
    assert_eq!(seen, cuts.len());
    assert!(wrong.is_empty(), "{} of {seen} differ:\n{}", wrong.len(), wrong[..wrong.len().min(12)].join("\n"));
}
