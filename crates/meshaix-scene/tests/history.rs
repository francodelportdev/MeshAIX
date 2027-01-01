mod dice;

use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use dice::Dice;
use meshaix_scene::{
    Edit, ErrorCode, Material, OpenRequest, Part, PartSummary, Response, Scene, SceneError,
    SceneQueue, Work,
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
            .open(request, self.queue.checkpoint(), move |result| {
                reply.send(result).expect("reply")
            });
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

    fn start_work(&self) -> Work {
        let (reply, started) = channel();
        let work = self
            .queue
            .start_work(move |scene| reply.send(scene).expect("reply"))
            .expect("nobody else is working");
        started.recv_timeout(PATIENCE).expect("the start");
        work
    }

    fn work(&mut self, work: &Work, edit: Edit, request: &Value) -> Result<(), SceneError> {
        let (reply, outcome) = channel();
        work.edit(edit, request.to_string(), move |result| {
            reply.send(result).expect("reply");
        });
        let response = outcome.recv_timeout(PATIENCE).expect("an answer")?;
        self.show(response);
        Ok(())
    }

    fn finish(&mut self, work: Work) {
        let (reply, outcome) = channel();
        work.finish(move |result| reply.send(result).expect("reply"));
        let outcome = outcome.recv_timeout(PATIENCE).expect("an answer");
        self.show(outcome.expect("the end"));
    }

    fn cancel(&mut self, work: Work) {
        let (reply, outcome) = channel();
        work.cancel(move |result| reply.send(result).expect("reply"));
        let outcome = outcome.recv_timeout(PATIENCE).expect("an answer");
        self.show(outcome.expect("the end"));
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

/// Changes a shape, a material and the list of parts, as the agent does.
fn change_a_lot(session: &mut Session, work: &Work) {
    let lower = json!({ "parts": [
        { "part_id": "body", "shape": { "op": "box", "size": [0.8, 0.5, 0.2] } },
        { "name": "Knob", "shape": { "op": "sphere", "radius": 0.05 }, "place": { "on": "lid" } }
    ] });
    let red = json!({ "part_id": "knob", "color": "#ff0000" });
    let steps = [
        (Edit::SetParts, lower),
        (Edit::SetMaterial, red),
        (Edit::DeletePart, json!({ "part_id": "hasp" })),
    ];
    for (edit, request) in steps {
        session.work(work, edit, &request).expect("a change");
    }
    let wrong = json!({ "part_id": "nothing" });
    session
        .work(work, Edit::DeletePart, &wrong)
        .expect_err("a part that does not exist");
}

/// Leaves a step to undo and another one to redo, and gives the models at both sides.
fn leave_steps(session: &mut Session) -> [Scene; 2] {
    let first = session.queue.scene();
    for part in ["lid", "body"] {
        let hide = json!({ "part_id": part, "visible": false });
        session.edit(Edit::SetVisibility, &hide).expect("hide");
    }
    let last = session.queue.scene();
    session.undo();
    [first, last]
}

#[test]
fn all_the_work_of_the_agent_is_one_step() {
    let mut session = Session::open(CHEST);
    let before = session.queue.scene();
    let work = session.start_work();
    change_a_lot(&mut session, &work);
    assert!(!session.can_undo, "the step is added at the end");
    let after = work.scene();
    session.finish(work);
    assert_exact(&session.queue.scene(), &after, "finish");
    assert!(session.can_undo && !session.can_redo);

    session.undo();
    assert_exact(&session.queue.scene(), &before, "undo");
    assert!(!session.can_undo);
    session.redo();
    assert_exact(&session.queue.scene(), &after, "redo");
}

#[test]
fn cancelling_the_work_leaves_everything_as_it_was() {
    let mut session = Session::open(CHEST);
    let [first, last] = leave_steps(&mut session);
    let before = session.queue.scene();
    let work = session.start_work();
    change_a_lot(&mut session, &work);
    session.cancel(work);
    assert_exact(&session.queue.scene(), &before, "cancel");
    assert!(session.can_undo && session.can_redo);

    session.redo();
    assert_exact(&session.queue.scene(), &last, "redo");
    session.undo();
    session.undo();
    assert_exact(&session.queue.scene(), &first, "undo");
}

#[test]
fn cancelling_stops_the_change_that_is_running() {
    let mut session = Session::open(CHEST);
    let before = session.queue.scene();
    let endless: Value =
        serde_json::from_str(include_str!("../../../examples/too-slow.json")).expect("recipe");
    let request = json!({ "parts": [{ "part_id": "lid", "shape": endless }] }).to_string();
    let hide = json!({ "part_id": "lid", "visible": false }).to_string();
    let work = session.start_work();
    let (reply, outcomes) = channel();
    for (edit, request) in [(Edit::SetParts, request), (Edit::SetVisibility, hide)] {
        let reply = reply.clone();
        work.edit(edit, request, move |result| {
            reply.send(result).expect("reply")
        });
    }
    std::thread::sleep(Duration::from_millis(200));

    let start = Instant::now();
    session.cancel(work);
    // It would take 5 s to reach the time limit.
    assert!(start.elapsed() < Duration::from_secs(2));
    for _ in 0..2 {
        let outcome = outcomes.recv_timeout(PATIENCE).expect("an answer");
        assert_eq!(outcome.expect_err("cancelled").code, ErrorCode::Cancelled);
    }
    assert_exact(&session.queue.scene(), &before, "cancel");
    assert!(!session.can_undo && !session.can_redo);
}

#[test]
fn work_that_changes_nothing_adds_no_step() {
    let mut session = Session::open(CHEST);
    leave_steps(&mut session);
    let before = session.queue.scene();
    let work = session.start_work();
    session.finish(work);
    assert!(session.can_redo);

    // The same recipe again makes another mesh, and the exact one comes back.
    let recipe = |height: f64| {
        let shape = json!({ "op": "box", "size": [0.8, 0.5, height] });
        json!({ "parts": [{ "part_id": "body", "shape": shape }] })
    };
    let original =
        json!({ "parts": [{ "part_id": "body", "shape": *session.find("body").recipe }] });
    let work = session.start_work();
    for request in [recipe(0.1), original] {
        session
            .work(&work, Edit::SetParts, &request)
            .expect("a change");
    }
    session.finish(work);
    assert_exact(&session.queue.scene(), &before, "the same model");
    assert!(session.can_redo);
}

#[test]
fn only_the_agent_changes_the_model_while_it_works() {
    let mut session = Session::open(CHEST);
    leave_steps(&mut session);
    let work = session.start_work();
    let before = session.queue.scene();

    let (reply, outcomes) = channel();
    let answer = || {
        let reply = reply.clone();
        move |result: Result<Response, SceneError>| reply.send(result).expect("reply")
    };
    let hide = json!({ "part_id": "lid", "visible": false });
    let queue = &session.queue;
    queue.edit(Edit::SetVisibility, hide.to_string(), answer());
    queue.undo(answer());
    queue.redo(answer());
    queue.open(OpenRequest::default(), queue.checkpoint(), answer());
    for _ in 0..4 {
        let outcome = outcomes.recv_timeout(PATIENCE).expect("an answer");
        let error = outcome.expect_err("the agent is working");
        assert_eq!(error.code, ErrorCode::AgentWorking);
    }
    let second = queue.start_work(|_| panic!("it must not start"));
    let error = second.err().expect("the agent is working");
    assert_eq!(error.code, ErrorCode::AgentWorking);
    assert_exact(&queue.scene(), &before, "refused");

    session.finish(work);
    session.redo();
    session.edit(Edit::SetVisibility, &hide).expect("hide");
}

#[test]
fn work_starts_after_the_changes_that_were_waiting() {
    let mut session = Session::open(CHEST);
    let (release, wait) = channel::<()>();
    session
        .queue
        .after_pending(move || wait.recv().expect("release"));
    let hide = json!({ "part_id": "lid", "visible": false }).to_string();
    let (tell, hidden) = channel();
    session
        .queue
        .edit(Edit::SetVisibility, hide, move |result| {
            tell.send(result).expect("reply");
        });
    let (reply, started) = channel();
    let work = session
        .queue
        .start_work(move |scene| reply.send(scene).expect("reply"))
        .expect("nobody else is working");
    release.send(()).expect("release");
    let start = started.recv_timeout(PATIENCE).expect("the start");
    assert!(!start.find("lid").expect("the lid").is_visible);
    let hidden = hidden.recv_timeout(PATIENCE).expect("an answer");
    session.show(hidden.expect("hide"));

    session.cancel(work);
    assert_exact(&session.queue.scene(), &start, "cancel");
    assert!(session.can_undo, "the change of the user is its own step");
}

#[test]
fn work_that_is_dropped_keeps_its_changes_in_one_step() {
    let mut session = Session::open(CHEST);
    let before = session.queue.scene();
    let work = session.start_work();
    change_a_lot(&mut session, &work);
    drop(work);
    session.undo();
    assert_exact(&session.queue.scene(), &before, "undo");
}

#[test]
fn work_ends_only_once() {
    let mut session = Session::open(CHEST);
    let count = |session: &Session| json!(session.queue.checkpoint()).as_u64().expect("a count");
    let before = count(&session);
    for cancels in [false, true] {
        let work = session.start_work();
        if cancels {
            session.cancel(work);
        } else {
            session.finish(work);
        }
    }
    // A second end could unblock the model during the next work.
    assert_eq!(count(&session) - before, 4);
}
