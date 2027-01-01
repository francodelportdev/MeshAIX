use meshaix_scene::{Edit, Scene};
use serde_json::{Value, json};

/// Numbers that look random, the same ones in every run. This is xorshift.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).expect("a small number")
    }

    pub fn number(&mut self, min: f64, max: f64) -> f64 {
        let share = u32::try_from(self.roll(100_001)).expect("a small number");
        min + (max - min) * f64::from(share) / 100_000.0
    }

    fn part(&mut self, scene: &Scene) -> String {
        match scene.parts() {
            [] => "nothing".to_owned(),
            parts => parts[self.roll(parts.len())].alias.clone(),
        }
    }

    fn shape(&mut self) -> Value {
        let size = self.number(0.1, 1.0);
        match self.roll(3) {
            0 => json!({ "op": "box", "size": [size, 0.3, 0.2] }),
            1 => json!({ "op": "cylinder", "radius": size, "height": 0.4, "segments": 8 }),
            _ => json!({ "op": "box", "size": [-1, 1, 1] }),
        }
    }

    fn place(&mut self, scene: &Scene) -> Value {
        match self.roll(4) {
            0 => Value::Null,
            1 => json!({ "on": "ground" }),
            // Some of these are circles, which fail.
            _ => json!({ "on": self.part(scene) }),
        }
    }

    /// Makes a change for a model. Some of them are wrong on purpose.
    pub fn edit(&mut self, scene: &Scene, step: usize) -> (Edit, Value) {
        let part = self.part(scene);
        match self.roll(12) {
            0 => {
                let (shape, place) = (self.shape(), self.place(scene));
                let new = json!({ "name": format!("New {step}"), "shape": shape, "place": place });
                (Edit::SetParts, json!({ "parts": [new] }))
            }
            1 => {
                let copy =
                    json!({ "name": format!("Copy {step}"), "same_as": part, "mirror": "x" });
                (Edit::SetParts, json!({ "parts": [copy] }))
            }
            2 => {
                let change = json!({ "part_id": part, "shape": self.shape() });
                (Edit::SetParts, json!({ "parts": [change] }))
            }
            3 => {
                let change = json!({ "part_id": part, "place": self.place(scene) });
                (Edit::SetParts, json!({ "parts": [change] }))
            }
            4 => (Edit::DeletePart, json!({ "part_id": part })),
            5 => {
                let name = ["Wheel", "Rueda", "¿?", "Wheel!"][self.roll(4)];
                (Edit::RenamePart, json!({ "part_id": part, "name": name }))
            }
            6 => {
                let request = json!({ "part_id": part, "visible": self.roll(2) == 0 });
                (Edit::SetVisibility, request)
            }
            7 => (Edit::PlaceOnFloor, json!({ "part_id": part })),
            8 => (Edit::ResetPart, json!({ "part_id": part })),
            9 => {
                let request = json!({ "part_id": part, "metallic": self.number(-0.2, 1.0) });
                (Edit::SetMaterial, request)
            }
            10 => {
                let position = [self.number(-2.0, 2.0), self.number(-2.0, 2.0), 0.3];
                (
                    Edit::TransformPart,
                    json!({ "part_id": part, "position": position }),
                )
            }
            _ => {
                let rotation = [self.number(-180.0, 180.0), 0.0, self.number(-180.0, 180.0)];
                let scale = self.number(50.0, 200.0);
                let request = json!({ "part_id": part, "rotation": rotation, "scale": scale });
                (Edit::TransformPart, request)
            }
        }
    }
}
