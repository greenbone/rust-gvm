// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! Regression coverage for GVMD task launch error classification.

use gvm_gmp::GmpServerErrorKind;

#[test]
fn classifies_only_known_maintenance_window_status_pairs() {
    // GVMD #3304 changed the text. Match both exact diagnostics, but do
    // not misclassify unrelated bad input or other numeric statuses.
    use GmpServerErrorKind::{InvalidInput, MaintenanceWindowActive, Unknown};
    let current = "Task cannot be started or resumed during the task owner's maintenance window";
    let legacy = "Task cannot be started or resumed in maintenance window";
    for message in [current, legacy] {
        assert_eq!(
            GmpServerErrorKind::classify(400, message),
            MaintenanceWindowActive
        );
        assert_eq!(GmpServerErrorKind::classify(500, message), Unknown);
        assert_eq!(
            GmpServerErrorKind::classify(400, &format!("Other failure: {message}")),
            InvalidInput
        );
    }
    assert_eq!(
        GmpServerErrorKind::classify(400, "No CA certificate"),
        InvalidInput
    );
}
