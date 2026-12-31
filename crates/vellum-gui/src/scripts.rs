// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! Post-processing scripts in the app: which of a plate's scripts may run when its G-code is
//! exported or uploaded, and the prompt for scripts a project carries.
//!
//! The scripts of the user's own presets and edits run. A 3MF project can carry scripts of its
//! own (one downloaded from the web can hold any command), so those run only after the user
//! has seen the exact commands and agreed: the approval is remembered for that exact list in
//! the preferences (`approved_scripts`), a refusal for this session. Until the user decides,
//! the delivery that asked stops; the prompt says to repeat it. `vellum slice` has the same
//! rule (`vellum_cli::post_process`, `--allow-project-scripts`).

use crate::app::App;
use eframe::egui;
use std::collections::BTreeSet;
use std::sync::Arc;
use vellum_core::config::Config;

/// The app's script state: the open prompt and the lists the user refused this session.
#[derive(Default)]
pub struct State {
    pub prompt: Option<Prompt>,
    /// Fingerprints of the project script lists the user chose not to run (until Vellum closes).
    pub denied: BTreeSet<String>,
}

/// The commands a project wants to run, shown for approval.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub scripts: Vec<String>,
    pub fingerprint: String,
}

/// What a delivery of one plate does about scripts.
pub enum Decision {
    /// No scripts.
    Nothing,
    /// Run these (the plate's settings): the user's own, or a project's the user approved.
    Run(Arc<Config>),
    /// The project's scripts, refused this session: deliver without them.
    Skip,
    /// The project's scripts, not decided yet.
    Ask(Prompt),
}

impl App {
    /// What exporting or uploading plate `plate` does about its post-processing scripts.
    pub(crate) fn script_decision(&self, plate: usize) -> Decision {
        let Ok(config) = self.plate_config(plate) else {
            return Decision::Nothing;
        };
        let scripts = vellum_postprocess::scripts(&config);
        if scripts.is_empty() {
            return Decision::Nothing;
        }
        if !self.scripts_from_project(plate, &scripts) {
            return Decision::Run(Arc::new(config));
        }
        let fingerprint = vellum_postprocess::fingerprint(&scripts);
        if self.prefs.approved_scripts.contains(&fingerprint) {
            Decision::Run(Arc::new(config))
        } else if self.scripts.denied.contains(&fingerprint) {
            Decision::Skip
        } else {
            Decision::Ask(Prompt {
                scripts,
                fingerprint,
            })
        }
    }

    /// The settings to run plate `plate`'s scripts with, or `None` when there are none or the
    /// project's were not approved.
    pub(crate) fn script_config(&self, plate: usize) -> Option<Arc<Config>> {
        match self.script_decision(plate) {
            Decision::Run(config) => Some(config),
            _ => None,
        }
    }

    /// Whether the plates' deliveries may go on: `false` when a project's scripts still wait
    /// for an answer (the prompt is open now and the caller stops; the user repeats the action).
    pub(crate) fn scripts_ready(&mut self, plates: impl IntoIterator<Item = usize>) -> bool {
        for plate in plates {
            if let Decision::Ask(prompt) = self.script_decision(plate) {
                self.scripts.prompt = Some(prompt);
                return false;
            }
        }
        true
    }

    /// Whether the scripts of plate `plate` are only the project's: not edited in the app, not
    /// set for the plate, and exactly the ones its embedded settings name.
    fn scripts_from_project(&self, plate: usize, scripts: &[String]) -> bool {
        const KEY: &str = "post_process";
        !self.overlays.print.contains_key(KEY)
            && !self
                .plates
                .plate(plate)
                .overrides
                .iter()
                .any(|(k, _)| k == KEY)
            && vellum_postprocess::scripts(&self.overlays.project.process) == scripts
    }

    /// The approval window: the commands, then Run them / Don't run / Cancel.
    pub(crate) fn scripts_prompt(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.scripts.prompt.clone() else {
            return;
        };
        let p = crate::theme::of_ctx(ctx);
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("project-scripts")).show(ctx, |ui| {
            ui.set_width(480.);
            ui.add_space(4.);
            ui.label(
                egui::RichText::new("This project runs commands when you export")
                    .font(crate::theme::semibold(14.))
                    .color(p.text),
            );
            ui.add_space(4.);
            ui.label(
                egui::RichText::new(
                    "Its post-processing scripts run on your computer each time you export \
                     or send the G-code. Only run them if you trust where this project \
                     came from.",
                )
                .font(crate::theme::sans(12.))
                .color(p.muted_alt),
            );
            ui.add_space(8.);
            egui::ScrollArea::vertical()
                .max_height(180.)
                .show(ui, |ui| {
                    for script in &prompt.scripts {
                        ui.label(
                            egui::RichText::new(script)
                                .font(crate::theme::mono(12.))
                                .color(p.text),
                        );
                    }
                });
            ui.add_space(8.);
            ui.label(
                egui::RichText::new("After you choose, export or send again.")
                    .font(crate::theme::sans(12.))
                    .color(p.muted_alt),
            );
            ui.add_space(12.);
            ui.horizontal(|ui| {
                if crate::panels::widgets::button(ui, "Don't run them", true).clicked() {
                    choice = Some("skip");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::panels::widgets::primary_button(ui, "Run them", true).clicked() {
                        choice = Some("run");
                    }
                    if crate::panels::widgets::button(ui, "Cancel", true).clicked() {
                        choice = Some("cancel");
                    }
                });
            });
            ui.add_space(4.);
        });
        match choice {
            Some("run") => {
                self.scripts.prompt = None;
                if !self.prefs.approved_scripts.contains(&prompt.fingerprint) {
                    self.prefs.approved_scripts.push(prompt.fingerprint);
                    self.prefs_dirty = true;
                    self.save_prefs();
                }
            }
            Some("skip") => {
                self.scripts.prompt = None;
                self.scripts.denied.insert(prompt.fingerprint);
            }
            Some(_) => self.scripts.prompt = None,
            None => {}
        }
    }
}
