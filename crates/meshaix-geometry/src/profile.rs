use crate::lathe::{ProfileEnds, ProfilePoint, lathe};
use crate::outline::{Corners, corner_normal, outward};
use crate::texture::{TextureFit, planar_uv};
use crate::{Contour, Solid};

/// Raises an outline along Z, centered at `z = 0`.
pub fn extrude(contour: &Contour, height: f64, fit: &TextureFit) -> Solid {
    let points = contour.points();
    let count = points.len() as u32;
    let top = height / 2.0;
    let positions: Vec<_> = [-top, top]
        .iter()
        .flat_map(|z| points.iter().map(|[x, y]| [*x, *y, *z]))
        .collect();
    let cap_uvs = |triangle: [u32; 3], facing| {
        triangle.map(|vertex| planar_uv(fit.stretched(positions[vertex as usize]), facing))
    };
    let walls = unroll_walls(points, fit);
    let [low, high] = [-top, top].map(|z| z * fit.stretch[2]);

    let [down, up] = [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0]];
    let caps = contour.triangles().iter().flat_map(|[a, b, c]| {
        let [below, above] = [[*a, *c, *b], [a + count, b + count, c + count]];
        [
            (below, [down; 3], cap_uvs(below, down), 0),
            (above, [up; 3], cap_uvs(above, up), 1),
        ]
    });
    let sides = (0..count).flat_map(|start| {
        let end = (start + 1) % count;
        let [first, last] = side_normals(points, start as usize);
        let [left, right] = walls[start as usize];
        [
            (
                [start, end, end + count],
                [first, last, last],
                [[left, low], [right, low], [right, high]],
                start + 2,
            ),
            (
                [start, end + count, start + count],
                [first, last, first],
                [[left, low], [right, high], [left, high]],
                start + 2,
            ),
        ]
    });
    let mut triangles = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut facets = Vec::new();
    for (triangle, corner_normals, corner_uvs, facet) in caps.chain(sides) {
        triangles.push(triangle);
        normals.push(corner_normals);
        uvs.push(corner_uvs);
        facets.push(facet);
    }
    Solid {
        positions,
        triangles,
        normals,
        uvs,
        facets,
    }
}

/// Where each side of an outline starts and ends on a texture that goes around it.
fn unroll_walls(points: &[[f64; 2]], fit: &TextureFit) -> Vec<[f64; 2]> {
    let count = points.len();
    let toward_seam = |[x, y]: [f64; 2]| x * fit.seam[0] + y * fit.seam[1];
    let seam = (0..count).fold(0, |best, point| {
        if toward_seam(points[point]) > toward_seam(points[best]) {
            point
        } else {
            best
        }
    });
    let mut walls = vec![[0.0; 2]; count];
    let mut along = 0.0;
    for step in 0..count {
        let side = (seam + step) % count;
        let [x, y] = outward(points, side);
        // A side is perpendicular to its outward direction, and just as long.
        let end = along + libm::hypot(y * fit.stretch[0], x * fit.stretch[1]);
        walls[side] = [along, end];
        along = end;
    }
    let middle = along / 2.0;
    walls.iter().map(|wall| wall.map(|u| u - middle)).collect()
}

/// The direction a side of an outline faces at both ends.
fn side_normals(points: &[[f64; 2]], side: usize) -> [[f64; 3]; 2] {
    let count = points.len();
    let own = outward(points, side);
    [(side + count - 1) % count, (side + 1) % count].map(|neighbor| {
        let [x, y] = corner_normal(own, outward(points, neighbor), Corners::ByAngle);
        [x, y, 0.0]
    })
}

/// Turns an outline around Z. Its points are the distance to the axis and the height.
pub fn revolve(contour: &Contour, segments: u32, fit: &TextureFit) -> Solid {
    lathe(
        &separate_axis_points(contour.points()),
        ProfileEnds::Joined,
        Corners::ByAngle,
        segments,
        fit,
    )
}

/// Prepares the points on the axis, where the whole turn collapses into one vertex.
fn separate_axis_points(points: &[ProfilePoint]) -> Vec<ProfilePoint> {
    let count = points.len();
    let is_on_axis = |index: usize| points[index % count][0] == 0.0;
    (0..count)
        .flat_map(|index| {
            let copies = match (is_on_axis(index + count - 1), is_on_axis(index + 1)) {
                _ if !is_on_axis(index) => 1,
                // Inside the solid, so no triangle uses it.
                (true, true) => 0,
                // The surface touches itself here, and sharing the vertex would join both sides.
                (false, false) => 2,
                _ => 1,
            };
            std::iter::repeat_n(points[index], copies)
        })
        .collect()
}
