/// Returns exact values for quarter turns, so rotated faces can still coincide.
pub fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    let turn = degrees.rem_euclid(360.0);
    if turn == 0.0 {
        return (0.0, 1.0);
    }
    if turn == 90.0 {
        return (1.0, 0.0);
    }
    if turn == 180.0 {
        return (0.0, -1.0);
    }
    if turn == 270.0 {
        return (-1.0, 0.0);
    }
    // The standard library may round differently on each platform, but `libm` does not.
    libm::sincos(turn.to_radians())
}
