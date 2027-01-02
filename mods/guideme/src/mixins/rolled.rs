fn rolled(matrix: Mat4, rect: [f32; 4]) -> Mat4 {
    let Some(roll) = ::mod_guideme::engine::staged_roll() else {
        return matrix;
    };
    let middle = Vec3::new((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0, 0.0);
    Mat4::from_translation(middle)
        * Mat4::from_rotation_z(-roll.to_radians())
        * Mat4::from_translation(-middle)
        * matrix
}
