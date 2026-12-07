//! U6: resolver identity key, workspace-wide component-name guard, and import
//! selection folding (AE2, AE3, AE4).
use sigil_core::language::{
    fs::MemoryFs,
    resolve::{AccessStatus, NameStatus, ResolvedWorkspace},
    workspace::Workspace,
};

const CONFIG: &str =
    r#"{"sigilVersion":"0.9.0","workspace":{"name":"test"},"files":{"include":["**/*.sigil"]}}"#;

fn resolve(files: &[(&str, &str)]) -> ResolvedWorkspace {
    let mut fs = MemoryFs::new();
    fs.insert(".sigil/config.json", CONFIG);
    for (path, text) in files {
        fs.insert(path, *text);
    }
    ResolvedWorkspace::from(&Workspace::load_with(&fs).unwrap())
}

fn codes(ws: &ResolvedWorkspace) -> Vec<String> {
    ws.diagnostics.iter().map(|d| d.code.clone()).collect()
}

fn count(ws: &ResolvedWorkspace, code: &str) -> usize {
    ws.diagnostics.iter().filter(|d| d.code == code).count()
}

/// `(tag name, surface text)` for each reference in the named component.
fn refs(ws: &ResolvedWorkspace, files: &[(&str, &str)], component: &str) -> Vec<(String, String)> {
    let c = ws
        .components
        .iter()
        .find(|c| c.name == component)
        .expect("component exists");
    let text = files
        .iter()
        .find(|(p, _)| *p == ws.paths[c.file])
        .expect("file text")
        .1;
    c.references
        .iter()
        .map(|r| (r.name.clone(), text[r.range.start..r.range.end].to_string()))
        .collect()
}

const ROOMS_GUARD: &str = "component Rooms {
  goal {
    Own each *room* and each *booking request*.
  }

  constraints {
    Rooms must not import Booking.

    The rooms they own are listed.

    Room must belong to an owner.

    Booking requests must be answered.
  }

  interface {
    Offers a surface.
  }
}
";

#[test]
fn ae2_the_declared_component_name_suppresses_only_folded_single_token_matches() {
    let files = [("rooms.sigil", ROOMS_GUARD)];
    let ws = resolve(&files);
    let found = refs(&ws, &files, "Rooms");
    let surfaces: Vec<(&str, &str)> = found
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_str()))
        .collect();
    // The line `Rooms must not import Booking` yields no reference at all.
    let guarded_start = ROOMS_GUARD.find("Rooms must not").unwrap();
    let component = &ws.components[0];
    assert!(
        component
            .references
            .iter()
            .all(|r| r.range.start != guarded_start),
        "{surfaces:?}"
    );
    assert!(surfaces.contains(&("room", "rooms")), "{surfaces:?}");
    assert!(surfaces.contains(&("room", "Room")), "{surfaces:?}");
    assert!(
        surfaces.contains(&("booking request", "Booking requests")),
        "{surfaces:?}"
    );
}

#[test]
fn an_author_defined_component_named_tag_still_matches_exactly() {
    let text = "component Rooms {
  goal {
    Own the *Rooms* aggregate.
  }

  constraints {
    Rooms must stay consistent.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("rooms.sigil", text)];
    let ws = resolve(&files);
    assert_eq!(
        refs(&ws, &files, "Rooms"),
        [("Rooms".to_string(), "Rooms".to_string())],
        "{:?}",
        codes(&ws)
    );
}

#[test]
fn component_names_declared_in_other_files_guard_every_file() {
    let rooms = "component Rooms {\n  goal {\n    Own the thing.\n  }\n\n  interface {\n    Offers a surface.\n  }\n}\n";
    let user = "component Booking {
  goal {
    Track each *room*.
  }

  constraints {
    Rooms must not leak.

    Our rooms are tracked.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("rooms.sigil", rooms), ("booking.sigil", user)];
    let ws = resolve(&files);
    assert_eq!(
        refs(&ws, &files, "Booking"),
        [("room".to_string(), "rooms".to_string())],
        "{:?}",
        codes(&ws)
    );
}

#[test]
fn an_invalid_component_declaration_still_guards() {
    let broken = "component Rooms {\n  mystery {\n    Nothing.\n  }\n\n  interface {\n    Offers a surface.\n  }\n}\n";
    let user = "component Booking {
  goal {
    Track each *room*.
  }

  constraints {
    Rooms must not leak.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("rooms.sigil", broken), ("booking.sigil", user)];
    let ws = resolve(&files);
    assert!(
        refs(&ws, &files, "Booking").is_empty(),
        "{:?}",
        refs(&ws, &files, "Booking")
    );
}

#[test]
fn ae3_definitions_differing_only_by_case_are_a_duplicate() {
    let text = "component Cafe {
  goal {
    Own a *Room* and a *room* in one place.
  }

  constraints {
    Every room is cleaned daily.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("cafe.sigil", text)];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_DUPLICATE_TAG_DEFINITION"),
        1,
        "{:?}",
        codes(&ws)
    );
    let c = &ws.components[0];
    assert_eq!(c.tags.len(), 1);
    assert_eq!(
        c.tags[0].name, "Room",
        "first definition's casing is the display"
    );
    let found = &c.references;
    assert!(!found.is_empty());
    assert!(found.iter().all(|r| r.status == AccessStatus::Ambiguous));
}

#[test]
fn an_acronym_and_its_lowercase_form_are_a_duplicate_too() {
    let text = "component Staff {
  goal {
    Define *IT* and *it* for the helpdesk.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("staff.sigil", text)];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_DUPLICATE_TAG_DEFINITION"),
        1,
        "{:?}",
        codes(&ws)
    );
    assert_eq!(ws.components[0].tags[0].name, "IT");
}

fn provider(body: &str) -> String {
    format!(
        "component Rooms {{
  goal {{
    Own each *room*.
  }}

  interface {{
    {body}
  }}
}}
"
    )
}

fn importer(selection: &str, body: &str) -> String {
    format!(
        "@rooms.sigil from Rooms import {{ {selection} }}

component Booking {{
  goal {{
    {body}
  }}

  interface {{
    Offers a surface.
  }}
}}
"
    )
}

#[test]
fn ae4_a_local_definition_folding_onto_an_imported_tag_collides() {
    let rooms = provider("Rooms hands out a room.");
    let booking = importer("room", "Track each room and also (*room*) again.");
    let files = [
        ("rooms.sigil", rooms.as_str()),
        ("booking.sigil", booking.as_str()),
    ];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_TAG_NAME_COLLISION"),
        1,
        "{:?}",
        codes(&ws)
    );

    // The folded case collides too.
    let booking = importer("room", "Track each (*Room*) again.");
    let files = [
        ("rooms.sigil", rooms.as_str()),
        ("booking.sigil", booking.as_str()),
    ];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_TAG_NAME_COLLISION"),
        1,
        "{:?}",
        codes(&ws)
    );
}

#[test]
fn an_import_selection_resolves_to_the_providers_tag_case_insensitively() {
    let rooms = provider("Rooms hands out a room.");
    for selection in ["Room", "room"] {
        let booking = importer(selection, "Track each room.");
        let files = [
            ("rooms.sigil", rooms.as_str()),
            ("booking.sigil", booking.as_str()),
        ];
        let ws = resolve(&files);
        assert!(
            ws.diagnostics
                .iter()
                .all(|d| !matches!(d.severity, sigil_core::types::Severity::Error)),
            "{selection}: {:?}",
            codes(&ws)
        );
        let name = &ws.imports[0].names[0];
        assert_eq!(name.status, NameStatus::Resolved, "{selection}");
        let tag = name.tag.expect("resolved provider tag");
        let provider_tag = &ws.components[tag.component].tags[tag.tag];
        assert_eq!(provider_tag.name, "room", "provider display name");
        assert_eq!(
            ws.provider_tag_name(name),
            Some("room"),
            "authored provider name regardless of how it is selected"
        );
        let booking_refs = refs(&ws, &files, "Booking");
        assert_eq!(booking_refs.len(), 1, "{booking_refs:?}");
        assert_eq!(
            booking_refs[0].0, "room",
            "reference exposes the provider display"
        );
    }
}

#[test]
fn selecting_one_tag_twice_by_different_case_is_a_duplicate_import() {
    let rooms = provider("Rooms hands out a room.");
    let booking = importer("Room, room", "Track each room.");
    let files = [
        ("rooms.sigil", rooms.as_str()),
        ("booking.sigil", booking.as_str()),
    ];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_DUPLICATE_TAG_IMPORT"),
        1,
        "{:?}",
        codes(&ws)
    );
}

#[test]
fn component_names_in_an_import_are_never_folded() {
    let rooms = provider("Rooms hands out a room.");
    let booking = "@rooms.sigil from rooms import { room }

component Booking {
  goal {
    Track each room.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("rooms.sigil", rooms.as_str()), ("booking.sigil", booking)];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_UNRESOLVED_IMPORTED_COMPONENT"),
        1,
        "{:?}",
        codes(&ws)
    );
}

#[test]
fn interface_evidence_through_a_plural_or_folded_reference_makes_a_tag_importable() {
    for body in ["Rooms hands out many rooms.", "Room lookup is provided."] {
        let rooms = provider(body);
        let booking = importer("room", "Track each room.");
        let files = [
            ("rooms.sigil", rooms.as_str()),
            ("booking.sigil", booking.as_str()),
        ];
        let ws = resolve(&files);
        assert_eq!(
            count(&ws, "SIGIL_UNRESOLVED_IMPORTED_TAG"),
            0,
            "{body}: {:?}",
            codes(&ws)
        );
        assert_eq!(
            ws.imports[0].names[0].status,
            NameStatus::Resolved,
            "{body}"
        );
    }
}

#[test]
fn a_tag_with_no_interface_evidence_is_not_importable() {
    let rooms = provider("Rooms is public.");
    let booking = importer("Room", "Track each room.");
    let files = [
        ("rooms.sigil", rooms.as_str()),
        ("booking.sigil", booking.as_str()),
    ];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_UNRESOLVED_IMPORTED_TAG"),
        1,
        "{:?}",
        codes(&ws)
    );
}

#[test]
fn an_import_is_unused_when_the_guard_suppresses_its_only_reference() {
    let rooms = provider("Rooms hands out a room.");
    let booking = "@rooms.sigil from Rooms import { room }

component Booking {
  goal {
    Own the Booking aggregate.
  }

  constraints {
    Rooms must not leak.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("rooms.sigil", rooms.as_str()), ("booking.sigil", booking)];
    let ws = resolve(&files);
    assert_eq!(count(&ws, "SIGIL_UNUSED_TAG_IMPORT"), 1, "{:?}", codes(&ws));
}

#[test]
fn selections_that_fold_together_from_different_providers_are_a_name_collision() {
    let a = "component Alpha {
  goal {
    Own each *Room*.
  }

  interface {
    Alpha shows a Room.
  }
}
";
    let b = "component Beta {
  goal {
    Own each *room*.
  }

  interface {
    Beta shows a room.
  }
}
";
    let user = "@a.sigil from Alpha import { Room }
@b.sigil from Beta import { room }

component User {
  goal {
    Use each room.
  }

  interface {
    Offers a surface.
  }
}
";
    let files = [("a.sigil", a), ("b.sigil", b), ("user.sigil", user)];
    let ws = resolve(&files);
    assert_eq!(
        count(&ws, "SIGIL_TAG_NAME_COLLISION"),
        1,
        "{:?}",
        codes(&ws)
    );
}
