use std::collections::HashSet;

use meshaix_geometry::{Solid, encode_maix};
use meshaix_scene::{Base, ChangedParts, Scene, WarningKind};
use serde_json::{Value, json};

const CHEST: &str = include_str!("../../../examples/treasure-chest.json");
const TABLE: &str = include_str!("../../../examples/tavern-table.json");
const SWORD: &str = include_str!("../../../examples/sword.json");
const TALLER_BODY: &str = include_str!("../../../examples/changes/treasure-chest/taller-body.json");
const WIDER_TABLETOP: &str =
    include_str!("../../../examples/changes/tavern-table/wider-tabletop.json");
const TOLERANCE: f64 = 1e-9;

fn open(request: &str) -> (Scene, ChangedParts) {
    let mut scene = Scene::default();
    let changed = scene.set_parts(request).expect("parts");
    (scene, changed)
}

fn transform(scene: &mut Scene, request: &Value) -> ChangedParts {
    scene
        .transform_part(&request.to_string())
        .expect("transform")
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < TOLERANCE,
        "{actual}, {expected}"
    );
}

/// Every edge must be shared by two triangles in opposite directions.
fn is_closed(solid: &Solid) -> bool {
    let edges: Vec<(u32, u32)> = solid
        .triangles
        .iter()
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
        .collect();
    let known: HashSet<_> = edges.iter().copied().collect();
    known.len() == edges.len()
        && edges
            .iter()
            .all(|&(start, end)| known.contains(&(end, start)))
}

#[test]
fn every_part_is_a_closed_solid() {
    for model in [CHEST, TABLE, SWORD] {
        for part in open(model).0.parts() {
            assert!(is_closed(&part.solid), "{}", part.alias);
            assert!(part.solid.volume() > 0.0, "{}", part.alias);
        }
    }
}

#[test]
fn the_models_give_no_warnings_and_place_every_part() {
    for model in [CHEST, TABLE, SWORD] {
        let (scene, changed) = open(model);
        assert!(changed.warnings.is_empty(), "{:#?}", changed.warnings);
        let on_the_floor = scene
            .parts()
            .iter()
            .filter(|part| part.place.as_ref().expect("a place").base == Base::Ground);
        assert_eq!(on_the_floor.count(), 1);
        assert_near(changed.model.bounds.min[2], 0.0);
    }
}

#[test]
fn a_taller_chest_keeps_its_lid_on() {
    let (mut scene, _) = open(CHEST);
    let changed = scene.set_parts(TALLER_BODY).expect("change");
    assert!(changed.warnings.is_empty(), "{:#?}", changed.warnings);

    let bounds = |alias: &str| scene.find(alias).expect(alias).bounds();
    assert_near(bounds("body").max[2], 0.565);
    assert_near(bounds("lid").min[2], 0.565);
    assert_near(bounds("lid-straps").min[2], 0.565);
    assert_near(bounds("lock-plate").max[2], 0.565);
    let followers: Vec<_> = changed.followers.iter().map(|part| &*part.alias).collect();
    assert!(followers.contains(&"corner-irons") && followers.contains(&"body-straps"));
}

#[test]
fn a_wider_table_keeps_its_legs_at_the_same_distance_from_the_edges() {
    let (mut scene, _) = open(TABLE);
    let changed = scene.set_parts(WIDER_TABLETOP).expect("change");
    assert!(changed.warnings.is_empty(), "{:#?}", changed.warnings);

    let bounds = |alias: &str| scene.find(alias).expect(alias).bounds();
    let tabletop = bounds("tabletop");
    assert_near(tabletop.max[0], 1.0);
    for leg in ["leg-1", "leg-3"] {
        assert_near(bounds(leg).min[0] - tabletop.min[0], 0.12);
    }
    for leg in ["leg-2", "leg-4"] {
        assert_near(tabletop.max[0] - bounds(leg).max[0], 0.12);
    }
}

#[test]
fn turning_the_base_turns_the_whole_group() {
    for (model, base) in [(CHEST, "base"), (TABLE, "tabletop"), (SWORD, "pommel")] {
        let (mut scene, _) = open(model);
        let before = scene.clone();
        let request = json!({ "part_id": base, "rotation": [0, 0, 90] });
        let changed = transform(&mut scene, &request);
        assert_eq!(changed.parts.len(), scene.parts().len());
        assert!(changed.warnings.is_empty(), "{:#?}", changed.warnings);
        for (old, new) in before.parts().iter().zip(scene.parts()) {
            for ([x, y, z], turned) in old.model_points().zip(new.model_points()) {
                for (actual, expected) in turned.into_iter().zip([-y, x, z]) {
                    assert_near(actual, expected);
                }
            }
        }
    }
}

#[test]
fn a_separated_part_warns_without_blocking() {
    for (model, part, place) in [
        (CHEST, "lid", json!({ "on": "body", "offset": [0, 0, 0.1] })),
        (
            TABLE,
            "battens",
            json!({ "on": "tabletop", "offset": [0, 0, 0.1] }),
        ),
        (
            SWORD,
            "blade",
            json!({ "on": "guard", "offset": [0, 0, 0.05] }),
        ),
    ] {
        let (mut scene, _) = open(model);
        let request = json!({ "parts": [{ "part_id": part, "place": place }] });
        let changed = scene.set_parts(&request.to_string()).expect("not blocked");
        let id = &scene.find(part).expect(part).id;
        let is_about_it = changed
            .warnings
            .iter()
            .any(|warning| warning.kind == WarningKind::Floating && warning.part_ids.contains(id));
        assert!(is_about_it, "{part}: {:#?}", changed.warnings);
    }
}

#[test]
fn a_covered_part_warns_without_blocking() {
    let cover = json!({ "op": "box", "size": [0.2, 0.2, 0.2] });
    for (model, part) in [(CHEST, "hasp"), (TABLE, "leg-1"), (SWORD, "gems")] {
        let (mut scene, _) = open(model);
        let cover = if part == "leg-1" {
            json!({ "op": "box", "size": [0.2, 0.2, 1] })
        } else {
            cover.clone()
        };
        let request =
            json!({ "parts": [{ "name": "Cover", "shape": cover, "place": { "to": part } }] });
        let changed = scene.set_parts(&request.to_string()).expect("not blocked");
        let id = &scene.find(part).expect(part).id;
        let is_about_it = changed
            .warnings
            .iter()
            .any(|warning| warning.kind == WarningKind::Overlap && warning.part_ids[0] == *id);
        assert!(is_about_it, "{part}: {:#?}", changed.warnings);
    }
}

/// FNV-1a over the meshes of every part, which must be the same on every platform.
fn model_hash(model: &str) -> u64 {
    let (scene, _) = open(model);
    let meshes = scene
        .parts()
        .iter()
        .map(|part| encode_maix(&part.mesh).expect("mesh"));
    meshes.flatten().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn builds_the_same_models_on_every_platform() {
    let hashes = [CHEST, TABLE, SWORD].map(model_hash);
    assert_eq!(
        hashes,
        [
            0x48a2_afc7_50b7_45be,
            0x836b_54bb_d3b7_8062,
            0x7b11_adfb_c559_cdce
        ]
    );
}
