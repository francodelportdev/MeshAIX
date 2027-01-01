use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use meshaix_geometry::{Axis, Bounds, Mesh, Solid, reflect, shaded_mesh};
use serde::{Serialize, Serializer};
use serde_json::Value;

const AXES: [(&str, Axis); 3] = [("x", Axis::X), ("y", Axis::Y), ("z", Axis::Z)];
const MIRROR_EXAMPLES: &str = r#""x" or ["x", "y"]"#;

/// The axes along which a part is reflected, in recipe coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mirror([bool; 3]);

impl Mirror {
    /// Reads one axis or a list of them.
    pub fn read(value: &Value) -> Result<Self, String> {
        let error = |problem: String| format!("mirror: {problem}. Example: {MIRROR_EXAMPLES}");
        let names = match value {
            Value::Array(names) => names.as_slice(),
            name => std::slice::from_ref(name),
        };
        let mut mirror = Self::default();
        for name in names {
            let axis = AXES
                .iter()
                .position(|(axis, _)| name.as_str() == Some(axis))
                .ok_or_else(|| {
                    error(format!(
                        "must be \"x\", \"y\", \"z\" or a list, got {value}"
                    ))
                })?;
            if mirror.0[axis] {
                return Err(error(format!("has {name} twice, got {value}")));
            }
            mirror.0[axis] = true;
        }
        Ok(mirror)
    }

    /// Reflects again. Twice along the same axis is like not reflecting.
    pub fn join(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] != other.0[axis]))
    }

    /// Tells whether nothing is reflected.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    fn axes(self) -> impl Iterator<Item = (&'static str, Axis)> {
        AXES.into_iter()
            .zip(self.0)
            .filter_map(|(axis, is_reflected)| is_reflected.then_some(axis))
    }
}

impl Serialize for Mirror {
    /// Writes the names of the axes, as in a request.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.axes().map(|(name, _)| name))
    }
}

/// Which part a copy takes its recipe from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyOf {
    /// The ID, so changing the name of the original does not matter.
    pub part: String,
    pub mirror: Mirror,
}

/// A recipe with everything built from it.
#[derive(Clone, Debug)]
pub struct Form {
    pub recipe: Arc<Value>,
    /// How the shape is reflected after building the recipe.
    pub mirror: Mirror,
    /// Tells meshes apart. Copies share it, also when they are reflected.
    pub mesh_id: u64,
    /// The mesh of the recipe, without reflecting it.
    pub mesh: Arc<Mesh>,
    /// The exact shape, already reflected.
    pub solid: Arc<Solid>,
    pub bounds: Bounds,
}

impl Form {
    pub fn new(recipe: Value, solid: Solid) -> Self {
        static NEXT_MESH: AtomicU64 = AtomicU64::new(1);
        Self {
            recipe: Arc::new(recipe),
            mirror: Mirror::default(),
            mesh_id: NEXT_MESH.fetch_add(1, Ordering::Relaxed),
            mesh: Arc::new(shaded_mesh(&solid)),
            bounds: solid.bounds(),
            solid: Arc::new(solid),
        }
    }

    /// Copies the form, reflected again. The mesh is the same one.
    pub fn reflected(&self, mirror: Mirror) -> Self {
        let solid = mirror.axes().fold(self.solid.clone(), |solid, (_, axis)| {
            Arc::new(reflect(&solid, axis))
        });
        Self {
            recipe: self.recipe.clone(),
            mirror: self.mirror.join(mirror),
            mesh_id: self.mesh_id,
            mesh: self.mesh.clone(),
            bounds: solid.bounds(),
            solid,
        }
    }
}
