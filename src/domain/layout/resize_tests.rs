use super::*;
#[test]
fn resizing_never_hides_the_neighbor_and_limits_follow_viewport() {
    assert_eq!(ResizeRegion::Sidebar.drag(256., 900., 900.), 520.);
    assert_eq!(ResizeRegion::RequestWidth.drag(480., 900., 900.), 560.);
    assert_eq!(ResizeRegion::RequestHeight.drag(300., 900., 700.), 492.);
    assert_eq!(ResizeRegion::CaptureWidth.drag(440., 900., 800.), 540.);
    assert_eq!(ResizeRegion::SettingsNav.drag(170., -900., 800.), 140.);
    assert_eq!(ResizeRegion::History.drag(160., 900., 600.), 460.);
    let ratio = ResizeRegion::KeyValue.drag(0.5, 900., 400.);
    assert!(ratio * 400. <= 336.01);
    for region in [
        ResizeRegion::Sidebar,
        ResizeRegion::RequestWidth,
        ResizeRegion::RequestHeight,
        ResizeRegion::CaptureWidth,
        ResizeRegion::CaptureHeight,
        ResizeRegion::SettingsNav,
        ResizeRegion::History,
        ResizeRegion::KeyValue,
    ] {
        assert!(region.drag(f32::NAN, f32::INFINITY, 800.).is_finite());
    }
}
#[test]
fn missing_or_invalid_saved_region_sizes_are_repaired() {
    let mut p: ViewPreferences = serde_json::from_str("{}").unwrap();
    assert_eq!(p.sidebar_width, 256.);
    assert_eq!(p.key_column_ratio, 0.5);
    p.sidebar_width = f32::NAN;
    p.capture_width = -20.;
    p.settings_nav_width = 1e20;
    p.history_height = f32::INFINITY;
    p.key_column_ratio = -1.;
    p.sanitize();
    assert_eq!(p.sidebar_width, 256.);
    assert_eq!(p.capture_width, 240.);
    assert_eq!(p.settings_nav_width, 300.);
    assert_eq!(p.history_height, 160.);
    assert!(p.key_column_ratio > 0.);
}

#[test]
fn flow_inspector_resize_keeps_room_for_the_hop_list_and_restores_defaults() {
    let old: ViewPreferences = serde_json::from_str("{}").unwrap();
    assert_eq!(old.flow_detail_height, 200.);
    assert!(ResizeRegion::FlowDetails.bounded(1000., 400.) <= 200.);
    assert!(ResizeRegion::FlowDetails.drag(200., -999., 500.) > 0.);
    let mut prefs = ViewPreferences {
        flow_detail_height: f32::NAN,
        ..Default::default()
    };
    prefs.sanitize();
    assert_eq!(prefs.flow_detail_height, 200.);
    assert_eq!(ResizeRegion::FlowDetails.default_value(), 200.);
}
