use std::f64::consts::TAU;
use std::time::Instant;

use meshaix_geometry::{EncodeError, Solid, encode_maix, shaded_mesh};
use tauri::ipc::Response;

const RING_SEGMENTS: u32 = 500;
const TUBE_SEGMENTS: u32 = 100;
const RING_RADIUS: f64 = 0.7;
const TUBE_RADIUS: f64 = 0.3;

fn torus_point(ring: u32, tube: u32) -> [f64; 3] {
    let ring_angle = f64::from(ring) / f64::from(RING_SEGMENTS) * TAU;
    let tube_angle = f64::from(tube) / f64::from(TUBE_SEGMENTS) * TAU;
    let radius = RING_RADIUS + TUBE_RADIUS * tube_angle.cos();
    [
        radius * ring_angle.cos(),
        radius * ring_angle.sin(),
        TUBE_RADIUS * tube_angle.sin(),
    ]
}

fn torus_quad(ring: u32, tube: u32) -> [[u32; 3]; 2] {
    let index =
        |ring: u32, tube: u32| (ring % RING_SEGMENTS) * TUBE_SEGMENTS + tube % TUBE_SEGMENTS;
    let [a, b, c, d] = [
        index(ring, tube),
        index(ring + 1, tube),
        index(ring + 1, tube + 1),
        index(ring, tube + 1),
    ];
    [[a, b, c], [a, c, d]]
}

fn torus() -> Solid {
    let cells =
        || (0..RING_SEGMENTS).flat_map(|ring| (0..TUBE_SEGMENTS).map(move |tube| (ring, tube)));
    Solid::flat(
        cells()
            .map(|(ring, tube)| torus_point(ring, tube))
            .collect(),
        cells()
            .flat_map(|(ring, tube)| torus_quad(ring, tube))
            .collect(),
        (0..2 * RING_SEGMENTS * TUBE_SEGMENTS)
            .map(|triangle| triangle / 2)
            .collect(),
    )
}

fn build_mesh_bytes() -> Result<Vec<u8>, EncodeError> {
    let start = Instant::now();
    let mesh = shaded_mesh(&torus());
    let built_ms = start.elapsed().as_secs_f64() * 1000.0;
    let bytes = encode_maix(&mesh)?;
    let encoded_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!("{{\"rustBuiltMs\":{built_ms:.1},\"rustEncodedMs\":{encoded_ms:.1}}}");
    Ok(bytes)
}

/// Prints a benchmark result in the terminal.
#[tauri::command]
pub fn print_benchmark_result(report: &str) {
    println!("{report}");
}

/// Builds a mesh of 100,000 triangles through the same path as any part.
#[tauri::command]
pub fn benchmark_mesh() -> Result<Response, String> {
    build_mesh_bytes()
        .map(Response::new)
        .map_err(|error| error.to_string())
}
