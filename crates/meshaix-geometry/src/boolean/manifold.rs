use std::collections::HashMap;

use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, MeshGL64};

use super::surfaces::Surfaces;
use super::{BooleanBackend, BooleanError};
use crate::Solid;
use crate::vector::face_normal;

const KEPT: f64 = 1.0;
const REMOVED: f64 = -1.0;

/// Boolean operations with the `manifold-rust` library.
pub struct ManifoldBackend;

/// Converts a solid, numbering its faces so they can be found after the operation.
fn to_manifold(
    solid: &Solid,
    surfaces: &mut Surfaces,
    facing: f64,
) -> Result<Manifold, BooleanError> {
    let first_facet = surfaces.add(solid, facing) as u64;
    let manifold = Manifold::from_mesh_gl64(&MeshGL64 {
        num_prop: 3,
        vert_properties: solid.positions.as_flattened().to_vec(),
        tri_verts: solid
            .triangles
            .as_flattened()
            .iter()
            .map(|&index| index.into())
            .collect(),
        face_id: solid
            .facets
            .iter()
            .map(|&facet| first_facet + u64::from(facet))
            .collect(),
        ..Default::default()
    });
    match manifold.status() {
        Error::NoError => Ok(manifold),
        status => Err(BooleanError::InvalidInput {
            reason: format!("{status:?}"),
        }),
    }
}

fn to_manifolds(
    solids: &[Solid],
    surfaces: &mut Surfaces,
    facing: f64,
) -> Result<Vec<Manifold>, BooleanError> {
    solids
        .iter()
        .map(|solid| to_manifold(solid, surfaces, facing))
        .collect()
}

fn to_solid(manifold: &Manifold, surfaces: &Surfaces) -> Result<Solid, BooleanError> {
    if manifold.status() != Error::NoError {
        return Err(BooleanError::Failed {
            reason: format!("{:?}", manifold.status()),
        });
    }
    let mesh = manifold.get_mesh_gl64(-1);
    let (positions, _) = mesh.vert_properties.as_chunks::<3>();
    let (corners, _) = mesh.tri_verts.as_chunks::<3>();
    let mut solid = Solid {
        positions: positions.to_vec(),
        triangles: Vec::with_capacity(corners.len()),
        normals: Vec::with_capacity(corners.len()),
        facets: Vec::with_capacity(corners.len()),
    };
    let mut new_facets = HashMap::new();
    let mut facet_count = 0;
    let mut next_facet = || {
        facet_count += 1;
        facet_count - 1
    };
    for (triangle, facet) in corners.iter().zip(&mesh.face_id) {
        let points = triangle.map(|vertex| positions[vertex as usize]);
        let (normals, facet) = match surfaces.normals_of(*facet as usize, points) {
            Some(normals) => (
                normals,
                *new_facets.entry(*facet).or_insert_with(&mut next_facet),
            ),
            // The library rarely names the wrong face, and then the triangle becomes its own.
            None => ([face_normal(points); 3], next_facet()),
        };
        solid.triangles.push(triangle.map(|vertex| vertex as u32));
        solid.normals.push(normals);
        solid.facets.push(facet);
    }
    Ok(solid)
}

/// Joins in pairs, because adding shapes one by one to a growing mesh is much slower.
fn join(mut manifolds: Vec<Manifold>) -> Manifold {
    while manifolds.len() > 1 {
        manifolds = manifolds
            .chunks(2)
            .map(|pair| match pair {
                [first, second] => first.union(second),
                _ => pair[0].clone(),
            })
            .collect();
    }
    manifolds.pop().unwrap_or_else(Manifold::empty)
}

impl BooleanBackend for ManifoldBackend {
    fn union(&self, solids: &[Solid]) -> Result<Solid, BooleanError> {
        let mut surfaces = Surfaces::default();
        let joined = join(to_manifolds(solids, &mut surfaces, KEPT)?);
        to_solid(&joined, &surfaces)
    }

    fn intersect(&self, solids: &[Solid]) -> Result<Solid, BooleanError> {
        let mut surfaces = Surfaces::default();
        let shared = to_manifolds(solids, &mut surfaces, KEPT)?
            .into_iter()
            .reduce(|shared, manifold| shared.intersection(&manifold))
            .unwrap_or_else(Manifold::empty);
        to_solid(&shared, &surfaces)
    }

    fn subtract(&self, base: &Solid, tools: &[Solid]) -> Result<Solid, BooleanError> {
        let mut surfaces = Surfaces::default();
        let base = to_manifold(base, &mut surfaces, KEPT)?;
        let tools = join(to_manifolds(tools, &mut surfaces, REMOVED)?);
        to_solid(&base.difference(&tools), &surfaces)
    }
}
