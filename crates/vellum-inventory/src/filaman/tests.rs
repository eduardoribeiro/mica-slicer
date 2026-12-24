// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! The FilaMan client against an in-process fake server that answers like FilaMan does (shapes
//! taken from its API and from a real instance; names and numbers are made up).

use super::*;
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const KEY: &str = "uak.9.not-a-real-secret-for-tests";

#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    query: String,
    auth: Option<String>,
    body: Value,
}

type Handler = Box<dyn Fn(&Seen) -> (u16, Value) + Send + Sync>;

struct Fake {
    url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
    addr: String,
}

impl Fake {
    fn start(handler: Handler) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (seen2, stop2) = (seen.clone(), stop.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop2.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut stream) = stream else { continue };
                if let Some(request) = read_request(&mut stream) {
                    let (status, body) = handler(&request);
                    seen2.lock().unwrap().push(request);
                    let body = body.to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                }
            }
        });
        Fake {
            url: format!("http://{addr}"),
            seen,
            stop,
            addr,
        }
    }

    fn client(&self) -> FilaMan {
        FilaMan::new(&self.url, KEY, Timeouts::default()).unwrap()
    }

    fn requests(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(&self.addr);
    }
}

fn read_request(stream: &mut TcpStream) -> Option<Seen> {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let head_end = loop {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let head = String::from_utf8_lossy(&data[..head_end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut auth = None;
    let mut length = 0usize;
    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("authorization:") {
            auth = Some(line["authorization:".len()..].trim().to_string());
        }
    }
    while data.len() < head_end + length {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
    }
    let body = serde_json::from_slice(&data[head_end..]).unwrap_or(Value::Null);
    Some(Seen {
        method,
        path: path.into(),
        query: query.into(),
        auth,
        body,
    })
}

fn spool_json(id: i64, designation: &str) -> Value {
    json!({
        "id": id, "filament_id": 10 + id, "status_id": 2,
        "initial_total_weight_g": 1170.0, "empty_spool_weight_g": 170.0,
        "remaining_weight_g": 933.4, "purchase_price": 14.5, "archived_at": null,
        "filament": {
            "id": 10 + id, "designation": designation, "material_type": "PLA",
            "material_subgroup": "basic", "diameter_mm": 1.75, "density_g_cm3": 1.24,
            "raw_material_weight_g": 1000.0, "price": null, "price_currency": null,
            "extruder_temp_range_c": {"min": 210, "max": 230},
            "bed_temp_range_c": {"min": 45, "max": 45},
            "color_mode": "single", "multi_color_style": null,
            "manufacturer": {"id": 6, "name": "eSUN"},
            "colors": [{"id": 1, "color_id": 1, "position": 1, "display_name_override": null,
                        "color": {"id": 1, "name": "Olive", "hex_code": "#435D50"}}]
        }
    })
}

fn statuses() -> Value {
    json!([{"id": 1, "key": "new"}, {"id": 2, "key": "opened"}, {"id": 6, "key": "archived"}])
}

#[test]
fn test_reads_permissions_from_me() {
    let fake = Fake::start(Box::new(|r| match r.path.as_str() {
        "/api/v1/me" => (
            200,
            json!({"id": 3, "is_superadmin": false,
            "permissions": ["spools:read", "printers:read"]}),
        ),
        _ => (404, json!({})),
    }));
    let info = fake.client().test().unwrap();
    assert!(info.can_read_spools && info.can_read_printers && !info.can_log_jobs);
    assert_eq!(
        fake.requests()[0].auth.as_deref(),
        Some(format!("ApiKey {KEY}").as_str())
    );
}

#[test]
fn an_admin_key_has_every_permission() {
    let fake = Fake::start(Box::new(|_| {
        (200, json!({"is_superadmin": true, "permissions": []}))
    }));
    let info = fake.client().test().unwrap();
    assert!(info.can_read_spools && info.can_read_printers && info.can_log_jobs);
}

#[test]
fn status_codes_become_typed_errors() {
    let fake = Fake::start(Box::new(|r| match r.path.as_str() {
        "/api/v1/me" => (401, json!({"detail": "no"})),
        "/api/v1/spools/statuses" => (200, statuses()),
        "/api/v1/spools" => (403, json!({"detail": "forbidden"})),
        "/api/v1/printers" => (404, json!({"detail": "Not Found"})),
        _ => (
            422,
            json!({"detail": {"code": "invalid_printer", "message": "Printer not found"}}),
        ),
    }));
    let c = fake.client();
    assert_eq!(c.test().unwrap_err(), Error::Unauthorized);
    assert_eq!(
        c.list_spools(&SpoolQuery::default()).unwrap_err(),
        Error::Forbidden("spools:read".into())
    );
    assert!(matches!(
        c.list_printers().unwrap_err(),
        Error::Incompatible(_)
    ));
    let job = PrintJob {
        name: "x".into(),
        printer: Some(PrinterRef {
            id: "1".into(),
            name: None,
        }),
        slicer: "Mica Slicer".into(),
        slicer_version: None,
        time_s: None,
        filaments: vec![crate::FilamentUse {
            index: 0,
            weight_g: Some(3.0),
            length_mm: None,
            material: None,
            colour: None,
        }],
        slot_map: None,
    };
    assert_eq!(
        c.log_print_job(&job).unwrap_err(),
        Error::Other("FilaMan says: Printer not found".into())
    );
}

#[test]
fn an_unreachable_server_is_reported_as_such() {
    // Bind then drop, so the port is closed.
    let addr = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let c = FilaMan::new(&format!("http://{addr}"), KEY, Timeouts::default()).unwrap();
    assert!(matches!(c.test().unwrap_err(), Error::Unreachable(_)));
}

#[test]
fn list_spools_follows_pages_and_sends_filters() {
    let fake = Fake::start(Box::new(|r| match r.path.as_str() {
        "/api/v1/spools/statuses" => (200, statuses()),
        "/api/v1/spools" if r.query.contains("page=1") => (
            200,
            json!({"items": [spool_json(1, "A"), spool_json(2, "B")], "page": 1, "page_size": 2, "total": 3}),
        ),
        "/api/v1/spools" => (
            200,
            json!({"items": [spool_json(3, "C")], "page": 2, "page_size": 2, "total": 3}),
        ),
        _ => (404, json!({})),
    }));
    let spools = fake
        .client()
        .list_spools(&SpoolQuery {
            include_archived: true,
            materials: vec!["PLA".into()],
            search: Some(" olive ".into()),
        })
        .unwrap();
    assert_eq!(
        spools.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
    let list: Vec<_> = fake
        .requests()
        .into_iter()
        .filter(|r| r.path == "/api/v1/spools")
        .collect();
    assert_eq!(list.len(), 2);
    assert!(
        list[0].query.contains("include_archived=true"),
        "{}",
        list[0].query
    );
    assert!(list[0].query.contains("type=PLA"), "{}", list[0].query);
    assert!(list[0].query.contains("search=olive"), "{}", list[0].query);
    assert!(list[0].query.contains("page_size=200"));
    assert!(list.iter().all(|r| r.method == "GET"));
}

#[test]
fn a_spool_maps_with_its_weights_colours_and_status() {
    let v = spool_json(15, "Olive Green");
    let s = spool_from(&v, &[(2, "opened".into())]).unwrap();
    assert_eq!(s.id, "15");
    assert_eq!(s.title(), "eSUN Olive Green");
    assert_eq!(s.material, "PLA");
    assert_eq!(s.subtype.as_deref(), Some("basic"));
    assert_eq!(s.remaining_g, Some(933.4));
    assert_eq!(s.net_weight_g, Some(1000.0));
    assert_eq!(s.cost.spool_price, Some(14.5));
    assert!((s.cost.per_kg(s.net_weight_g).unwrap() - 14.5).abs() < 1e-9);
    assert_eq!(s.colours[0].hex, "#435D50");
    assert_eq!(s.colours[0].rgb(), Some([0x43, 0x5D, 0x50]));
    assert_eq!(s.multi, None);
    assert_eq!(
        s.nozzle_c,
        Some(Range {
            min: 210.0,
            max: 230.0
        })
    );
    assert_eq!(s.status.as_deref(), Some("opened"));
    assert!(!s.archived);
}

#[test]
fn a_spool_without_weights_stays_unknown() {
    let v = json!({
        "id": 17, "status_id": 1, "initial_total_weight_g": null, "empty_spool_weight_g": 250.0,
        "remaining_weight_g": null, "purchase_price": null, "archived_at": null,
        "filament": {"designation": "Easy", "material_type": "PLA", "raw_material_weight_g": null,
                     "manufacturer": {"name": "Fiberlogy"}, "colors": []}
    });
    let s = spool_from(&v, &[]).unwrap();
    assert_eq!(s.remaining_g, None);
    assert_eq!(s.net_weight_g, None);
    assert_eq!(s.cost.per_kg(s.net_weight_g), None);
    assert!(s.colours.is_empty());
}

#[test]
fn colours_come_in_position_order_and_archived_is_detected() {
    let mut v = spool_json(1, "Dual");
    v["archived_at"] = json!("2026-12-01T00:00:00Z");
    v["filament"]["color_mode"] = json!("multi");
    v["filament"]["multi_color_style"] = json!("gradient");
    v["filament"]["colors"] = json!([
        {"position": 2, "color": {"name": "Blue", "hex_code": "#0000FF"}},
        {"position": 1, "color": {"name": "Red", "hex_code": "#FF0000"}, "display_name_override": "Fire"}
    ]);
    let s = spool_from(&v, &[]).unwrap();
    assert_eq!(
        s.colours.iter().map(|c| c.hex.as_str()).collect::<Vec<_>>(),
        ["#FF0000", "#0000FF"]
    );
    assert_eq!(s.colours[0].name.as_deref(), Some("Fire"));
    assert_eq!(s.multi, Some(MultiColour::Longitudinal));
    assert!(s.archived);
}

#[test]
fn printers_and_slots_map_like_a_creality_cfs() {
    let fake = Fake::start(Box::new(|r| match r.path.as_str() {
        "/api/v1/printers" => (
            200,
            json!({"items": [
                {"id": 4, "name": "Printer A", "is_active": true},
                {"id": 5, "name": "Retired", "is_active": false}
            ], "total": 2}),
        ),
        "/api/v1/printers/4/slots" => (
            200,
            json!([
                {"slot_no": 1000, "name": "External Spool", "is_active": true,
                 "custom_fields": {"slot_kind": "external"},
                 "assignment": {"present": false, "spool_id": null}},
                {"slot_no": 1, "name": "CFS 1B", "is_active": true,
                 "custom_fields": {"slot_kind": "tray"},
                 "assignment": {"present": true, "spool_id": 8, "spool_name": "LEON3D PLA+ Black",
                                "material_type": "PLA", "color_hex": "#000000", "color_name": "Black"}},
                {"slot_no": 0, "name": "CFS 1A", "is_active": true,
                 "custom_fields": {"slot_kind": "tray"},
                 "assignment": {"present": true, "spool_id": 7, "spool_name": "SUNLU White",
                                "material_type": "PLA", "color_hex": "#FFFFFF"}},
                {"slot_no": 1034, "name": "Toolhead", "is_active": false,
                 "custom_fields": {"slot_kind": "toolhead"}, "assignment": {"present": false}}
            ]),
        ),
        _ => (404, json!({})),
    }));
    let c = fake.client();
    let printers = c.list_printers().unwrap();
    assert_eq!(
        printers,
        vec![PrinterRef {
            id: "4".into(),
            name: Some("Printer A".into())
        }]
    );
    let slots = c.active_slots(&printers[0]).unwrap();
    assert_eq!(
        slots.iter().map(|s| s.number).collect::<Vec<_>>(),
        [0, 1, 1000, 1034]
    );
    assert_eq!(slots[0].kind, SlotKind::Tray);
    assert_eq!(slots[0].spool.as_ref().unwrap().title, "SUNLU White");
    assert_eq!(slots[2].kind, SlotKind::External);
    assert!(slots[2].spool.is_none());
    assert!(!slots[3].active);
    // FilaMan's default mapping: the third filament lands on the external spool.
    assert_eq!(
        crate::default_slot_map(&slots, 3),
        vec![Some(0), Some(1), Some(1000)]
    );
    assert!(matches!(
        c.active_slots(&PrinterRef {
            id: "x".into(),
            name: None
        })
        .unwrap_err(),
        Error::Other(_)
    ));
}

fn job() -> PrintJob {
    PrintJob {
        name: "benchy".into(),
        printer: Some(PrinterRef {
            id: "4".into(),
            name: None,
        }),
        slicer: "Mica Slicer".into(),
        slicer_version: Some("0.0.6".into()),
        time_s: Some(5400),
        filaments: vec![
            crate::FilamentUse {
                index: 0,
                weight_g: Some(12.3456),
                length_mm: Some(4123.456),
                material: Some("PLA".into()),
                colour: Some(Colour {
                    hex: "#FFFFFF".into(),
                    name: None,
                }),
            },
            crate::FilamentUse {
                index: 1,
                weight_g: Some(0.0),
                length_mm: None,
                material: None,
                colour: None,
            },
            crate::FilamentUse {
                index: 2,
                weight_g: Some(1.5),
                length_mm: None,
                material: None,
                colour: None,
            },
            crate::FilamentUse {
                index: 3,
                weight_g: Some(2.5),
                length_mm: None,
                material: None,
                colour: None,
            },
        ],
        slot_map: Some(vec![(0, 0), (2, 6)]),
    }
}

#[test]
fn a_job_is_sent_the_way_slicer_link_expects_and_matched_back() {
    let fake = Fake::start(Box::new(|r| match (r.method.as_str(), r.path.as_str()) {
        ("POST", "/api/v1/slicer-link/jobs") => (
            201,
            json!({"job_id": 41, "latest_script_version": "1.2.0", "update_available": false,
            "mapping": [
             {"index": 0, "slot_no": 0, "spool_id": 7, "reason": null, "material": "PLA", "color_hex": "#FFFFFF"},
             {"index": 2, "slot_no": 6, "spool_id": null, "reason": "slot_empty"},
             {"index": 3, "slot_no": null, "spool_id": null, "reason": "no_slot"}
            ]}),
        ),
        ("GET", "/api/v1/spools/7") => (200, spool_json(7, "PLA Basic White")),
        _ => (404, json!({})),
    }));
    let logged = fake.client().log_print_job(&job()).unwrap();
    assert_eq!(logged.id, "41");
    assert!(logged.needs_confirmation);
    assert!(
        matches!(&logged.matches[0], (0, JobMatch::Spool(s)) if s.id == "7" && s.title == "eSUN PLA Basic White")
    );
    assert_eq!(logged.matches[1], (2, JobMatch::SlotEmpty));
    assert_eq!(logged.matches[2], (3, JobMatch::NoSlot));

    let post = fake
        .requests()
        .into_iter()
        .find(|r| r.method == "POST")
        .unwrap();
    let b = &post.body;
    assert_eq!(b["printer_id"], 4);
    assert_eq!(b["job_name"], "benchy");
    assert_eq!(b["slicer"], "Mica Slicer");
    assert_eq!(b["slicer_version"], "0.0.6");
    assert_eq!(b["print_time_s"], 5400);
    assert_eq!(b["script_version"], "mica-1");
    assert_eq!(b["slot_map"], json!({"0": 0, "2": 6}));
    // 0 g filaments are left out, the rest are rounded.
    let sent: Vec<_> = b["filaments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["index"].as_i64().unwrap())
        .collect();
    assert_eq!(sent, [0, 2, 3]);
    assert_eq!(b["filaments"][0]["weight_g"], 12.346);
    assert_eq!(b["filaments"][0]["length_mm"], 4123.5);
    assert_eq!(b["filaments"][0]["material"], "PLA");
    assert_eq!(b["filaments"][0]["color_hex"], "#FFFFFF");
}

#[test]
fn a_job_needs_a_printer_and_some_filament() {
    let fake = Fake::start(Box::new(|_| (500, json!({}))));
    let c = fake.client();
    let mut j = job();
    j.printer = None;
    assert!(
        c.log_print_job(&j)
            .unwrap_err()
            .to_string()
            .contains("printer")
    );
    let mut j = job();
    j.filaments.retain(|f| f.weight_g == Some(0.0));
    assert!(
        c.log_print_job(&j)
            .unwrap_err()
            .to_string()
            .contains("no filament")
    );
    // Nothing reached the server in either case.
    assert!(fake.requests().is_empty());
}

#[test]
fn plain_http_outside_the_local_network_is_refused_before_anything_is_sent() {
    let err = FilaMan::new("http://filaman.example.org", KEY, Timeouts::default()).unwrap_err();
    assert!(err.to_string().contains("https://"), "{err}");
    assert!(FilaMan::new("https://filaman.example.org", KEY, Timeouts::default()).is_ok());
    assert_eq!(
        FilaMan::new("http://192.168.0.5:8083", "  ", Timeouts::default()).unwrap_err(),
        Error::Unauthorized
    );
    assert!(FilaMan::new("http://192.168.0.5:8083", "uak.1.a b", Timeouts::default()).is_err());
}

#[test]
fn the_key_never_shows_in_debug_output_or_errors() {
    let fake = Fake::start(Box::new(|_| (401, json!({}))));
    let c = fake.client();
    assert!(!format!("{c:?}").contains("secret"));
    assert!(!c.test().unwrap_err().to_string().contains("secret"));
}

/// Read-only check against a real FilaMan. Needs `VELLUM_FILAMAN_URL` and `VELLUM_FILAMAN_KEY` in
/// the environment (never in a file); run with
/// `cargo test -p vellum-inventory live -- --ignored --nocapture`. Writes nothing.
#[test]
#[ignore = "talks to a real FilaMan"]
fn live_read_only() {
    let (Ok(url), Ok(key)) = (
        vellum_env::var("VELLUM_FILAMAN_URL"),
        vellum_env::var("VELLUM_FILAMAN_KEY"),
    ) else {
        panic!("set VELLUM_FILAMAN_URL and VELLUM_FILAMAN_KEY");
    };
    let c = FilaMan::new(&url, &key, Timeouts::default()).unwrap();
    let info = c.test().unwrap();
    println!("permissions: {:?}", info.permissions);
    println!(
        "can read spools {} printers {} log jobs {}",
        info.can_read_spools, info.can_read_printers, info.can_log_jobs
    );
    let spools = c.list_spools(&SpoolQuery::default()).unwrap();
    println!("{} spools", spools.len());
    for s in spools.iter().take(30) {
        println!(
            "  #{} {} [{}] {:?} g left, net {:?} g, {} colour(s), status {:?}",
            s.id,
            s.title(),
            s.material,
            s.remaining_g,
            s.net_weight_g,
            s.colours.len(),
            s.status
        );
    }
    if info.can_read_printers {
        for p in c.list_printers().unwrap() {
            let slots = c.active_slots(&p).unwrap();
            println!("printer {} {:?}: {} slots", p.id, p.name, slots.len());
            for s in slots {
                println!(
                    "  slot {} {:?} {:?} active={} -> {:?}",
                    s.number,
                    s.name,
                    s.kind,
                    s.active,
                    s.spool.map(|x| x.title)
                );
            }
        }
    }
}
