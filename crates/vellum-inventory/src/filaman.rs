// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! The FilaMan provider (<https://github.com/Fire-Devils/filaman-system>, MIT): spools, printers
//! and slots read over its REST API (`/api/v1`), and print jobs recorded through its slicer
//! endpoint (`/api/v1/slicer-link/jobs`), which opens a job the user confirms in FilaMan when the
//! print is done.
//!
//! Auth is an API key in `Authorization: ApiKey uak.<id>.<secret>`; Vellum needs `spools:read`,
//! `printers:read` and `print_jobs:create`. Answers are read field by field, tolerant of what is
//! missing and deaf to what is new: FilaMan changes quickly and its answers are large.
//! Environment proxies are ignored on purpose, as for printers.

use crate::{
    Colour, Cost, Error, FilamentProvider, JobMatch, LoggedJob, MultiColour, PrintJob, PrinterRef,
    ProviderInfo, Range, Slot, SlotKind, Spool, SpoolQuery, SpoolRef, config,
};
use serde_json::{Value, json};
use std::fmt;
use std::time::Duration;
use ureq::Agent;

/// Spools asked for per page (FilaMan's maximum).
const PAGE_SIZE: u32 = 200;
/// Pages followed at most: 10,000 spools.
const MAX_PAGES: u32 = 50;
/// Sent as `script_version`: tells FilaMan which kind of client logged the job.
const CLIENT_VERSION: &str = "mica-1";

#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    pub connect: Duration,
    pub request: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            connect: Duration::from_secs(5),
            request: Duration::from_secs(20),
        }
    }
}

pub struct FilaMan {
    base: String,
    key: String,
    agent: Agent,
}

impl fmt::Debug for FilaMan {
    /// Never shows the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilaMan")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl FilaMan {
    /// `url` is the base address (see [`config::check_address`]); `api_key` the whole
    /// `uak.<id>.<secret>` string.
    pub fn new(url: &str, api_key: &str, timeouts: Timeouts) -> Result<Self, Error> {
        config::check_address(url).map_err(|e| Error::Other(e.replace("inventory.toml: ", "")))?;
        let key = api_key.trim();
        if key.is_empty() {
            return Err(Error::Unauthorized);
        }
        if key.chars().any(|c| c.is_control() || c == ' ') {
            return Err(Error::Other(
                "The API key has spaces or line breaks in it.".into(),
            ));
        }
        let agent: Agent = Agent::config_builder()
            .timeout_connect(Some(timeouts.connect))
            .timeout_global(Some(timeouts.request))
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .into();
        Ok(FilaMan {
            base: url.trim().trim_end_matches('/').to_string(),
            key: key.to_string(),
            agent,
        })
    }

    fn get(&self, path: &str, query: &[(&str, String)], permission: &str) -> Result<Value, Error> {
        let mut request = self
            .agent
            .get(format!("{}{path}", self.base))
            .header("Authorization", format!("ApiKey {}", self.key))
            .header("Accept", "application/json");
        for (k, v) in query {
            request = request.query(k, v);
        }
        let response = request.call().map_err(network_error)?;
        read(response, permission)
    }

    fn post(&self, path: &str, body: &Value, permission: &str) -> Result<Value, Error> {
        let response = self
            .agent
            .post(format!("{}{path}", self.base))
            .header("Authorization", format!("ApiKey {}", self.key))
            .header("Accept", "application/json")
            .send_json(body)
            .map_err(network_error)?;
        read(response, permission)
    }

    /// Status key by status id ("new", "opened", …); empty when FilaMan won't say.
    fn statuses(&self) -> Vec<(i64, String)> {
        let Ok(v) = self.get("/api/v1/spools/statuses", &[], "spools:read") else {
            return Vec::new();
        };
        v.as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|s| Some((s["id"].as_i64()?, s["key"].as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn spool_title(&self, id: i64) -> Option<String> {
        let v = self
            .get(&format!("/api/v1/spools/{id}"), &[], "spools:read")
            .ok()?;
        let spool = spool_from(&v, &[])?;
        Some(spool.title())
    }
}

impl FilamentProvider for FilaMan {
    fn name(&self) -> &str {
        "FilaMan"
    }

    fn test(&self) -> Result<ProviderInfo, Error> {
        let me = self.get("/api/v1/me", &[], "")?;
        let permissions: Vec<String> = me["permissions"]
            .as_array()
            .map(|p| {
                p.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let admin = me["is_superadmin"].as_bool().unwrap_or(false);
        let has = |p: &str| admin || permissions.iter().any(|x| x == p);
        Ok(ProviderInfo {
            version: None,
            can_read_spools: has("spools:read"),
            can_read_printers: has("printers:read"),
            can_log_jobs: has("print_jobs:create"),
            permissions,
        })
    }

    fn list_spools(&self, query: &SpoolQuery) -> Result<Vec<Spool>, Error> {
        let statuses = self.statuses();
        let mut out = Vec::new();
        for page in 1..=MAX_PAGES {
            let mut params = vec![
                ("page", page.to_string()),
                ("page_size", PAGE_SIZE.to_string()),
                ("sort_by", "id".into()),
                ("sort_order", "asc".into()),
            ];
            if query.include_archived {
                params.push(("include_archived", "true".into()));
            }
            for material in &query.materials {
                params.push(("type", material.clone()));
            }
            if let Some(text) = query.search.as_deref().filter(|t| !t.trim().is_empty()) {
                params.push(("search", text.trim().chars().take(200).collect()));
            }
            let v = self.get("/api/v1/spools", &params, "spools:read")?;
            let items = v["items"]
                .as_array()
                .ok_or_else(|| Error::BadData("the spool list has no items".into()))?;
            for item in items {
                if let Some(spool) = spool_from(item, &statuses) {
                    out.push(spool);
                }
            }
            let total = v["total"].as_u64().unwrap_or(0) as usize;
            if items.is_empty() || out.len() >= total {
                break;
            }
        }
        Ok(out)
    }

    fn list_printers(&self) -> Result<Vec<PrinterRef>, Error> {
        let v = self.get(
            "/api/v1/printers",
            &[("page_size", PAGE_SIZE.to_string())],
            "printers:read",
        )?;
        let items = v["items"]
            .as_array()
            .ok_or_else(|| Error::BadData("the printer list has no items".into()))?;
        Ok(items
            .iter()
            .filter(|p| p["is_active"].as_bool().unwrap_or(true))
            .filter_map(|p| {
                Some(PrinterRef {
                    id: p["id"].as_i64()?.to_string(),
                    name: p["name"].as_str().map(String::from),
                })
            })
            .collect())
    }

    fn active_slots(&self, printer: &PrinterRef) -> Result<Vec<Slot>, Error> {
        let id: u32 = printer
            .id
            .parse()
            .map_err(|_| Error::Other(format!("{} is not a FilaMan printer id", printer.id)))?;
        let v = self.get(
            &format!("/api/v1/printers/{id}/slots"),
            &[],
            "printers:read",
        )?;
        let list = v
            .as_array()
            .ok_or_else(|| Error::BadData("the slot list is not a list".into()))?;
        let mut slots: Vec<Slot> = list.iter().filter_map(slot_from).collect();
        slots.sort_by_key(|s| s.number);
        Ok(slots)
    }

    fn log_print_job(&self, job: &PrintJob) -> Result<LoggedJob, Error> {
        let printer = job.printer.as_ref().ok_or_else(|| {
            Error::Other("Choose which FilaMan printer this print is for.".into())
        })?;
        let printer_id: u32 = printer
            .id
            .parse()
            .map_err(|_| Error::Other(format!("{} is not a FilaMan printer id", printer.id)))?;
        let filaments: Vec<Value> = job
            .filaments
            .iter()
            .filter(|f| f.weight_g.unwrap_or(0.0) > 0.0 || f.length_mm.unwrap_or(0.0) > 0.0)
            .map(|f| {
                let mut o = json!({ "index": f.index });
                if let Some(w) = f.weight_g {
                    o["weight_g"] = json!(round(w, 3));
                }
                if let Some(l) = f.length_mm {
                    o["length_mm"] = json!(round(l, 1));
                }
                if let Some(m) = &f.material {
                    o["material"] = json!(m);
                }
                if let Some(c) = &f.colour {
                    o["color_hex"] = json!(c.hex);
                }
                o
            })
            .collect();
        if filaments.is_empty() {
            return Err(Error::Other(
                "This print uses no filament, so there is nothing to record.".into(),
            ));
        }
        let mut body = json!({
            "printer_id": printer_id,
            "job_name": job.name.chars().take(255).collect::<String>(),
            "slicer": job.slicer.chars().take(50).collect::<String>(),
            "filaments": filaments,
            "script_version": CLIENT_VERSION,
        });
        if let Some(v) = &job.slicer_version {
            body["slicer_version"] = json!(v.chars().take(50).collect::<String>());
        }
        if let Some(t) = job.time_s {
            body["print_time_s"] = json!(t);
        }
        if let Some(map) = &job.slot_map {
            let mut m = serde_json::Map::new();
            for (index, slot) in map {
                m.insert(index.to_string(), json!(slot));
            }
            body["slot_map"] = Value::Object(m);
        }
        let v = self.post("/api/v1/slicer-link/jobs", &body, "print_jobs:create")?;
        let id = id_string(&v["job_id"])
            .ok_or_else(|| Error::BadData("the job answer has no job_id".into()))?;
        let mut matches = Vec::new();
        for m in v["mapping"].as_array().into_iter().flatten() {
            let Some(index) = m["index"].as_u64() else {
                continue;
            };
            let matched = match (m["reason"].as_str(), id_string(&m["spool_id"])) {
                (Some("no_slot"), _) => JobMatch::NoSlot,
                (Some("slot_empty"), _) => JobMatch::SlotEmpty,
                (_, Some(spool)) => {
                    let title = spool
                        .parse::<i64>()
                        .ok()
                        .and_then(|n| self.spool_title(n))
                        .unwrap_or_else(|| format!("spool {spool}"));
                    JobMatch::Spool(SpoolRef {
                        id: spool,
                        title,
                        material: m["material"].as_str().map(String::from),
                        colour: m["color_hex"].as_str().map(|hex| Colour {
                            hex: hex.to_string(),
                            name: None,
                        }),
                    })
                }
                (_, None) => JobMatch::SlotEmpty,
            };
            matches.push((index as usize, matched));
        }
        Ok(LoggedJob {
            id,
            needs_confirmation: true,
            matches,
        })
    }
}

fn round(x: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    (x * f).round() / f
}

fn id_string(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

fn range(v: &Value) -> Option<Range> {
    Some(Range {
        min: number(&v["min"])?,
        max: number(&v["max"])?,
    })
}

/// One FilaMan spool as Vellum's [`Spool`]; `None` when it has no id.
fn spool_from(v: &Value, statuses: &[(i64, String)]) -> Option<Spool> {
    let id = id_string(&v["id"])?;
    let f = &v["filament"];
    let mut colours: Vec<(i64, Colour)> = f["colors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let hex = c["color"]["hex_code"].as_str()?;
            let name = c["display_name_override"]
                .as_str()
                .or_else(|| c["color"]["name"].as_str())
                .map(String::from);
            Some((
                c["position"].as_i64().unwrap_or(0),
                Colour {
                    hex: hex.to_string(),
                    name,
                },
            ))
        })
        .collect();
    colours.sort_by_key(|(position, _)| *position);
    let multi = if f["color_mode"].as_str().unwrap_or("single") == "single" {
        None
    } else {
        let style = f["multi_color_style"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase();
        if style.contains("long") || style.contains("gradient") {
            Some(MultiColour::Longitudinal)
        } else {
            Some(MultiColour::Coaxial)
        }
    };
    let initial = number(&v["initial_total_weight_g"]);
    let empty = number(&v["empty_spool_weight_g"]);
    let net = match (initial, empty) {
        (Some(i), Some(e)) if i > e => Some(i - e),
        _ => number(&f["raw_material_weight_g"]),
    };
    let status = v["status_id"]
        .as_i64()
        .and_then(|id| statuses.iter().find(|(s, _)| *s == id))
        .map(|(_, key)| key.clone());
    let archived = !v["archived_at"].is_null() || status.as_deref() == Some("archived");
    Some(Spool {
        id,
        vendor: f["manufacturer"]["name"].as_str().unwrap_or("").to_string(),
        name: f["designation"].as_str().unwrap_or("").to_string(),
        material: f["material_type"].as_str().unwrap_or("").to_string(),
        subtype: f["material_subgroup"].as_str().map(String::from),
        colours: colours.into_iter().map(|(_, c)| c).collect(),
        multi,
        diameter_mm: number(&f["diameter_mm"]),
        density: number(&f["density_g_cm3"]),
        remaining_g: number(&v["remaining_weight_g"]),
        net_weight_g: net,
        cost: Cost {
            spool_price: number(&v["purchase_price"]),
            list_price: number(&f["price"]),
            currency: f["price_currency"].as_str().map(String::from),
        },
        nozzle_c: range(&f["extruder_temp_range_c"]),
        bed_c: range(&f["bed_temp_range_c"]),
        archived,
        status,
    })
}

fn slot_from(v: &Value) -> Option<Slot> {
    let number = v["slot_no"].as_i64()?;
    let kind = match v["custom_fields"]["slot_kind"].as_str() {
        Some("tray") => SlotKind::Tray,
        Some("external") => SlotKind::External,
        Some("toolhead") => SlotKind::Toolhead,
        _ => SlotKind::Other,
    };
    let a = &v["assignment"];
    let spool = if a["present"].as_bool().unwrap_or(false) {
        id_string(&a["spool_id"]).map(|id| SpoolRef {
            id,
            title: a["spool_name"].as_str().unwrap_or("").to_string(),
            material: a["material_type"].as_str().map(String::from),
            colour: a["color_hex"].as_str().map(|hex| Colour {
                hex: hex.to_string(),
                name: a["color_name"].as_str().map(String::from),
            }),
        })
    } else {
        None
    };
    Some(Slot {
        number,
        name: v["name"].as_str().map(String::from),
        kind,
        active: v["is_active"].as_bool().unwrap_or(true),
        spool,
    })
}

/// A transport failure, worded for a person. Never includes the key (it is only in a header).
fn network_error(e: ureq::Error) -> Error {
    match e {
        ureq::Error::Timeout(_) => Error::Unreachable("the request timed out".into()),
        ureq::Error::HostNotFound => Error::Unreachable("the host name was not found".into()),
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => Error::Unreachable(
            "the connection failed. Is it running and is the address right?".into(),
        ),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => Error::Unreachable(
            "the secure connection could not be set up (certificate or TLS problem)".into(),
        ),
        _ => Error::BadData("the answer was not valid HTTP".into()),
    }
}

/// Status → typed error; a JSON body otherwise. `permission` names the key permission a 403
/// most likely means ("" when unknown).
fn read(mut response: ureq::http::Response<ureq::Body>, permission: &str) -> Result<Value, Error> {
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| Error::Unreachable("the answer was cut off".into()))?;
    let json: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    match status {
        200..=299 => {
            if json.is_null() {
                Err(Error::BadData(
                    "the answer is not JSON. Is this the address of FilaMan?".into(),
                ))
            } else {
                Ok(json)
            }
        }
        401 => Err(Error::Unauthorized),
        403 => Err(Error::Forbidden(if permission.is_empty() {
            "required".into()
        } else {
            permission.into()
        })),
        404 => Err(Error::Incompatible(
            "that address has no FilaMan API (404). Check the address, and that FilaMan is up to date.".into(),
        )),
        _ => {
            let detail = &json["detail"];
            let message = detail["message"]
                .as_str()
                .or_else(|| detail.as_str())
                .or_else(|| json["error"]["message"].as_str());
            Err(Error::Other(match message {
                Some(m) => format!("FilaMan says: {m}"),
                None => format!("FilaMan answered with an error (HTTP {status})."),
            }))
        }
    }
}

#[cfg(test)]
mod tests;
