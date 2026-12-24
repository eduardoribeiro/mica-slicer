// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

use super::*;
use std::time::{Duration, Instant};
use vellum_inventory::mock::Mock;
use vellum_inventory::{Colour, Cost};
use vellum_printers::secrets::MemoryStore;

fn spool(id: &str, vendor: &str, name: &str, material: &str, hex: &str) -> Spool {
    Spool {
        id: id.into(),
        vendor: vendor.into(),
        name: name.into(),
        material: material.into(),
        colours: vec![Colour {
            hex: hex.into(),
            name: None,
        }],
        density: Some(1.24),
        remaining_g: Some(932.4),
        net_weight_g: Some(1000.0),
        cost: Cost {
            spool_price: Some(15.0),
            currency: Some("EUR".into()),
            ..Cost::default()
        },
        status: Some("opened".into()),
        ..Spool::default()
    }
}

#[test]
fn new_spools_become_linked_entries() {
    let mut lib = Library::default();
    let report = apply(
        &mut lib,
        "FilaMan",
        &[
            spool("15", "eSUN", "Olive Green", "PLA", "#435D50"),
            spool("16", "eSUN", "PLA Basic Light Grey", "PLA", "#536C8B"),
        ],
        1000,
    );
    assert_eq!((report.added, report.updated, report.gone), (2, 0, 0));
    assert_eq!(report.new_ids.len(), 2);
    let f = lib.linked("FilaMan", "15").unwrap();
    assert_eq!(f.title(), "eSUN PLA Olive Green");
    assert_eq!(f.colours, ["#435D50"]);
    assert_eq!(f.density, Some(1.24));
    let link = f.spool.as_ref().unwrap();
    assert_eq!(link.remaining_g, Some(932.4));
    assert_eq!(link.net_g, Some(1000.0));
    assert_eq!(link.price_per_kg, Some(15.0));
    assert_eq!(link.currency.as_deref(), Some("EUR"));
    assert_eq!(link.synced, 1000);
    // The material is not said twice in the title.
    assert_eq!(
        lib.linked("FilaMan", "16").unwrap().title(),
        "eSUN PLA Basic Light Grey"
    );
    // Only a whole word is dropped: "PLAYFUL" is a name, not "PLA" + "YFUL".
    apply(
        &mut lib,
        "FilaMan",
        &[spool("17", "X", "Playful Red", "PLA", "#FF0000")],
        1,
    );
    assert_eq!(lib.linked("FilaMan", "17").unwrap().name, "Playful Red");
}

#[test]
fn a_second_sync_updates_and_keeps_what_the_user_set() {
    let mut lib = Library::default();
    apply(
        &mut lib,
        "FilaMan",
        &[spool("15", "eSUN", "Olive Green", "PLA", "#435D50")],
        1,
    );
    let id = lib.linked("FilaMan", "15").unwrap().id.clone();
    {
        let f = lib.list.iter_mut().find(|f| f.id == id).unwrap();
        f.profile = Some("Generic PLA".into());
        f.td = Some(3.5);
        f.notes = "dry box".into();
        f.used = Some(77);
    }
    let mut changed = spool("15", "eSUN", "Olive Green", "PLA", "#445E51");
    changed.remaining_g = Some(500.0);
    let report = apply(&mut lib, "FilaMan", &[changed], 2);
    assert_eq!((report.added, report.updated), (0, 1));
    assert_eq!(lib.list.len(), 1);
    let f = lib.get(&id).unwrap();
    assert_eq!(f.colours, ["#445E51"]);
    assert_eq!(f.spool.as_ref().unwrap().remaining_g, Some(500.0));
    assert_eq!(f.spool.as_ref().unwrap().synced, 2);
    assert_eq!(f.profile.as_deref(), Some("Generic PLA"));
    assert_eq!(f.td, Some(3.5));
    assert_eq!(f.notes, "dry box");
    assert_eq!(f.used, Some(77));
}

#[test]
fn spools_that_disappear_or_are_archived_are_marked_never_deleted() {
    let mut lib = Library::default();
    apply(
        &mut lib,
        "FilaMan",
        &[
            spool("1", "A", "One", "PLA", "#111111"),
            spool("2", "A", "Two", "PLA", "#222222"),
            spool("3", "A", "Three", "PLA", "#333333"),
        ],
        1,
    );
    let mut archived = spool("3", "A", "Three", "PLA", "#333333");
    archived.archived = true;
    let report = apply(
        &mut lib,
        "FilaMan",
        &[spool("1", "A", "One", "PLA", "#111111"), archived],
        2,
    );
    assert_eq!((report.added, report.updated, report.gone), (0, 1, 2));
    assert_eq!(lib.list.len(), 3);
    assert!(
        lib.linked("FilaMan", "2")
            .unwrap()
            .spool
            .as_ref()
            .unwrap()
            .gone
    );
    assert!(
        lib.linked("FilaMan", "3")
            .unwrap()
            .spool
            .as_ref()
            .unwrap()
            .gone
    );
    assert!(
        !lib.linked("FilaMan", "1")
            .unwrap()
            .spool
            .as_ref()
            .unwrap()
            .gone
    );
    // Counted once: a third sync does not report them again.
    let again = apply(
        &mut lib,
        "FilaMan",
        &[spool("1", "A", "One", "PLA", "#111111")],
        3,
    );
    assert_eq!(again.gone, 0);
    // And a spool that comes back is live again.
    apply(
        &mut lib,
        "FilaMan",
        &[spool("2", "A", "Two", "PLA", "#222222")],
        4,
    );
    assert!(
        !lib.linked("FilaMan", "2")
            .unwrap()
            .spool
            .as_ref()
            .unwrap()
            .gone
    );
}

#[test]
fn entries_the_user_typed_or_from_another_manager_are_left_alone() {
    let mut lib = Library::default();
    lib.add(MyFilament {
        brand: "Mine".into(),
        name: "Typed".into(),
        ..MyFilament::default()
    });
    apply(
        &mut lib,
        "Spoolman",
        &[spool("9", "X", "Y", "PLA", "#999999")],
        1,
    );
    let report = apply(&mut lib, "FilaMan", &[], 2);
    assert_eq!(report.gone, 0);
    assert_eq!(lib.list.len(), 2);
    assert!(
        lib.list
            .iter()
            .all(|f| f.spool.as_ref().is_none_or(|s| !s.gone))
    );
}

#[test]
fn weight_text_says_what_is_known() {
    let mut link = SpoolLink {
        remaining_g: Some(318.478),
        net_g: Some(320.0),
        ..SpoolLink::default()
    };
    assert_eq!(weight_text(&link), "318 g of 320 g left");
    link.net_g = None;
    assert_eq!(weight_text(&link), "318 g left");
    link.remaining_g = None;
    assert_eq!(weight_text(&link), "weight unknown");
    link.gone = true;
    assert_eq!(weight_text(&link), "no longer in the manager");
}

#[test]
fn linked_entries_round_trip_through_filaments_toml() {
    let dir = std::env::temp_dir().join(format!("mica-inv-lib-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("filaments.toml");
    let mut lib = Library {
        path: Some(path.clone()),
        ..Library::default()
    };
    apply(
        &mut lib,
        "FilaMan",
        &[spool("15", "eSUN", "Olive Green", "PLA", "#435D50")],
        5,
    );
    lib.save().unwrap();
    let (back, warning) = Library::load(Some(path));
    assert!(warning.is_none());
    assert_eq!(back.list, lib.list);
    let _ = std::fs::remove_dir_all(dir);
}

fn memory() -> Arc<dyn SecretStore> {
    Arc::new(MemoryStore::default())
}

fn mock_factory(spools: Vec<Spool>) -> Factory {
    Arc::new(move |_, _| Ok(Box::new(Mock::with_spools(spools.clone()))))
}

fn wait(inv: &mut Inventory) -> Done {
    let start = Instant::now();
    loop {
        if let Some(done) = inv.poll() {
            return done;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the worker never answered"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn saving_keeps_the_key_in_the_secret_store_and_never_in_the_file() {
    let dir = std::env::temp_dir().join(format!("mica-inv-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("inventory.toml");
    let secrets = memory();
    let mut inv = Inventory::load(Some(path.clone()), secrets.clone());
    assert!(!inv.configured());
    inv.url_edit = "http://filaman.local:8000/".into();
    assert!(
        inv.save().unwrap_err().contains("API key"),
        "a key is needed the first time"
    );
    inv.key_edit = "uak.1.the-secret".into();
    inv.save().unwrap();
    assert!(inv.configured());
    assert!(inv.key_edit.is_empty());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("http://filaman.local:8000"));
    assert!(!text.contains("the-secret"), "{text}");
    let reference = inv.settings.keychain.clone().unwrap();
    assert_eq!(
        secrets.get(&reference).unwrap().as_deref(),
        Some("uak.1.the-secret")
    );

    // Reloading finds the same setup; editing only the address keeps the stored key.
    let mut again = Inventory::load(Some(path.clone()), secrets.clone());
    assert!(again.configured());
    again.url_edit = "https://filaman.example.org".into();
    again.save().unwrap();
    assert_eq!(again.settings.keychain.as_deref(), Some(reference.as_str()));
    assert_eq!(
        secrets.get(&reference).unwrap().as_deref(),
        Some("uak.1.the-secret")
    );

    // A bad address is refused before anything is stored.
    again.url_edit = "http://filaman.example.org".into();
    assert!(again.save().unwrap_err().contains("https://"));

    again.disconnect().unwrap();
    assert!(!again.configured());
    assert_eq!(secrets.get(&reference).unwrap(), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_hand_edited_file_with_a_key_in_it_is_refused_with_a_warning() {
    let dir = std::env::temp_dir().join(format!("mica-inv-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("inventory.toml");
    std::fs::write(
        &path,
        "[inventory]\nurl = \"http://filaman.local\"\napi_key = \"uak.1.x\"\n",
    )
    .unwrap();
    let inv = Inventory::load(Some(path), memory());
    assert!(
        inv.warning
            .as_deref()
            .unwrap()
            .contains("never keeps secrets")
    );
    assert!(!inv.configured());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn syncing_runs_off_the_ui_thread_and_answers_once() {
    let mut inv = Inventory::load(None, memory())
        .with_factory(mock_factory(vec![spool("1", "A", "One", "PLA", "#111111")]));
    inv.settings.url = "http://filaman.local".into();
    inv.settings.keychain = Some("ref".into());
    assert!(inv.poll().is_none());
    inv.start_sync(|| {});
    assert!(inv.busy());
    // A second press while one is running does nothing.
    inv.start_sync(|| {});
    match wait(&mut inv) {
        Done::Synced(Ok(spools)) => assert_eq!(spools.len(), 1),
        _ => panic!("expected spools"),
    }
    assert!(inv.poll().is_none());
}

#[test]
fn a_failing_manager_comes_back_as_a_typed_error() {
    let mut inv = Inventory::load(None, memory()).with_factory(Arc::new(|_, _| {
        Ok(Box::new(Mock::failing(Error::Unauthorized)))
    }));
    inv.start_test(|| {});
    match wait(&mut inv) {
        Done::Tested(Err(Error::Unauthorized)) => {}
        _ => panic!("expected the key to be refused"),
    }
    // Without a stored key the real factory says so instead of connecting.
    let mut none = Inventory::load(None, memory());
    none.settings.url = "http://filaman.local".into();
    none.start_test(|| {});
    assert!(matches!(
        wait(&mut none),
        Done::Tested(Err(Error::Unauthorized))
    ));
}

/// Read-only: syncs a real FilaMan into an in-memory library and prints what came out. Needs
/// `VELLUM_FILAMAN_URL` and `VELLUM_FILAMAN_KEY` in the environment; run with
/// `cargo test -p vellum-gui live_sync -- --ignored --nocapture`.
#[test]
#[ignore = "talks to a real FilaMan"]
fn live_sync_into_a_library() {
    let (Ok(url), Ok(key)) = (
        vellum_env::var("VELLUM_FILAMAN_URL"),
        vellum_env::var("VELLUM_FILAMAN_KEY"),
    ) else {
        panic!("set VELLUM_FILAMAN_URL and VELLUM_FILAMAN_KEY");
    };
    let secrets = memory();
    secrets.set("live", &key).unwrap();
    let mut inv = Inventory::load(None, secrets);
    inv.settings.url = url;
    inv.settings.keychain = Some("live".into());
    inv.start_sync(|| {});
    let Done::Synced(Ok(spools)) = wait(&mut inv) else {
        panic!("the sync failed");
    };
    let mut lib = Library::default();
    let report = apply(&mut lib, "FilaMan", &spools, 1);
    println!("{}", report.summary());
    for f in &lib.list {
        println!(
            "{:<42} {:<6} {:?} {}",
            f.title(),
            f.material,
            f.colours,
            weight_text(f.spool.as_ref().unwrap())
        );
    }
    let again = apply(&mut lib, "FilaMan", &spools, 2);
    assert_eq!(
        (again.added, again.updated, again.gone),
        (0, spools.len(), 0)
    );
}
