use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, MeshGL64};

use super::{BooleanBackend, BooleanError};
use crate::Solid;

/// Boolean operations with the `manifold-rust` library.
pub struct ManifoldBackend;

fn to_manifold(solid: &Solid) -> Result<Manifold, BooleanError> {
    let manifold = Manifold::from_mesh_gl64(&MeshGL64 {
        num_prop: 3,
        vert_properties: solid.positions.as_flattened().to_vec(),
        tri_verts: solid
            .triangles
            .as_flattened()
            .iter()
            .map(|&index| index.into())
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

fn to_solid(manifold: &Manifold) -> Result<Solid, BooleanError> {
    let mesh = manifold.get_mesh_gl64(-1);
    let (positions, _) = mesh.vert_properties.as_chunks::<3>();
    let indices = mesh
        .tri_verts
        .iter()
        .map(|&index| u32::try_from(index))
        .collect::<Result<Vec<u32>, _>>()
        .map_err(|error| BooleanError::Failed {
            reason: error.to_string(),
        })?;
    let (triangles, _) = indices.as_chunks::<3>();
    Ok(Solid {
        positions: positions.to_vec(),
        triangles: triangles.to_vec(),
    })
}

fn to_manifolds(solids: &[Solid]) -> Result<Vec<Manifold>, BooleanError> {
    solids.iter().map(to_manifold).collect()
}

fn to_result(manifold: &Manifold) -> Result<Solid, BooleanError> {
    match manifold.status() {
        Error::NoError => to_solid(manifold),
        status => Err(BooleanError::Failed {
            reason: format!("{status:?}"),
        }),
    }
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
        to_result(&join(to_manifolds(solids)?))
    }

    fn intersect(&self, solids: &[Solid]) -> Result<Solid, BooleanError> {
        let shared = to_manifolds(solids)?
            .into_iter()
            .reduce(|shared, manifold| shared.intersection(&manifold))
            .unwrap_or_else(Manifold::empty);
        to_result(&shared)
    }

    fn subtract(&self, base: &Solid, tools: &[Solid]) -> Result<Solid, BooleanError> {
        to_result(&to_manifold(base)?.difference(&join(to_manifolds(tools)?)))
    }
}
