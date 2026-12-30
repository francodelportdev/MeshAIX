use std::f64::consts::PI;

use crate::lathe::{ProfileEnds, lathe};
use crate::outline::Corners;
use crate::texture::TextureFit;
use crate::trigonometry::sin_cos_degrees;
use crate::vector::Vector;
use crate::{Axis, Solid};

/// The farthest a flat side may be from the true curve, in meters.
const CURVE_ERROR: f64 = 0.0005;
const MIN_AUTO_SEGMENTS: u32 = 16;
const MAX_AUTO_SEGMENTS: u32 = 64;

/// Chooses how many sides a circle needs to look round at its size.
pub fn auto_segments(radius: f64) -> u32 {
    if radius <= CURVE_ERROR {
        return MIN_AUTO_SEGMENTS;
    }
    let sides = PI / libm::acos(1.0 - CURVE_ERROR / radius);
    // Multiples of 4 put a corner on every axis, so the shape measures exactly its diameter.
    (sides.min(f64::from(MAX_AUTO_SEGMENTS)).ceil() as u32)
        .next_multiple_of(4)
        .clamp(MIN_AUTO_SEGMENTS, MAX_AUTO_SEGMENTS)
}

/// Distance from the center to the middle of a flat side.
pub fn flat_radius(radius: f64, segments: u32) -> f64 {
    let (_, cos) = sin_cos_degrees(180.0 / f64::from(segments));
    radius * cos
}

/// Builds a sphere centered at the origin.
pub fn sphere(radius: f64, segments: u32, fit: &TextureFit) -> Solid {
    let bands = (segments / 2).max(2);
    let profile: Vec<_> = (0..=bands)
        .map(|band| {
            let angle = 180.0 * f64::from(band) / f64::from(bands) - 90.0;
            let (sin, cos) = sin_cos_degrees(angle);
            [radius * cos, radius * sin]
        })
        .collect();
    lathe(
        &profile,
        ProfileEnds::OnAxis,
        Corners::Smooth,
        segments,
        fit,
    )
}

/// Builds a cone along Z, cut flat when the top radius is not zero.
pub fn cone(radius: f64, top_radius: f64, height: f64, segments: u32, fit: &TextureFit) -> Solid {
    let top = height / 2.0;
    let mut profile = vec![[0.0, -top], [radius, -top], [top_radius, top]];
    if top_radius > 0.0 {
        profile.push([0.0, top]);
    }
    lathe(&profile, ProfileEnds::OnAxis, Corners::Sharp, segments, fit)
}

/// Builds a ring around Z. `radius` goes from the center to the middle of the tube.
pub fn torus(radius: f64, tube_radius: f64, segments: u32, fit: &TextureFit) -> Solid {
    let mut tube_segments = (segments / 2).max(3);
    if segments >= MIN_AUTO_SEGMENTS {
        tube_segments = tube_segments.next_multiple_of(4);
    }
    let profile: Vec<_> = (0..tube_segments)
        .map(|side| {
            let (sin, cos) = sin_cos_degrees(360.0 * f64::from(side) / f64::from(tube_segments));
            [radius + tube_radius * cos, tube_radius * sin]
        })
        .collect();
    lathe(
        &profile,
        ProfileEnds::Joined,
        Corners::Smooth,
        segments,
        fit,
    )
}

/// Turns a solid built along Z so it runs along another axis, without rounding.
pub fn align_to_axis(mut solid: Solid, axis: Axis) -> Solid {
    // Both turns send the front side down, so a lying prism rests on a flat side.
    let turn = |[x, y, z]: Vector| match axis {
        Axis::X => [z, x, y],
        Axis::Y => [0.0 - x, z, y],
        Axis::Z => [x, y, z],
    };
    for point in &mut solid.positions {
        *point = turn(*point);
    }
    for normals in &mut solid.normals {
        *normals = normals.map(turn);
    }
    solid
}
