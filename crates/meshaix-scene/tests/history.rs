use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::Duration;

use meshaix_scene::{
    Edit, ErrorCode, Material, OpenRequest, Part, PartSummary, Response, Scene, SceneError,
    SceneQueue,
};
use serde_json::{Value, json};

const CHEST: &str = include_str!("../../../examples/treasure-chest.json");
const TABLE: &str = include_str!("../../../examples/table.json");
const PATIENCE: Duration = Duration::from_secs(60);
const MAX_STEPS: usize = 100;

/// The queue with a screen that only knows what the answers say, as the viewer.
struct Session {
    queue: SceneQueue,
    screen: Vec<PartSummary>,
    can_undo: bool,
    can_redo: bool,
}

impl Session {
    fn open(parts: &str) -> Self {
        let mut session = Self {
            queue: SceneQueue::start().expect("queue"),
            screen: Vec::new(),
            can_undo: false,
            can_redo: false,
        };
        session.reopen(parts);
        session
    }

    fn reopen(&mut self, parts: &str) {
        let (reply, outcome) = channel();
        let request = OpenRequest {
            parts: parts.to_owned(),
            ..Default::default()
        };
        self.queue
            .open(request, move |result| reply.send(result).expect("reply"));
        let outcome = outcome.recv_timeout(PATIENCE).expect("an answer");
        self.screen.clear();
        self.show(outcome.expect("a model"));
    }

    fn edit(&mut self, edit: Edit, request: &Value) -> Result<(), SceneError> {
        let (reply, outcome) = channel();
        self.queue.edit(edit, request.to_string(), move |result| {
            reply.send(result).expect("reply");
        });
        let response = outcome.recv_timeout(PATIENCE).expect("an answer")?;
        self.show(response);
        Ok(())
    }

    fn undo(&mut self) {
        let (reply, outcome) = channel();
        self.queue
            .undo(move |result| reply.send(result).expect("reply"));
        let outcome = outcome.recv_timeout(PATIENCE).expect("an answer");
        self.show(outcome.expect("undo"));
    }

    fn redo(&mut self) {
        let (reply, outcome) = channel();
        self.queue
            .redo(move |result| reply.send(result).expect("reply"));
        let outcome = outcome.recv_timeout(PATIENCE).expect("an answer");
        self.show(outcome.expect("redo"));
    }

    fn show(&mut self, response: Response) {
        self.can_undo = response.can_undo;
        self.can_redo = response.can_redo;
        let mut known: HashMap<String, PartSummary> = self
            .screen
            .drain(..)
            .chain(response.changed.parts)
            .map(|part| (part.part_id.clone(), part))
            .collect();
        self.screen = response
            .changed
            .order
            .iter()
            .map(|id| known.remove(id).expect("a part that was never sent"))
            .collect();
        self.check_screen();
    }

    fn check_screen(&self) {
        let scene = self.queue.scene();
        assert_eq!(self.screen.len(), scene.parts().len());
        for (shown, part) in self.screen.iter().zip(scene.parts()) {
            assert_eq!(shown.part_id, part.id);
            assert_eq!(shown.name, part.name);
            assert_eq!(shown.alias, part.alias);
            assert_eq!(shown.material, part.material);
            assert_eq!(shown.is_visible, part.is_visible);
            assert_eq!(shown.mirror, part.mirror);
            assert_eq!(shown.pose, part.frame.pose());
            assert_eq!(shown.mesh_id, part.mesh_id);
            assert!(scene.find_mesh(shown.mesh_id).is_some());
        }
    }

    fn find(&self, alias: &str) -> Part {
        self.queue.scene().find(alias).expect(alias).clone()
    }
}

/// Fails unless both models have the same parts, bit by bit.
fn assert_exact(actual: &Scene, expected: &Scene, what: &str) {
    let ids = |scene: &Scene| -> Vec<String> {
        scene.parts().iter().map(|part| part.id.clone()).collect()
    };
    assert_eq!(ids(actual), ids(expected), "{what}");
    for (part, other) in actual.parts().iter().zip(expected.parts()) {
        let what = format!("{what}, {}", other.alias);
        assert_eq!(part.name, other.name, "{what}");
        assert_eq!(part.alias, other.alias, "{what}");
        assert_eq!(part.recipe, other.recipe, "{what}");
        assert_eq!(part.same_as, other.same_as, "{what}");
        assert_eq!(part.mirror, other.mirror, "{what}");
        assert_eq!(part.mesh_id, other.mesh_id, "{what}");
        assert_eq!(part.solid.positions, other.solid.positions, "{what}");
        assert_eq!(part.place, other.place, "{what}");
        assert_eq!(part.adjustment, other.adjustment, "{what}");
        assert_eq!(part.frame, other.frame, "{what}");
        assert_eq!(part.material, other.material, "{what}");
        assert_eq!(part.is_visible, other.is_visible, "{what}");
    }
}

#[test]
fn undoing_a_deletion_brings_the_part_back_to_its_group() {
    let mut session = Session::open(TABLE);
    let red = json!({ "part_id": "tabletop", "color": "#AA2200", "roughness": 0.9 });
    session.edit(Edit::SetMaterial, &red).expect("material");
    let before = session.queue.scene();
    let id = session.find("tabletop").id;

    session
        .edit(Edit::DeletePart, &json!({ "part_id": "tabletop" }))
        .expect("delete");
    assert!(session.queue.scene().find("tabletop").is_none());
    assert_eq!(session.find("leg-1").place, None);

    session.undo();
    assert_exact(&session.queue.scene(), &before, "undo");
    assert_eq!(session.find("tabletop").id, id);
    assert_eq!(session.find("tabletop").material.color, "#aa2200");

    let leg = session.find("leg-1").frame.position;
    let moved = json!({ "part_id": "tabletop", "position": [3, 0, 1] });
    let top = session.find("tabletop").frame.position;
    session.edit(Edit::TransformPart, &moved).expect("move");
    let distance = session.find("leg-1").frame.position[0] - leg[0];
    assert!(
        (distance - (3.0 - top[0])).abs() < 1e-9,
        "the legs follow it again"
    );
}

#[test]
fn requests_that_leave_the_model_as_it_was_add_no_step() {
    let mut session = Session::open(CHEST);
    let recipe = session.find("lid").recipe.as_ref().clone();
    let place = json!({ "on": "body" });
    let position = session.find("lid").frame.pose().position;
    let nothing = [
        (
            Edit::SetParts,
            json!({ "parts": [{ "part_id": "lid", "shape": recipe }] }),
        ),
        (
            Edit::TransformPart,
            json!({ "part_id": "lid", "position": position, "scale": 100 }),
        ),
        (
            Edit::SetMaterial,
            json!({ "part_id": "lid", "color": "#CCCCCC" }),
        ),
        (
            Edit::RenamePart,
            json!({ "part_id": "lid", "name": " Lid " }),
        ),
        (
            Edit::SetVisibility,
            json!({ "part_id": "lid", "visible": true }),
        ),
        (Edit::PlaceOnFloor, json!({ "part_id": "lid" })),
        (Edit::ResetPart, json!({ "part_id": "lid" })),
    ];
    let before = session.queue.scene();
    for (edit, request) in &nothing {
        session.edit(*edit, request).expect("nothing to change");
        assert!(!session.can_undo, "{edit:?}");
        assert_exact(&session.queue.scene(), &before, "nothing");
    }
    let wrong =
        json!({ "parts": [{ "part_id": "lid", "shape": { "op": "box" }, "place": place }] });
    assert!(session.edit(Edit::SetParts, &wrong).is_err());
    assert!(!session.can_undo);

    // A request without effect does not lose what was undone either.
    let hide = json!({ "part_id": "lid", "visible": false });
    session.edit(Edit::SetVisibility, &hide).expect("hide");
    session.undo();
    session.edit(nothing[2].0, &nothing[2].1).expect("nothing");
    session.edit(Edit::SetParts, &wrong).expect_err("wrong");
    session.redo();
    assert!(!session.find("lid").is_visible);
}

#[test]
fn a_cancelled_request_adds_no_step() {
    let session = Session::open(CHEST);
    let before = session.queue.scene();
    let endless: Value =
        serde_json::from_str(include_str!("../../../examples/too-slow.json")).expect("recipe");
    let request = json!({ "parts": [{ "part_id": "lid", "shape": endless }] }).to_string();
    let (reply, outcomes) = channel();
    let waiting = reply.clone();
    session.queue.edit(Edit::SetParts, request, move |result| {
        reply.send(result).expect("reply")
    });
    session
        .queue
        .undo(move |result| waiting.send(result).expect("reply"));
    std::thread::sleep(Duration::from_millis(200));
    session.queue.cancel();
    for _ in 0..2 {
        let outcome = outcomes.recv_timeout(PATIENCE).expect("an answer");
        assert_eq!(outcome.expect_err("cancelled").code, ErrorCode::Cancelled);
    }
    let (reply, outcome) = channel();
    session
        .queue
        .undo(move |result| reply.send(result).expect("reply"));
    let response = outcome.recv_timeout(PATIENCE).expect("an answer");
    let response = response.expect("undo");
    assert!(response.changed.parts.is_empty() && !response.can_redo);
    assert_exact(&session.queue.scene(), &before, "cancelled");
}

#[test]
fn opening_another_model_empties_the_history() {
    let mut session = Session::open(TABLE);
    let hide = json!({ "part_id": "tabletop", "visible": false });
    session.edit(Edit::SetVisibility, &hide).expect("hide");
    session.undo();
    session.edit(Edit::SetVisibility, &hide).expect("hide");
    assert!(session.can_undo);
    session.reopen(CHEST);
    assert!(!session.can_undo && !session.can_redo);
    let chest = session.queue.scene();
    session.undo();
    session.redo();
    assert_exact(&session.queue.scene(), &chest, "no history");
}

/// Numbers that look random, the same ones in every run. This is xorshift.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).expect("a small number")
    }

    fn number(&mut self, min: f64, max: f64) -> f64 {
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

    fn edit(&mut self, scene: &Scene, step: usize) -> (Edit, Value) {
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

/// Sends random changes, some of them wrong, until there are `steps` to undo.
///
/// Returns the model at the start and after each step.
fn change_at_random(session: &mut Session, dice: &mut Dice, steps: usize) -> Vec<Scene> {
    let mut models = vec![session.queue.scene()];
    let mut sent = 0;
    while models.len() <= steps {
        sent += 1;
        assert!(sent < steps * 10, "too few changes had an effect");
        // Going back and changing something else must leave no trace.
        if dice.roll(8) == 0 && models.len() > 1 {
            session.undo();
            models.pop();
            assert!(session.can_redo);
            assert_exact(
                &session.queue.scene(),
                &models[models.len() - 1],
                "on the way",
            );
            continue;
        }
        let last = &models[models.len() - 1];
        let (edit, request) = dice.edit(last, sent);
        let result = session.edit(edit, &request);
        let scene = session.queue.scene();
        if result.is_err() || scene.is_like(last) {
            assert_exact(&scene, last, "without effect");
        } else {
            models.push(scene);
        }
    }
    models
}

#[test]
fn random_changes_can_all_be_undone_and_redone() {
    for (seed, model) in [(1, TABLE), (2, CHEST), (3, TABLE), (4, CHEST)] {
        let mut session = Session::open(model);
        let models = change_at_random(&mut session, &mut Dice(seed), MAX_STEPS);
        for (step, model) in models.iter().enumerate().rev().skip(1) {
            assert!(session.can_undo);
            session.undo();
            assert_exact(
                &session.queue.scene(),
                model,
                &format!("{seed}: undo {step}"),
            );
        }
        assert!(!session.can_undo);
        for (step, model) in models.iter().enumerate().skip(1) {
            assert!(session.can_redo);
            session.redo();
            assert_exact(
                &session.queue.scene(),
                model,
                &format!("{seed}: redo {step}"),
            );
        }
        assert!(!session.can_redo);
    }
}

#[test]
fn keeps_only_the_last_steps() {
    let mut session = Session::open(TABLE);
    let mut models = vec![session.queue.scene()];
    for step in 0..MAX_STEPS + 20 {
        let share = f64::from(u8::try_from(step).expect("a small number")) / 200.0;
        let request = json!({ "part_id": "tabletop", "metallic": share + 0.1 });
        session.edit(Edit::SetMaterial, &request).expect("material");
        models.push(session.queue.scene());
    }
    let mut undone = 0;
    while session.can_undo {
        session.undo();
        undone += 1;
    }
    assert_eq!(undone, MAX_STEPS);
    assert_exact(&session.queue.scene(), &models[20], "the oldest step");
}

#[test]
fn a_new_part_is_light_gray_satin() {
    let session = Session::open(TABLE);
    let expected = Material {
        color: "#cccccc".to_owned(),
        metallic: 0.0,
        roughness: 0.5,
    };
    assert_eq!(session.find("tabletop").material, expected);
}
