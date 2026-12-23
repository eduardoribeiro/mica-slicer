// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! My filaments in the app (`panels/my_filaments.rs`): a filament from the catalogue gets a
//! profile of this printer, picking it for a project filament sets that filament's profile
//! and colour, and "Save as my filament" keeps the current one.

use crate::app::{App, Options};
use eframe::egui;
use vellum_profiles::filament_library::{self as lib, MyFilament};
use vellum_profiles::user::Store;

fn u1(ctx: &egui::Context) -> Option<App> {
    if !vellum_testkit::require_orca_profiles() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("mica-my-filaments-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::create(
        ctx,
        Options {
            prefs_path: None,
            store: Some(Store::open(dir.join("store"))),
            files: vec![],
            headless: true,
        },
    );
    let (vi, _, name) = app
        .profiles
        .all_printers()
        .into_iter()
        .find(|(_, _, n)| n == "Snapmaker U1 (0.4 nozzle)")
        .expect("the Snapmaker U1");
    app.switch_printer(vi, &name);
    Some(app)
}

#[test]
fn a_filament_from_the_catalogue_sets_a_project_filaments_profile_and_colour() {
    let ctx = egui::Context::default();
    let Some(mut app) = u1(&ctx) else { return };
    let c = lib::search_catalog("sunlu petg black", 1)[0];
    let mut f = c.to_mine();
    f.profile = app.suggest_filament_profile(&f.brand, &f.material);
    let profile = f.profile.clone().expect("a PETG profile for the U1");
    assert!(profile.contains("PETG"), "{profile}");
    assert!(app.profiles.materials.contains(&profile));
    let rgba = f.rgba();
    let id = app.my_filaments.add(f);
    assert_ne!(app.profiles.filaments[1], profile);
    assert_eq!(app.my_filament_of(1, app.tool_colours_rgba()[1]), None);

    app.use_my_filament(1, &id);
    assert_eq!(app.profiles.filaments[1], profile);
    assert_eq!(app.tool_colours_rgba()[1], rgba);
    assert_eq!(app.my_filament_of(1, rgba).as_deref(), Some(id.as_str()));
    // The other filaments are untouched.
    assert_ne!(app.profiles.filaments[0], profile);
}

#[test]
fn a_profile_this_printer_lacks_still_sets_the_colour() {
    let ctx = egui::Context::default();
    let Some(mut app) = u1(&ctx) else { return };
    let before = app.profiles.filaments[0].clone();
    let id = app.my_filaments.add(MyFilament {
        brand: "Prusament".into(),
        name: "Galaxy Black".into(),
        material: "PLA".into(),
        colours: vec!["#3D3E3D".into()],
        profile: Some("Prusament PLA".into()),
        ..Default::default()
    });
    app.use_my_filament(0, &id);
    assert_eq!(app.profiles.filaments[0], before);
    assert_eq!(app.tool_colours_rgba()[0], [0x3D, 0x3E, 0x3D, 255]);
    assert!(app.status.contains("not available"), "{}", app.status);
}

#[test]
fn save_as_my_filament_keeps_the_profile_material_and_colour() {
    let ctx = egui::Context::default();
    let Some(mut app) = u1(&ctx) else { return };
    app.overlays.resize(app.filament_count());
    app.overlays.set_colour(2, Some("#D02E2E".into()));
    app.colours_changed();
    app.save_as_my_filament(2);
    assert_eq!(app.my_filaments.list.len(), 1);
    let f = &app.my_filaments.list[0];
    assert_eq!(f.colours, ["#D02E2E"]);
    assert_eq!(
        f.profile.as_deref(),
        Some(app.profiles.filaments[2].as_str())
    );
    assert_eq!(f.material, "PLA");
    assert_eq!(f.name, "Red");
    assert!(app.dialogs.my_filaments);
    assert_eq!(app.my_filaments_ui.selected.as_deref(), Some(f.id.as_str()));
    assert_eq!(
        app.my_filament_of(2, [0xD0, 0x2E, 0x2E, 255]).as_deref(),
        Some(f.id.as_str())
    );
}

#[test]
fn the_short_lists_hold_the_filaments_of_the_profiles_material() {
    let ctx = egui::Context::default();
    let Some(mut app) = u1(&ctx) else { return };
    let petg = app
        .profiles
        .materials
        .iter()
        .find(|m| m.starts_with("Generic PETG"))
        .cloned()
        .expect("a PETG profile");
    app.switch_filament(1, petg);
    for k in 0..10 {
        app.my_filaments.add(MyFilament {
            brand: format!("PETG maker {k}"),
            material: "PETG".into(),
            colours: vec![format!("#1010{:02X}", k * 10)],
            ..Default::default()
        });
    }
    let pla = app.my_filaments.add(MyFilament {
        brand: "PLA maker".into(),
        material: "PLA+".into(),
        colours: vec!["#FF0000".into()],
        ..Default::default()
    });
    // T2 (PETG): eight of the ten PETG filaments, two more; T1 (PLA): the PLA+ one.
    let (short, more, material) = app.my_filaments_short(1);
    assert_eq!(material.as_deref(), Some("PETG"));
    assert_eq!((short.len(), more), (crate::panels::my_filaments::SHORT, 2));
    assert!(short.iter().all(|m| m.id != pla));
    let (short, more, _) = app.my_filaments_short(0);
    assert_eq!((short.len(), more), (1, 0));
    assert_eq!(short[0].id, pla);
    // The last one used comes first.
    let last = app.my_filaments.list[9].id.clone();
    app.use_my_filament(1, &last);
    assert_eq!(app.my_filaments_short(1).0[0].id, last);
    assert_eq!(app.my_filament_rows()[0].id, last);
}

#[test]
fn syncing_spools_from_the_manager_adds_linked_filaments_with_profiles() {
    use crate::inventory::{Factory, Inventory, Status};
    use std::sync::Arc;
    use vellum_inventory::{Colour, Cost, Spool, mock::Mock};
    use vellum_printers::secrets::MemoryStore;

    let ctx = egui::Context::default();
    let Some(mut app) = u1(&ctx) else { return };
    let spools = vec![
        Spool {
            id: "15".into(),
            vendor: "SUNLU".into(),
            name: "PETG Black".into(),
            material: "PETG".into(),
            colours: vec![Colour {
                hex: "#000000".into(),
                name: None,
            }],
            remaining_g: Some(640.0),
            net_weight_g: Some(1000.0),
            cost: Cost {
                spool_price: Some(18.0),
                ..Cost::default()
            },
            ..Spool::default()
        },
        Spool {
            id: "16".into(),
            vendor: "eSUN".into(),
            name: "Olive Green".into(),
            material: "PLA".into(),
            colours: vec![Colour {
                hex: "#435D50".into(),
                name: None,
            }],
            ..Spool::default()
        },
    ];
    let factory: Factory = Arc::new(move |_, _| Ok(Box::new(Mock::with_spools(spools.clone()))));
    app.inventory = Inventory::load(None, Arc::new(MemoryStore::default())).with_factory(factory);
    app.inventory.settings.url = "http://filaman.local".into();
    app.inventory.settings.keychain = Some("ref".into());
    assert!(app.my_filaments.list.is_empty());

    app.inventory.start_sync(|| {});
    let start = std::time::Instant::now();
    while app.my_filaments.list.is_empty() {
        app.inventory_frame();
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "the sync never finished"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(app.my_filaments.list.len(), 2);
    assert!(
        matches!(&app.inventory.status, Status::Ok(t) if t.contains("2 new")),
        "{:?}",
        app.inventory.status
    );
    let petg = app.my_filaments.linked("FilaMan", "15").unwrap();
    assert!(
        petg.profile.as_deref().is_some_and(|p| p.contains("PETG")),
        "{:?}",
        petg.profile
    );
    assert_eq!(petg.spool.as_ref().unwrap().remaining_g, Some(640.0));
    assert_eq!(petg.spool.as_ref().unwrap().price_per_kg, Some(18.0));

    // Picking a synced filament works like any other: profile and colour land on the project filament.
    let id = petg.id.clone();
    let profile = petg.profile.clone().unwrap();
    app.use_my_filament(1, &id);
    assert_eq!(app.profiles.filaments[1], profile);
    assert_eq!(app.tool_colours_rgba()[1], [0, 0, 0, 255]);
}
