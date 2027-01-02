use meshaix_geometry::Cancellation;
use serde::Deserialize;
use serde_json::Value;

use crate::alias::{alias_of, free_alias};
use crate::layout::{Groups, place_parts};
use crate::material::MATERIAL_FIELDS;
use crate::request::{ErrorCode, PartRequest, SceneError, read_part_request};
use crate::scene::{Adjustment, ChangedParts, Scene};
use crate::transform::move_to_floor;

/// A change of the open model. The user and the agent use the same ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edit {
    SetParts,
    TransformPart,
    SetMaterial,
    RenamePart,
    SetVisibility,
    DeletePart,
    /// Moves the whole group of a part up or down until it touches the floor.
    PlaceOnFloor,
    /// Removes what was moved, turned and scaled by hand.
    ResetPart,
}

impl Scene {
    /// Applies a change from its JSON request, or nothing if it fails.
    pub fn edit(&mut self, edit: Edit, json: &str) -> Result<ChangedParts, SceneError> {
        self.edit_unless(edit, json, &Cancellation::default())
    }

    /// Like `edit`, but another thread can cancel it.
    pub fn edit_unless(
        &mut self,
        edit: Edit,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        match edit {
            Edit::SetParts => self.set_parts_unless(json, cancellation),
            Edit::TransformPart => self.transform_part_unless(json, cancellation),
            Edit::SetMaterial => self.set_material(json, cancellation),
            Edit::RenamePart => self.rename_part(json, cancellation),
            Edit::SetVisibility => self.set_visibility(json, cancellation),
            Edit::DeletePart => {
                let index = self.find_requested(json)?;
                self.delete_part_at(index, cancellation)
            }
            Edit::PlaceOnFloor => self.place_on_floor(json, cancellation),
            Edit::ResetPart => self.reset_part(json, cancellation),
        }
    }

    fn set_material(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let request = read_part_request(
            json,
            &MATERIAL_FIELDS,
            r##"{ "part_id": "seat", "color": "#8a5a33", "metallic": 0, "roughness": 0.8 }"##,
        )?;
        if request.fields.len() == 1 {
            let problem = "needs \"color\", \"metallic\" or \"roughness\"";
            return Err(request.error(ErrorCode::InvalidRequest, problem));
        }
        let index = self.find_index(&request.part)?;
        let mut parts = self.parts().to_vec();
        parts[index].material = parts[index]
            .material
            .with(&request.fields)
            .map_err(|problem| request.error(ErrorCode::InvalidRequest, &problem))?;
        self.replace_parts(parts, &[index], Vec::new(), cancellation)
    }

    /// Changes the visible name and the alias. A number tells it apart if the alias is taken.
    fn rename_part(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let example = r#"{ "part_id": "seat", "name": "Old seat" }"#;
        let request = read_part_request(json, &["name"], example)?;
        let name = request
            .required("name", Value::as_str, "text")
            .map(str::trim)?;
        let index = self.find_index(&request.part)?;
        let alias = alias_of(name).map_err(|problem| {
            request.error(ErrorCode::InvalidName, &format!("name: {problem}"))
        })?;
        let mut parts = self.parts().to_vec();
        parts[index].alias = free_alias(alias, |alias| {
            let mut others = self.parts().iter().enumerate();
            others.any(|(other, part)| other != index && part.alias == alias)
        });
        name.clone_into(&mut parts[index].name);
        self.replace_parts(parts, &[index], Vec::new(), cancellation)
    }

    fn set_visibility(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let example = r#"{ "part_id": "seat", "visible": false }"#;
        let request = read_part_request(json, &["visible"], example)?;
        let is_visible = request.required("visible", Value::as_bool, "true or false")?;
        let index = self.find_index(&request.part)?;
        let mut parts = self.parts().to_vec();
        parts[index].is_visible = is_visible;
        self.replace_parts(parts, &[index], Vec::new(), cancellation)
    }

    fn place_on_floor(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let index = self.find_requested(json)?;
        let mut parts = self.parts().to_vec();
        move_to_floor(&mut parts, &Groups::of(self.parts()), index);
        self.replace_parts(parts, &[index], Vec::new(), cancellation)
    }

    fn reset_part(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let index = self.find_requested(json)?;
        let mut parts = self.parts().to_vec();
        parts[index].adjustment = Adjustment::default();
        place_parts(&mut parts, &Groups::of(self.parts()));
        self.replace_parts(parts, &[index], Vec::new(), cancellation)
    }

    /// Finds the part of a request that has nothing else.
    fn find_requested(&self, json: &str) -> Result<usize, SceneError> {
        let PartRequest { part, .. } = read_part_request(json, &[], r#"{ "part_id": "seat" }"#)?;
        self.find_index(&part)
    }
}
