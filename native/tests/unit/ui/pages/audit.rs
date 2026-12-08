use super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn audit_filters_exports_and_explicit_local_clear_work_without_a_device() {
    let mut state = AppState::default();
    state.audit.push(crate::audit::log::AuditEntry {
        timestamp: "1".into(),
        operation: "fixture".into(),
        serial: None,
        details: "Succeeded".into(),
    });
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 1000.0))
        .build_ui_state(
            |ui, (view, state, commands): &mut (AuditView, AppState, Vec<Command>)| {
                view.show(ui, state, Palette::new(false), commands);
            },
            (
                AuditView {
                    export_path: "/fixture/audit.jsonl".into(),
                    ..Default::default()
                },
                state,
                Vec::new(),
            ),
        );
    harness.get_by_label("Succeeded").click();
    harness.run();
    harness.get_by_label("Export audit entries").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::ExportText { .. })
    ));
    harness.get_by_label("Refresh audit history").click();
    harness.run();
    assert!(matches!(harness.state().2.last(), Some(Command::Audit)));
    harness.get_by_label("Clear audit history").click();
    harness.run();
    harness.get_by_label("Keep audit history").click();
    harness.run();
    assert!(!harness.state().0.clear_pending);
    harness.get_by_label("Clear audit history").click();
    harness.run();
    harness.get_by_label("Confirm clear history").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::ClearAudit)
    ));
    harness.check_accessibility();
}
