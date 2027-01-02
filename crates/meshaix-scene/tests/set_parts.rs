use std::sync::Arc;

use meshaix_scene::{Part, Scene};

const TABLE: &str = include_str!("../../../examples/table.json");
const THICKER_TABLETOP: &str =
    include_str!("../../../examples/changes/table/thicker-tabletop.json");
const BROKEN_LEG: &str = include_str!("../../../examples/changes/table/broken-leg.json");
const BOX: &str = r#"{ "op": "box", "size": [1, 1, 1] }"#;

fn table() -> Scene {
    let mut scene = Scene::default();
    scene.set_parts(TABLE).expect("table");
    scene
}

fn create(names: &[&str]) -> String {
    let parts: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{ "name": {name:?}, "shape": {BOX} }}"#))
        .collect();
    format!(r#"{{ "parts": [{}] }}"#, parts.join(", "))
}

fn change(reference: &str, shape: &str) -> String {
    format!(r#"{{ "parts": [{{ "part_id": "{reference}", "shape": {shape} }}] }}"#)
}

fn error(scene: &mut Scene, request: &str) -> String {
    scene
        .set_parts(request)
        .expect_err("it should fail")
        .to_string()
}

fn is_same(before: &Part, after: &Part) -> bool {
    before.id == after.id
        && before.name == after.name
        && before.alias == after.alias
        && before.recipe == after.recipe
        && Arc::ptr_eq(&before.mesh, &after.mesh)
}

fn assert_unchanged(before: &Scene, after: &Scene) {
    assert_eq!(before.parts().len(), after.parts().len());
    let mut pairs = before.parts().iter().zip(after.parts());
    assert!(pairs.all(|(before, after)| is_same(before, after)));
}

#[test]
fn creates_a_table_with_separate_parts() {
    let mut scene = Scene::default();
    let response = scene.set_parts(TABLE).expect("table");
    let aliases: Vec<&str> = response.parts.iter().map(|part| &*part.alias).collect();
    assert_eq!(aliases, ["tabletop", "leg-1", "leg-2", "leg-3", "leg-4"]);
    assert_eq!(scene.parts()[1].name, "Leg 1");
    for part in &response.parts {
        let digits = part.part_id.strip_prefix("part_").expect("prefix");
        assert_eq!(digits.len(), 8);
        let found = scene.find(&part.part_id).expect("ID");
        assert_eq!(found.id, scene.find(&part.alias).expect("alias").id);
    }
}

#[test]
fn changes_only_the_part_it_receives() {
    let before = table();
    let mut after = before.clone();
    let response = after.set_parts(THICKER_TABLETOP).expect("change");

    assert_eq!(response.parts.len(), 1);
    assert_eq!(response.parts[0].part_id, before.parts()[0].id);
    assert_eq!(after.parts()[0].id, before.parts()[0].id);
    assert_eq!(after.parts()[0].name, "Tabletop");
    assert!(!is_same(&before.parts()[0], &after.parts()[0]));
    assert_eq!(after.parts().len(), 5);
    let mut legs = before.parts()[1..].iter().zip(&after.parts()[1..]);
    assert!(legs.all(|(before, after)| is_same(before, after)));
}

#[test]
fn accepts_the_id_or_the_alias() {
    let mut scene = table();
    let id = scene.parts()[2].id.clone();
    for reference in [id.as_str(), "leg-2"] {
        let response = scene.set_parts(&change(reference, BOX)).expect("change");
        assert_eq!(response.parts[0].part_id, id);
    }
}

#[test]
fn applies_nothing_when_one_part_fails() {
    let before = table();
    let mut after = before.clone();
    assert_eq!(
        error(&mut after, BROKEN_LEG),
        "parts[1] \"leg-2\": shape.size[2]: must be a number from 0.0001 to 10000 m, got -0.7. \
         Example: { \"op\": \"box\", \"size\": [0.8, 0.5, 0.4] }. Nothing was changed"
    );
    assert_unchanged(&before, &after);

    // This one is only found while building, after the other part is ready.
    let empty_cut = format!(
        r#"{{ "parts": [
            {{ "part_id": "tabletop", "shape": {BOX} }},
            {{ "name": "Hole", "shape": {{ "op": "subtract", "from": {BOX}, "tools": [{BOX}] }} }}
        ] }}"#
    );
    let message = error(&mut after, &empty_cut);
    assert!(
        message.starts_with("parts[1] \"Hole\": shape.tools: these shapes remove everything"),
        "{message}"
    );
    assert_unchanged(&before, &after);
}

#[test]
fn explains_a_limit_of_a_part() {
    let row = format!(
        r#"{{ "op": "linear_array", "count": 256, "step": [2, 0, 0], "shape":
            {{ "op": "union", "shapes": [{BOX}, {BOX}] }} }}"#
    );
    let request = format!(r#"{{ "parts": [{{ "name": "Fence", "shape": {row} }}] }}"#);
    let message = error(&mut Scene::default(), &request);
    assert!(
        message.starts_with("parts[0] \"Fence\": shape: the part has 512 shapes"),
        "{message}"
    );

    let deep = (0..200).fold(BOX.to_owned(), |shape, _| {
        format!(r#"{{ "op": "mirror", "axis": "x", "shape": {shape} }}"#)
    });
    let message = error(&mut Scene::default(), &change("chest", &deep));
    assert!(
        message.starts_with("the part has more than 60 levels"),
        "{message}"
    );
}

#[test]
fn keeps_the_name_and_makes_the_alias() {
    let mut scene = Scene::default();
    let names = ["Cañón", "  Pata Trasera ", "MANGO", "Меч"];
    scene.set_parts(&create(&names)).expect("parts");
    let parts: Vec<_> = scene
        .parts()
        .iter()
        .map(|part| (&*part.name, &*part.alias))
        .collect();
    assert_eq!(
        parts,
        [
            ("Cañón", "canon"),
            ("Pata Trasera", "pata-trasera"),
            ("MANGO", "mango"),
            ("Меч", "меч"),
        ]
    );
}

#[test]
fn rejects_a_name_that_is_taken() {
    let mut scene = Scene::default();
    scene.set_parts(&create(&["Cañón"])).expect("part");
    let before = scene.clone();
    let id = &before.parts()[0].id;
    for name in ["Cañón", "canon", "CANON", " cañon "] {
        let message = error(&mut scene, &create(&["Rueda", name]));
        assert_eq!(
            message,
            format!(
                "parts[1] {name:?}: name: the alias \"canon\" is already used by {id}. \
                 Use \"part_id\": \"{id}\" to change that part, or another name to create one. \
                 Nothing was changed"
            )
        );
        assert_unchanged(&before, &scene);
    }
}

#[test]
fn rejects_repeated_parts_in_one_request() {
    let mut scene = Scene::default();
    assert_eq!(
        error(&mut scene, &create(&["Pata 1", "Tapa", "PATA-1"])),
        "parts[2] \"PATA-1\": name: parts[0] already uses the alias \"pata-1\". \
         Use another name. Nothing was changed"
    );
    assert!(scene.parts().is_empty());

    let mut scene = table();
    let id = scene.parts()[0].id.clone();
    let twice = format!(
        r#"{{ "parts": [{{ "part_id": "tabletop", "shape": {BOX} }}, {{ "part_id": "{id}", "shape": {BOX} }}] }}"#
    );
    assert!(error(&mut scene, &twice).contains("parts[0] already changes this part"));
}

#[test]
fn rejects_empty_and_reserved_names() {
    let cases = [
        ("", "must have at least one letter or number, got \"\""),
        (
            "   ",
            "must have at least one letter or number, got \"   \"",
        ),
        ("¡!", "must have at least one letter or number, got \"¡!\""),
        ("Ground", "gives the alias \"ground\", which is the floor"),
    ];
    for (name, problem) in cases {
        let message = error(&mut Scene::default(), &create(&[name]));
        assert!(message.contains(problem), "{message}");
    }
}

#[test]
fn explains_what_is_wrong_with_a_request() {
    let cases = [
        ("{", "not valid JSON"),
        ("[]", "the request must be an object with \"parts\""),
        (
            r#"{ "parts": [] }"#,
            "parts: must be a list with one part or more",
        ),
        (
            r#"{ "parts": [], "x": 1 }"#,
            "x: unknown field, use only: parts",
        ),
        (
            r#"{ "parts": [3] }"#,
            "parts[0]: a part must be an object, got 3",
        ),
        (r#"{ "parts": [{}] }"#, "parts[0]: needs \"name\""),
        (
            r#"{ "parts": [{ "name": 5 }] }"#,
            "parts[0]: name: must be text, got 5",
        ),
        (
            r#"{ "parts": [{ "name": "A", "part_id": "b" }] }"#,
            "parts[0]: has both",
        ),
        (
            r#"{ "parts": [{ "name": "A" }] }"#,
            "parts[0] \"A\": shape: missing field",
        ),
        (
            r#"{ "parts": [{ "name": "A", "colour": 1 }] }"#,
            "parts[0] \"A\": colour: unknown field, use only: part_id, name, shape, same_as, mirror, place, material",
        ),
        (
            r#"{ "parts": [{ "name": "A", "shape": 1 }] }"#,
            "parts[0] \"A\": shape: a shape must be an object, got 1",
        ),
    ];
    for (request, problem) in cases {
        let message = error(&mut table(), request);
        assert!(message.starts_with(problem), "{message}");
    }
}

#[test]
fn creates_and_paints_in_one_step() {
    let mut scene = Scene::default();
    let parts = format!(
        r##"{{ "parts": [
            {{ "name": "A", "shape": {BOX}, "material": {{ "color": "#8A5A33", "roughness": 0.8 }} }},
            {{ "name": "B", "same_as": "a" }}
        ] }}"##
    );
    scene.set_parts(&parts).expect("parts");
    let materials = |scene: &Scene| -> Vec<(String, f64, f64)> {
        let values = scene.parts().iter().map(|part| part.material.clone());
        values
            .map(|value| (value.color, value.metallic, value.roughness))
            .collect()
    };
    let gray = ("#cccccc".to_owned(), 0.0, 0.5);
    assert_eq!(
        materials(&scene),
        [("#8a5a33".to_owned(), 0.0, 0.8), gray.clone()]
    );

    let mesh = scene.parts()[0].mesh.clone();
    let repaint = r#"{ "parts": [{ "part_id": "a", "material": { "metallic": 1 } }] }"#;
    let changed = scene.set_parts(repaint).expect("another material");
    assert_eq!(changed.parts.len(), 1);
    assert_eq!(
        materials(&scene),
        [("#8a5a33".to_owned(), 1.0, 0.8), gray.clone()]
    );
    assert!(Arc::ptr_eq(&mesh, &scene.parts()[0].mesh));

    scene.set_parts(&change("a", BOX)).expect("the same recipe");
    assert_eq!(materials(&scene)[0].1, 1.0);
}

#[test]
fn a_wrong_material_changes_nothing() {
    let cases = [
        ("3", "material: must be an object such as"),
        ("{}", "material: must be an object such as"),
        (
            r#"{ "colour": "red" }"#,
            "material.colour: unknown field, use only: color, metallic, roughness",
        ),
        (r#"{ "color": "red" }"#, "material.color: must be a color"),
        (r#"{ "roughness": 2 }"#, "material.roughness: "),
    ];
    for (material, problem) in cases {
        let mut scene = table();
        let before = scene.clone();
        let request = format!(
            r#"{{ "parts": [
                {{ "name": "New", "shape": {BOX} }},
                {{ "part_id": "leg-1", "material": {material} }}
            ] }}"#
        );
        let message = error(&mut scene, &request);
        let start = format!("parts[1] \"leg-1\": {problem}");
        assert!(message.starts_with(&start), "{message}");
        assert_unchanged(&before, &scene);
    }
}

#[test]
fn finds_a_part_by_its_name_as_it_was_written() {
    let mut scene = Scene::default();
    let parts = format!(
        r#"{{ "parts": [
            {{ "name": "Empuñadura", "shape": {BOX}, "place": {{ "on": "Ground" }} }},
            {{ "name": "Anillo de acero", "same_as": "EMPUÑADURA", "place": {{ "on": "empuñadura" }} }}
        ] }}"#
    );
    scene.set_parts(&parts).expect("parts");
    let changed = scene.set_parts(&change("Anillo de acero", BOX));
    assert_eq!(changed.expect("change").parts[0].alias, "anillo-de-acero");
    let moved = scene.transform_part(r#"{ "part_id": "Empuñadura", "position": [1, 0, 0] }"#);
    assert!(moved.is_ok());
    assert!(scene.find("empun\u{303}adura").is_some());
}

#[test]
fn an_id_never_means_another_part() {
    let mut scene = Scene::default();
    let names = create(&["Part 4AKJGK27", "Cañón"]);
    scene.set_parts(&names).expect("parts");
    assert!(scene.find("part_4AKJGK27").is_none());
    assert!(scene.find("").is_none() && scene.find("¡!").is_none());
}

#[test]
fn explains_an_unknown_part() {
    let message = error(&mut table(), &change("lid", BOX));
    assert!(message.starts_with("parts[0] \"lid\": part_id: there is no part \"lid\"."));
    assert!(message.contains("tabletop, leg-1, leg-2, leg-3, leg-4"));
    let message = error(&mut Scene::default(), &change("lid", BOX));
    assert!(message.contains("there are no parts yet. To create a part, use \"name\""));
}
