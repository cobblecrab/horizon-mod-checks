fn box_lines(gizmos: &mut Gizmos, camera: [f64; 3]) {
    ::mod_measurements::due_lines(camera, |line| {
        gizmos.lines.push(horizon_client::gizmos::Line {
            start: line.from,
            end: line.to,
            color: line.colour,
            width: line.width,
        });
    });
}
