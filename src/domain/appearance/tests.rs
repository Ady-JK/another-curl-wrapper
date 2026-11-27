use super::*;
#[test]
fn old_preferences_keep_graphite_and_system_font_and_sizes_are_bounded() {
    let mut p: AppearancePreferences = serde_json::from_str("{}").unwrap();
    assert_eq!(p.theme, ThemeMode::Dark);
    assert!(!p.theme.is_light(true));
    p.interface_size = f32::NAN;
    p.editor_size = 900.;
    p.interface_font = "bad\nfont".into();
    p.editor_font = Some(" ".into());
    p.sanitize();
    assert_eq!(p.interface_size, 16.);
    assert_eq!(p.editor_size, 26.);
    assert_eq!(p.interface_font, ".SystemUIFont");
    assert!(p.editor_font.is_none());
    assert!(ThemeMode::System.is_light(true));
    assert!(!ThemeMode::System.is_light(false));
    assert!(ThemeMode::Light.is_light(false));
}
#[test]
fn font_choices_and_theme_roundtrip_without_changing_layout_preferences() {
    let p = AppearancePreferences {
        theme: ThemeMode::Light,
        interface_font: "Installed UI Font".into(),
        editor_font: Some("Installed Mono".into()),
        interface_size: 18.,
        editor_size: 15.,
        ..Default::default()
    };
    let saved = serde_json::to_vec(&p).unwrap();
    assert_eq!(
        serde_json::from_slice::<AppearancePreferences>(&saved).unwrap(),
        p
    );
    assert!(valid_font_name("A Unicode Font 字体"));
    assert!(!valid_font_name(&"x".repeat(161)));
}

#[test]
fn motion_and_transparency_defaults_and_choices_roundtrip() {
    let old: AppearancePreferences = serde_json::from_str("{}").unwrap();
    assert!(!old.reduced_motion && old.transparency);
    let p = AppearancePreferences {
        reduced_motion: true,
        transparency: false,
        ..old
    };
    let restored: AppearancePreferences =
        serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(restored.reduced_motion && !restored.transparency);
}
