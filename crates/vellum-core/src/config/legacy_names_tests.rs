// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! Files written by Mica Slicer name Vellum's own options `mica_*` (VE-88): they are read as the
//! `vellum_*` option they became, and always written under the new name.

use super::*;

#[test]
fn old_option_names_read_as_the_new_ones() {
    let mut c = Config::defaults();
    c.set_raw("mica_slicing_rules", "orcaslicer").unwrap();
    assert_eq!(c.string("vellum_slicing_rules"), Some("orcaslicer"));
    assert!(c.get("mica_slicing_rules").is_none());
    c.set_raw("mica_brick_layers", "1").unwrap();
    assert_eq!(c.bool("vellum_brick_layers"), Some(true));
    c.set_raw("mica_texture_skin_scale", "6").unwrap();
    assert!(c.get("vellum_texture_skin_scale").is_some());
    // Nothing is stored under an old name, so nothing is written under one.
    assert!(c.values().all(|(k, _)| !k.starts_with("mica_")));
    assert!(c.extras().all(|(k, _)| !k.starts_with("mica_")));
}

#[test]
fn every_option_vellum_defines_has_its_old_name_mapped() {
    let own: Vec<&str> = option_defs()
        .keys()
        .copied()
        .filter(|k| k.starts_with("vellum_"))
        .collect();
    assert!(own.len() >= 35, "{}", own.len());
    for key in own {
        let old = format!("mica_{}", &key["vellum_".len()..]);
        assert_eq!(canonical_key(&old), key);
        assert_eq!(canonical_key(key), key);
    }
}

#[test]
fn only_defined_options_are_renamed() {
    // An old key that is not an option today stays as it is; so does every other key.
    assert_eq!(canonical_key("mica_not_an_option"), "mica_not_an_option");
    assert_eq!(canonical_key("layer_height"), "layer_height");
    // Saved metadata keys (not options) are renamed by prefix.
    assert_eq!(
        legacy_key("mica_override:layer_height"),
        "vellum_override:layer_height"
    );
    assert_eq!(legacy_key("mica_group"), "vellum_group");
    assert_eq!(legacy_key("plater_name"), "plater_name");
    assert!(is_own_key("mica_group") && is_own_key("vellum_group") && !is_own_key("bed_type"));
}

#[test]
fn the_identity_value_mica_is_vellum() {
    let mut c = Config::defaults();
    assert_eq!(c.string("vellum_gcode_identity"), Some("vellum"));
    c.set_raw("mica_gcode_identity", "mica").unwrap();
    assert_eq!(c.string("vellum_gcode_identity"), Some("vellum"));
    c.set_raw("vellum_gcode_identity", "orca_compatible")
        .unwrap();
    assert_eq!(c.string("vellum_gcode_identity"), Some("orca_compatible"));
    let e = c.set_raw("vellum_gcode_identity", "other").unwrap_err();
    assert!(
        e.reason.contains("vellum or orca_compatible"),
        "{}",
        e.reason
    );
}
