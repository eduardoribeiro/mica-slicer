// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

use crate::config::{self, Kind, PrinterLink, Settings};
use crate::mock::Mock;
use crate::*;

fn spool(id: &str, vendor: &str, name: &str, material: &str) -> Spool {
    Spool {
        id: id.into(),
        vendor: vendor.into(),
        name: name.into(),
        material: material.into(),
        ..Spool::default()
    }
}

fn slot(number: i64, active: bool, spool: Option<&str>) -> Slot {
    Slot {
        number,
        name: None,
        kind: SlotKind::Tray,
        active,
        spool: spool.map(|id| SpoolRef {
            id: id.into(),
            title: format!("Spool {id}"),
            material: Some("PLA".into()),
            colour: None,
        }),
    }
}

#[test]
fn colour_hex_parses_with_or_without_hash() {
    let c = |h: &str| Colour {
        hex: h.into(),
        name: None,
    };
    assert_eq!(c("#435D50").rgb(), Some([0x43, 0x5D, 0x50]));
    assert_eq!(c("6bc5f5").rgb(), Some([0x6B, 0xC5, 0xF5]));
    assert_eq!(c("#12345").rgb(), None);
    assert_eq!(c("#GGGGGG").rgb(), None);
    assert_eq!(c("é3456").rgb(), None);
}

#[test]
fn price_per_kg_needs_both_price_and_weight() {
    let cost = Cost {
        spool_price: Some(14.53),
        ..Cost::default()
    };
    let per_kg = cost.per_kg(Some(1000.0)).unwrap();
    assert!((per_kg - 14.53).abs() < 1e-9);
    assert!((cost.per_kg(Some(500.0)).unwrap() - 29.06).abs() < 1e-9);
    assert_eq!(cost.per_kg(None), None);
    assert_eq!(cost.per_kg(Some(0.0)), None);
    assert_eq!(Cost::default().per_kg(Some(1000.0)), None);
}

#[test]
fn title_joins_vendor_and_name() {
    assert_eq!(
        spool("1", "eSUN", "Olive Green", "PLA").title(),
        "eSUN Olive Green"
    );
    assert_eq!(spool("1", "", "Olive Green", "PLA").title(), "Olive Green");
    assert_eq!(spool("1", "eSUN", "", "PLA").title(), "eSUN");
}

#[test]
fn default_slot_map_uses_active_slots_by_number() {
    // Like a Creality K2 with two CFS units: trays 0-7, the external spool at 1000, and an
    // inactive toolhead slot at 1034 that is never assigned.
    let mut slots: Vec<Slot> = (0..8).map(|n| slot(n, true, Some("x"))).collect();
    slots.push(slot(1034, false, None));
    slots.push(slot(1000, true, None));
    slots.reverse();
    let map = default_slot_map(&slots, 10);
    assert_eq!(map[0], Some(0));
    assert_eq!(map[7], Some(7));
    assert_eq!(map[8], Some(1000));
    assert_eq!(map[9], None);
}

#[test]
fn mock_filters_spools() {
    let mut archived = spool("3", "Old", "Gone", "PLA");
    archived.archived = true;
    let mock = Mock::with_spools(vec![
        spool("1", "eSUN", "Olive Green", "PLA"),
        spool("2", "Prusament", "Galaxy Black", "PETG"),
        archived,
    ]);
    let all = mock.list_spools(&SpoolQuery::default()).unwrap();
    assert_eq!(
        all.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["1", "2"]
    );
    let pla = mock
        .list_spools(&SpoolQuery {
            materials: vec!["pla".into()],
            ..SpoolQuery::default()
        })
        .unwrap();
    assert_eq!(pla.len(), 1);
    let found = mock
        .list_spools(&SpoolQuery {
            search: Some("galaxy".into()),
            ..SpoolQuery::default()
        })
        .unwrap();
    assert_eq!(found[0].id, "2");
    let with_archived = mock
        .list_spools(&SpoolQuery {
            include_archived: true,
            ..SpoolQuery::default()
        })
        .unwrap();
    assert_eq!(with_archived.len(), 3);
}

#[test]
fn mock_logs_a_job_and_matches_slots() {
    let mut mock = Mock::default();
    mock.slots.insert(
        "4".into(),
        vec![slot(0, true, Some("7")), slot(1, true, None)],
    );
    let job = PrintJob {
        name: "benchy".into(),
        printer: Some(PrinterRef {
            id: "4".into(),
            name: None,
        }),
        slicer: "Mica Slicer".into(),
        slicer_version: None,
        time_s: Some(3600),
        filaments: (0..3)
            .map(|index| FilamentUse {
                index,
                weight_g: Some(10.0),
                length_mm: None,
                material: None,
                colour: None,
            })
            .collect(),
        slot_map: None,
    };
    let logged = mock.log_print_job(&job).unwrap();
    assert!(logged.needs_confirmation);
    assert!(matches!(&logged.matches[0].1, JobMatch::Spool(s) if s.id == "7"));
    assert_eq!(logged.matches[1].1, JobMatch::SlotEmpty);
    assert_eq!(logged.matches[2].1, JobMatch::NoSlot);
    assert_eq!(mock.jobs().len(), 1);
}

#[test]
fn mock_explicit_slot_map_wins() {
    let mut mock = Mock::default();
    mock.slots.insert(
        "4".into(),
        vec![slot(0, true, None), slot(5, true, Some("9"))],
    );
    let job = PrintJob {
        name: "x".into(),
        printer: Some(PrinterRef {
            id: "4".into(),
            name: None,
        }),
        slicer: "t".into(),
        slicer_version: None,
        time_s: None,
        filaments: vec![FilamentUse {
            index: 0,
            weight_g: Some(1.0),
            length_mm: None,
            material: None,
            colour: None,
        }],
        slot_map: Some(vec![(0, 5)]),
    };
    let logged = mock.log_print_job(&job).unwrap();
    assert!(matches!(&logged.matches[0].1, JobMatch::Spool(s) if s.id == "9"));
}

#[test]
fn mock_failure_applies_to_every_call() {
    let mock = Mock::failing(Error::Unauthorized);
    assert_eq!(mock.test().unwrap_err(), Error::Unauthorized);
    assert_eq!(
        mock.list_spools(&SpoolQuery::default()).unwrap_err(),
        Error::Unauthorized
    );
}

#[test]
fn errors_say_what_to_do() {
    assert!(Error::Unauthorized.to_string().contains("API key"));
    assert!(
        Error::Forbidden("spools:read".into())
            .to_string()
            .contains("spools:read")
    );
    assert!(
        Error::NotSupported("printers")
            .to_string()
            .contains("printers")
    );
}

const SAMPLE: &str = r#"
[inventory]
kind = "filaman"
url = "http://filaman.local:8000/"
keychain = "vellum-inventory-1"
log_jobs = true
weight_margin_percent = 8

[[inventory.printers]]
printer = "Creality K2"
remote_id = "4"
"#;

#[test]
fn config_parses_and_round_trips() {
    let s = config::parse(SAMPLE).unwrap().unwrap();
    assert_eq!(s.kind, Kind::FilaMan);
    assert_eq!(s.base_url(), "http://filaman.local:8000");
    assert!(s.log_jobs);
    assert_eq!(s.remote_printer("Creality K2"), Some("4"));
    assert_eq!(s.remote_printer("Other"), None);
    let again = config::parse(&config::to_toml(&s)).unwrap().unwrap();
    assert_eq!(again, s);
}

#[test]
fn empty_config_means_no_manager() {
    assert_eq!(config::parse("").unwrap(), None);
}

#[test]
fn config_refuses_inline_keys_and_bad_addresses() {
    let with_key = SAMPLE.replace("log_jobs = true", "api_key = \"uak.1.secret\"");
    assert!(
        config::parse(&with_key)
            .unwrap_err()
            .contains("never keeps secrets")
    );
    let mut s = Settings {
        url: "filaman.local".into(),
        ..Settings::default()
    };
    assert!(s.validate().unwrap_err().contains("http"));
    s.url = "http://host/api".into();
    assert!(s.validate().unwrap_err().contains("without a path"));
    s.url = "http://filaman.example.org".into();
    assert!(s.validate().unwrap_err().contains("https://"));
    s.url = "http://host/api".into();
    s.url = "http://".into();
    assert!(s.validate().is_err());
    s.url = String::new();
    assert!(s.validate().unwrap_err().contains("missing"));
    s.url = "https://filaman.example.org".into();
    assert!(s.validate().is_ok());
    s.weight_margin_percent = 80.0;
    assert!(s.validate().unwrap_err().contains("margin"));
}

#[test]
fn config_refuses_duplicate_printer_links() {
    let mut s = config::parse(SAMPLE).unwrap().unwrap();
    s.printers.push(PrinterLink {
        printer: "Creality K2".into(),
        remote_id: "5".into(),
    });
    assert!(s.validate().unwrap_err().contains("twice"));
}

#[test]
fn plain_http_is_only_accepted_on_the_local_network() {
    let ok = |u: &str| config::check_address(u).is_ok();
    assert!(ok("http://192.168.0.5:8083"));
    assert!(ok("http://10.0.0.2"));
    assert!(ok("http://172.20.1.1"));
    assert!(!ok("http://172.40.1.1"));
    assert!(ok("http://filaman.local:8000"));
    assert!(ok("http://filaman:8000"));
    assert!(ok("http://localhost:8000"));
    assert!(ok("http://127.0.0.1:8000"));
    assert!(!ok("http://filaman.example.org"));
    assert!(!ok("http://8.8.8.8"));
    assert!(ok("https://filaman.example.org"));
    assert!(ok("https://filaman.example.org/"));
    let why = config::check_address("http://filaman.example.org").unwrap_err();
    assert!(why.contains("https://"), "{why}");
}

#[test]
fn addresses_with_paths_or_credentials_are_refused() {
    assert!(config::check_address("https://host/api").is_err());
    assert!(config::check_address("https://user:pw@host").is_err());
    assert!(config::check_address("https://host?x=1").is_err());
    assert!(config::check_address("ftp://host").is_err());
}
