use std::collections::HashMap;
use std::io;
use std::time::Duration;

use manifold_rust::cancel::CancelToken;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, MeshGL64, OpType};

use super::surfaces::{SurfaceCorners, Surfaces};
use super::timer::Timer;
use super::{BooleanBackend, BooleanError, Cancellation};
use crate::Solid;

const KEPT: f64 = 1.0;
const REMOVED: f64 = -1.0;

/// Boolean operations with the `manifold-rust` library.
#[derive(Default)]
pub struct ManifoldBackend {
    token: CancelToken,
    cancellation: Cancellation,
    _timer: Option<Timer>,
}

impl ManifoldBackend {
    /// Creates a backend that stops, even in the middle of an operation, when the time is up or it is cancelled.
    pub fn with_limits(time: Duration, cancellation: &Cancellation) -> io::Result<Self> {
        let token = CancelToken::new();
        cancellation.watch(&token);
        let canceller = token.clone();
        let timer = Timer::start(time, move || canceller.cancel())?;
        Ok(Self {
            token,
            cancellation: cancellation.clone(),
            _timer: Some(timer),
        })
    }

    fn check_stopped(&self) -> Result<(), BooleanError> {
        if !self.token.is_cancelled() {
            return Ok(());
        }
        if self.cancellation.is_cancelled() {
            return Err(BooleanError::Cancelled);
        }
        Err(BooleanError::TimedOut)
    }

    fn combine(&self, first: &Manifold, second: &Manifold, operation: OpType) -> Manifold {
        first.boolean_with_token(second, operation, Some(&self.token))
    }

    fn import(
        &self,
        solids: &[Solid],
        surfaces: &mut Surfaces,
        facing: f64,
    ) -> Result<Vec<Manifold>, BooleanError> {
        solids
            .iter()
            .map(|solid| {
                self.check_stopped()?;
                to_manifold(solid, surfaces, facing)
            })
            .collect()
    }

    /// Joins in pairs, because adding shapes one by one to a growing mesh is much slower.
    fn join(&self, mut manifolds: Vec<Manifold>) -> Manifold {
        while manifolds.len() > 1 {
            manifolds = manifolds
                .chunks(2)
                .map(|pair| match pair {
                    [first, second] => self.combine(first, second, OpType::Add),
                    _ => pair[0].clone(),
                })
                .collect();
        }
        manifolds.pop().unwrap_or_else(Manifold::empty)
    }

    fn export(&self, manifold: &Manifold, surfaces: &Surfaces) -> Result<Solid, BooleanError> {
        // A cancelled operation gives an empty mesh, which must not pass as a result.
        self.check_stopped()?;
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
            uvs: Vec::with_capacity(corners.len()),
            facets: Vec::with_capacity(corners.len()),
        };
        let mut new_facets = HashMap::new();
        let mut facet_count = 0;
        let mut next_facet = || {
            facet_count += 1;
            facet_count - 1
        };
        for (triangle, facet) in corners.iter().zip(&mesh.face_id) {
            self.check_stopped()?;
            let points = triangle.map(|vertex| positions[vertex as usize]);
            let (surface, facet) = match surfaces.corners_of(*facet as usize, points) {
                Some(surface) => (
                    surface,
                    *new_facets.entry(*facet).or_insert_with(&mut next_facet),
                ),
                // The library rarely names the wrong face, and then the triangle becomes its own.
                None => (SurfaceCorners::flat(points), next_facet()),
            };
            solid.triangles.push(triangle.map(|vertex| vertex as u32));
            solid.normals.push(surface.normals);
            solid.uvs.push(surface.uvs);
            solid.facets.push(facet);
        }
        Ok(solid)
    }
}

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

impl BooleanBackend for ManifoldBackend {
    fn union(&self, solids: &[Solid]) -> Result<Solid, BooleanError> {
        let mut surfaces = Surfaces::default();
        let joined = self.join(self.import(solids, &mut surfaces, KEPT)?);
        self.export(&joined, &surfaces)
    }

    fn intersect(&self, solids: &[Solid]) -> Result<Solid, BooleanError> {
        let mut surfaces = Surfaces::default();
        let shared = self
            .import(solids, &mut surfaces, KEPT)?
            .into_iter()
            .reduce(|shared, manifold| self.combine(&shared, &manifold, OpType::Intersect))
            .unwrap_or_else(Manifold::empty);
        self.export(&shared, &surfaces)
    }

    fn subtract(&self, base: &Solid, tools: &[Solid]) -> Result<Solid, BooleanError> {
        let mut surfaces = Surfaces::default();
        let base = to_manifold(base, &mut surfaces, KEPT)?;
        let tools = self.join(self.import(tools, &mut surfaces, REMOVED)?);
        let rest = self.combine(&base, &tools, OpType::Subtract);
        self.export(&rest, &surfaces)
    }
}
