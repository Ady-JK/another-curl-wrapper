use super::*;
#[test]
fn default_is_split_and_falls_back_to_stacked_in_a_narrow_window() {
    let p = ViewPreferences::default();
    assert_eq!(p.effective_layout(1000.), PaneLayout::SideBySide);
    assert_eq!(p.effective_layout(640.), PaneLayout::Stacked);
    assert!(!p.keyboard_hints);
}
#[test]
fn collapsing_either_pane_always_leaves_the_other_visible() {
    let mut p = ViewPreferences::default();
    p.toggle_request();
    assert!(p.request_collapsed && !p.response_collapsed);
    p.toggle_response();
    assert!(!p.request_collapsed && p.response_collapsed);
    p.toggle_response();
    assert!(!p.request_collapsed && !p.response_collapsed);
}
#[test]
fn invalid_saved_sizes_and_collapsed_state_are_repaired() {
    let mut p = ViewPreferences {
        request_width: f32::NAN,
        request_collapsed: true,
        response_collapsed: true,
        ..Default::default()
    };
    p.sanitize();
    assert_eq!(p.request_width, 480.);
    assert!(!p.request_collapsed && !p.response_collapsed);
    assert_eq!(p.bounded_width(800.), 460.);
    assert_eq!(p.bounded_width(1200.), 480.);
    let restored: ViewPreferences = serde_json::from_str("{}").unwrap();
    assert_eq!(restored, ViewPreferences::default());
}

#[test]
fn recent_runs_collapse_roundtrips_without_losing_height() {
    let mut p = ViewPreferences::default();
    assert!(!p.history_collapsed);
    p.history_height = 230.;
    p.history_collapsed = true;
    let restored: ViewPreferences =
        serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(restored.history_collapsed);
    assert_eq!(restored.history_height, 230.);
}
