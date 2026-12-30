// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! The filament manager's side of the My filaments window: the address and key of the manager
//! (FilaMan), Save, Test connection, Sync spools, Disconnect, and what the last attempt said.
//! The worker and the library merge live in `crate::inventory`; this file is the screen and the
//! per-frame pickup of a finished task.

use super::widgets;
use crate::app::App;
use crate::inventory::{self, Done, Status};
use crate::theme;
use eframe::egui;
use vellum_inventory::config;

/// A paragraph under the fields, lined up with them and wrapped inside the column.
fn aligned_note(ui: &mut egui::Ui, text: impl Into<String>, size: f32, colour: egui::Color32) {
    ui.horizontal_top(|ui| {
        ui.add_space(90.);
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 4.).max(120.));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .font(theme::sans(size))
                        .color(colour),
                )
                .wrap(),
            );
        });
    });
}

impl App {
    /// The right side of the My filaments window while "Filament manager" is chosen.
    pub(crate) fn my_filaments_manager(&mut self, ui: &mut egui::Ui) {
        let p = theme::of(ui);
        let busy = self.inventory.busy();
        ui.label(
            egui::RichText::new("Filament manager")
                .font(theme::semibold(18.))
                .color(p.text),
        );
        ui.add_space(4.);
        ui.label(
            egui::RichText::new(
                "Connect FilaMan to use your real spools: color, material and the weight left. \
                 Vellum only reads; it changes nothing in FilaMan.",
            )
            .font(theme::sans(13.))
            .color(p.muted),
        );
        ui.add_space(14.);

        let mut save = false;
        let mut test = false;
        let mut sync = false;
        let mut disconnect = false;
        ui.horizontal(|ui| {
            ui.add_sized(
                [86., widgets::CONTROL_H],
                egui::Label::new(
                    egui::RichText::new("Address")
                        .font(theme::sans(13.))
                        .color(p.label),
                ),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.inventory.url_edit)
                    .hint_text("http://filaman.local:8000 or https://…")
                    .font(theme::mono(13.))
                    .desired_width(300.),
            );
        });
        ui.add_space(6.);
        let saved_key = self.inventory.settings.keychain.is_some();
        ui.horizontal(|ui| {
            ui.add_sized(
                [86., widgets::CONTROL_H],
                egui::Label::new(
                    egui::RichText::new("API key")
                        .font(theme::sans(13.))
                        .color(p.label),
                ),
            );
            let hint = if saved_key && self.inventory.key_edit.is_empty() {
                "•••••••• saved; type to replace"
            } else {
                "paste the key from FilaMan's settings"
            };
            ui.add(
                egui::TextEdit::singleline(&mut self.inventory.key_edit)
                    .password(!self.my_filaments_ui.show_key)
                    .hint_text(hint)
                    .font(theme::mono(13.))
                    .desired_width(220.),
            );
            let label = if self.my_filaments_ui.show_key {
                "Hide"
            } else {
                "Show"
            };
            if widgets::button(ui, label, true).clicked() {
                self.my_filaments_ui.show_key = !self.my_filaments_ui.show_key;
            }
        });
        ui.add_space(4.);
        let store = self.inventory.secrets.clone();
        let (note, warn) = if store.available() {
            (
                format!(
                    "Saved in the {}; never written to inventory.toml. Create the key in FilaMan under Settings, API keys.",
                    store.label()
                ),
                false,
            )
        } else {
            (
                format!(
                    "The API key can't be kept safely here ({} is not available).",
                    store.label()
                ),
                true,
            )
        };
        aligned_note(ui, note, 11., if warn { p.warn_text } else { p.muted });
        let url = self.inventory.url_edit.trim();
        if url.starts_with("http://") && config::check_address(url).is_ok() {
            aligned_note(
                ui,
                "Plain http on your own network: the key is sent unencrypted. Use https if FilaMan is anywhere else.",
                11.,
                p.warn_text,
            );
        }
        ui.add_space(12.);
        ui.horizontal(|ui| {
            ui.add_space(90.);
            ui.add_enabled_ui(!busy, |ui| {
                if widgets::button(ui, "Save", true).clicked() {
                    save = true;
                }
                let ready = self.inventory.configured();
                ui.add_enabled_ui(ready, |ui| {
                    if widgets::button(ui, "Test connection", true).clicked() {
                        test = true;
                    }
                    if widgets::button(ui, "Sync spools", true).clicked() {
                        sync = true;
                    }
                    if widgets::button(ui, "Disconnect", true)
                        .on_hover_text("Forget the address and remove the key")
                        .clicked()
                    {
                        disconnect = true;
                    }
                });
            });
        });
        ui.add_space(10.);
        let (text, colour) = match &self.inventory.status {
            Status::Idle => (String::new(), p.muted),
            Status::Working(what) => (what.to_string(), p.muted),
            Status::Ok(t) => (t.clone(), p.text),
            Status::Failed(t) => (t.clone(), p.warn_text),
        };
        if !text.is_empty() {
            aligned_note(ui, text, 13., colour);
        }
        if let Some(w) = &self.inventory.warning {
            ui.add_space(6.);
            ui.label(
                egui::RichText::new(w)
                    .font(theme::sans(12.))
                    .color(p.warn_text),
            );
        }

        let ctx = ui.ctx().clone();
        if save {
            match self.inventory.save() {
                Ok(()) => self.inventory.status = Status::Ok("Saved.".into()),
                Err(e) => self.inventory.status = Status::Failed(e),
            }
        }
        if test || sync {
            // What was typed is what is tested.
            let edited = !self.inventory.key_edit.trim().is_empty()
                || self.inventory.url_edit.trim() != self.inventory.settings.url;
            if edited && let Err(e) = self.inventory.save() {
                self.inventory.status = Status::Failed(e);
                return;
            }
            let repaint = move || ctx.request_repaint();
            if test {
                self.inventory.start_test(repaint);
            } else {
                self.inventory.start_sync(repaint);
            }
        }
        if disconnect {
            self.inventory.status = match self.inventory.disconnect() {
                Ok(()) => {
                    Status::Ok("Disconnected. Your synced filaments stay in My filaments.".into())
                }
                Err(e) => Status::Failed(e),
            };
        }
    }

    /// Every frame: picks up a finished test or sync.
    pub(crate) fn inventory_frame(&mut self) {
        let Some(done) = self.inventory.poll() else {
            return;
        };
        match done {
            Done::Tested(Ok(info)) => {
                let mut missing = Vec::new();
                if !info.can_read_spools {
                    missing.push("spools:read");
                }
                if !info.can_read_printers {
                    missing.push("printers:read");
                }
                self.inventory.status = if !info.can_read_spools {
                    Status::Failed(
                        "Connected, but this key can't read spools. FilaMan keys act with the permissions of the user who made them: use a user that can read spools."
                            .into(),
                    )
                } else if !missing.is_empty() {
                    Status::Ok(format!(
                        "Connected. The key can read spools, but not printers ({}).",
                        missing.join(", ")
                    ))
                } else {
                    Status::Ok("Connected. The key can read spools and printers.".into())
                };
            }
            Done::Synced(Ok(spools)) => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let report = inventory::apply(&mut self.my_filaments, "FilaMan", &spools, now);
                for id in &report.new_ids {
                    let Some(f) = self.my_filaments.get(id) else {
                        continue;
                    };
                    let profile = self.suggest_filament_profile(&f.brand, &f.material);
                    if let Some(f) = self.my_filaments.list.iter_mut().find(|f| f.id == *id) {
                        f.profile = profile;
                    }
                }
                self.save_my_filaments();
                self.inventory.status = Status::Ok(report.summary());
                self.status = format!("{} from FilaMan", report.summary());
            }
            Done::Tested(Err(e)) | Done::Synced(Err(e)) => {
                self.inventory.status = Status::Failed(e.to_string());
            }
        }
    }
}
