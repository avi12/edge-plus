use crate::platform::settings::*;

#[test]
fn a_relinked_theme_keeps_its_place_and_slots() {
    let entry = |id: &str, origin: &str| ThemeEntry {
        id: id.to_owned(),
        name: "Dusk".to_owned(),
        source: ThemeSource::Local,
        origin: origin.to_owned(),
    };
    let mut theming = Theming {
        themes: vec![entry("old", r"C:\old"), entry("other", r"C:\other")],
        light: "old".to_owned(),
        order: vec!["other".to_owned(), "old".to_owned()],
        ..Theming::default()
    };
    theming.relink("old", entry("new", r"C:\new"));
    assert_eq!("new", theming.themes[0].id, "same position");
    assert_eq!(r"C:\new", theming.themes[0].origin);
    assert_eq!("new", theming.light, "the slot follows");
    assert_eq!(vec!["other", "new"], theming.order, "the order follows");
}

#[test]
fn a_byte_order_mark_is_read_past() {
    assert!(!Settings::parse("\u{feff}{\"autoInject\":false}").is_auto_inject_enabled);
}

// A file from before the switch existed checks for updates.
#[test]
fn auto_update_defaults_on_and_is_saved_camel_case() {
    assert!(Settings::default().is_auto_update_enabled);
    assert!(Settings::parse(r#"{"autoInject":true}"#).is_auto_update_enabled);
    assert!(!Settings::parse(r#"{"autoUpdate":false}"#).is_auto_update_enabled);
    let json = Settings {
        is_auto_update_enabled: false,
        ..Settings::default()
    }
    .to_json();
    assert!(json.contains("\"autoUpdate\": false"));
    assert!(!Settings::parse(&json).is_auto_update_enabled);
}

// A file from before the switch existed keeps the old behaviour: inject.
#[test]
fn auto_inject_defaults_on_and_is_saved_camel_case() {
    assert!(Settings::default().is_auto_inject_enabled);
    assert!(Settings::parse(r#"{"features":{"nativeSplit":true}}"#).is_auto_inject_enabled);
    assert!(!Settings::parse(r#"{"autoInject":false}"#).is_auto_inject_enabled);
    let json = Settings {
        is_auto_inject_enabled: false,
        ..Settings::default()
    }
    .to_json();
    assert!(json.contains("\"autoInject\": false"));
    assert!(!Settings::parse(&json).is_auto_inject_enabled);
}

// The reading themes are picked in reading mode itself, so the old
// "readingMode" object is read past and never written.
#[test]
fn reading_mode_is_only_its_switch() {
    assert!(!Settings::default().features.is_reading_theme_enabled);
    let loaded = Settings::parse(
        r#"{"features":{"readingTheme":true},"readingMode":{"light":"skyBlue","dark":"darkGrey"}}"#,
    );
    assert!(loaded.features.is_reading_theme_enabled);
    let json = loaded.to_json();
    assert!(json.contains("\"readingTheme\": true"));
    assert!(!json.contains("readingMode"));
}

#[test]
fn defaults_are_split_and_cyberpunk_skin_on_the_rest_off() {
    let settings = Settings::default();
    for feature in Feature::ALL {
        let is_expected_on = matches!(feature, Feature::NativeSplit | Feature::CyberpunkSkin);
        assert_eq!(
            is_expected_on,
            settings.features.is_on(feature),
            "{feature:?}"
        );
    }
    assert!(settings.features.needs_dll());
}

#[test]
fn a_file_from_the_gemini_days_still_loads() {
    let settings = Settings::parse(
        r#"{"features":{"nativeSplit":false,"assistant":"gemini","enhancedFind":true}}"#,
    );
    assert!(!settings.features.is_native_split_enabled);
    assert!(settings.features.is_enhanced_find_enabled);
    assert_eq!("", settings.theming.light);
}

// The shape the earlier panels wrote.
#[test]
fn an_existing_file_loads() {
    let text = r#"
        {
          "features": { "nativeSplit": true, "theming": true, "quietDevMode": false,
                        "protocolHandlers": true, "enhancedFind": false,
                        "webUiFollowsTheme": true, "livePreview": false },
          "theming": {
            "themes": [ { "id": "abc", "name": "Dusk", "source": "store", "origin": "https://x" },
                        { "id": "def", "name": "Mine", "source": "local", "origin": "C:\\t" } ],
            "light": "abc", "dark": "def"
          },
          "lastEdgeBuild": "155.0.4283.62"
        }"#;
    let settings = Settings::parse(text);
    assert!(settings.features.is_theming_enabled && settings.features.is_protocol_handlers_enabled);
    assert!(
        !settings.features.is_google_voices_enabled
            && !settings.features.is_claude_voices_enabled
            && !settings.features.is_chatgpt_voices_enabled
            && !settings.features.is_audio_output_enabled
            && !settings.features.is_voices_by_language_enabled,
        "a switch newer than the file is off"
    );
    assert_eq!(2, settings.theming.themes.len());
    assert_eq!(ThemeSource::Store, settings.theming.themes[0].source);
    assert_eq!(ThemeSource::Local, settings.theming.themes[1].source);
    assert_eq!(r"C:\t", settings.theming.themes[1].origin);
    assert_eq!("def", settings.theming.dark);
    assert_eq!(Some("155.0.4283.62"), settings.last_edge_build.as_deref());
}

#[test]
fn writes_the_existing_shape() {
    let mut settings = Settings::default();
    settings.theming.add_or_replace(ThemeEntry {
        id: "abc".into(),
        name: "Dusk".into(),
        source: ThemeSource::Local,
        origin: "o".into(),
    });
    let json = settings.to_json();
    for key in [
        "\"features\"",
        "\"nativeSplit\"",
        "\"webUiFollowsTheme\"",
        "\"livePreview\"",
        "\"tabSpine\"",
        "\"googleVoices\": false",
        "\"claudeVoices\": false",
        "\"chatgptVoices\": false",
        "\"audioOutput\": false",
        "\"voicesByLanguage\": false",
        "\"theming\"",
        "\"themes\"",
        "\"source\": \"local\"",
        "\"lastEdgeBuild\"",
    ] {
        assert!(json.contains(key), "the file has {key}");
    }
    assert!(!json.to_lowercase().contains("needsdll"));
}

#[test]
fn round_trips_through_a_file() {
    let path = std::env::temp_dir().join(format!("edgeplus-settings-{}.json", std::process::id()));
    let mut settings = Settings::default();
    settings.features.set(Feature::LivePreview, true);
    settings.theming.assign(ColorMode::Light, "abc");
    settings.save_to(&path).expect("save");
    let loaded = Settings::load_from(&path);
    fs::remove_file(&path).expect("remove");
    assert!(loaded.features.is_live_preview_enabled);
    assert_eq!("abc", loaded.theming.light);
    assert!(!path.with_extension("json.tmp").exists());
    assert!(Settings::load_from(&path).features.is_native_split_enabled);
}

#[test]
fn broken_or_null_sections_fall_back() {
    assert!(Settings::parse("not json").features.is_native_split_enabled);
    let nulls = Settings::parse(r#"{"features":null,"theming":null}"#);
    assert!(nulls.features.is_native_split_enabled);
    assert_eq!(Vec::<ThemeEntry>::new(), nulls.theming.themes);
}

#[test]
fn removing_a_theme_clears_its_assignments() {
    let mut theming = Theming::default();
    let entry = |name: &str| ThemeEntry {
        id: "a".into(),
        name: name.into(),
        source: ThemeSource::Local,
        origin: String::new(),
    };
    theming.add_or_replace(entry("A"));
    theming.add_or_replace(entry("A2"));
    assert_eq!(1, theming.themes.len());
    assert_eq!("A2", theming.themes[0].name);
    theming.assign(ColorMode::Light, "a");
    theming.assign(ColorMode::Dark, "a");
    theming.remove("a", |_| false);
    assert!(theming.light.is_empty() && theming.dark.is_empty());
    assert_eq!(Vec::<ThemeEntry>::new(), theming.themes);
}

#[test]
fn clearing_a_slot_keeps_every_theme_and_the_other_slot() {
    let mut theming = Theming::default();
    theming.add_or_replace(ThemeEntry {
        id: "a".into(),
        name: "A".into(),
        source: ThemeSource::Local,
        origin: String::new(),
    });
    theming.assign(ColorMode::Light, "a");
    theming.assign(ColorMode::Dark, "a");
    theming.clear_slot(ColorMode::Light);
    assert_eq!("", theming.slot(ColorMode::Light));
    assert_eq!("a", theming.slot(ColorMode::Dark));
    assert_eq!(1, theming.themes.len());
}

#[test]
fn unassigning_a_theme_keeps_it_and_frees_only_its_slots() {
    let mut theming = Theming::default();
    theming.add_or_replace(ThemeEntry {
        id: "a".into(),
        name: "A".into(),
        source: ThemeSource::Local,
        origin: String::new(),
    });
    theming.assign(ColorMode::Light, "a");
    theming.assign(ColorMode::Dark, "b");
    assert!(theming.is_assigned("a") && theming.is_assigned("b"));
    theming.unassign("a", |_| false);
    assert!(
        theming.light.is_empty(),
        "the light slot is the default again"
    );
    assert_eq!("b", theming.dark, "another theme's slot stays");
    assert!(!theming.is_assigned("a"));
    assert_eq!(1, theming.themes.len(), "the theme stays in the list");
}

#[test]
fn a_removed_theme_gives_its_slot_back_to_the_one_before() {
    let mut theming = Theming::default();
    theming.assign(ColorMode::Dark, "first");
    theming.assign(ColorMode::Dark, "second");
    theming.assign(ColorMode::Dark, "third");
    theming.unassign("third", |id| id != "second");
    assert_eq!("first", theming.dark, "the latest one still there");
    theming.unassign("first", |_| true);
    assert_eq!("", theming.dark, "nothing earlier is left: the default");
    assert!(theming.dark_history.is_empty(), "the history is spent");
}

#[test]
fn removing_a_theme_set_from_the_default_goes_back_to_the_default() {
    let mut theming = Theming::default();
    theming.assign(ColorMode::Dark, "old");
    theming.assign(ColorMode::Dark, "");
    theming.assign(ColorMode::Dark, "new");
    theming.unassign("new", |_| true);
    assert_eq!("", theming.dark, "the default, not the theme before it");
}

#[test]
fn a_removed_theme_is_forgotten_by_the_other_slot_too() {
    let mut theming = Theming::default();
    theming.assign(ColorMode::Light, "gone");
    theming.assign(ColorMode::Light, "kept");
    theming.assign(ColorMode::Dark, "gone");
    theming.unassign("gone", |_| true);
    assert_eq!("kept", theming.light, "a slot that did not wear it stays");
    assert_eq!(
        vec![String::new()],
        theming.light_history,
        "and forgets it: only the default before it is left"
    );
    assert_eq!("", theming.dark);
}

#[test]
fn forgetting_an_edge_theme_frees_its_slots_and_its_place_in_the_order() {
    let mut theming = Theming::default();
    theming.assign(ColorMode::Light, "a");
    theming.assign(ColorMode::Dark, "b");
    theming.reorder(&["b".to_owned(), "a".to_owned(), "c".to_owned()]);
    theming.forget_edge_theme("a", |_| false);
    assert!(theming.light.is_empty(), "the slot is the default again");
    assert_eq!("b", theming.dark, "another theme's slot stays");
    assert_eq!(vec!["b".to_owned(), "c".to_owned()], theming.order);
}

#[test]
fn an_old_file_without_an_order_loads_with_the_default_one() {
    let theming: Theming = serde_json::from_str(r#"{"edgeOrder":["x"],"order":null}"#)
        .expect("an old theming section loads");
    assert_eq!(Theming::default(), theming);
}

#[test]
fn the_switches_map_one_to_one() {
    for feature in Feature::ALL {
        let mut features = Features::none();
        features.set(feature, true);
        for other in Feature::ALL {
            assert_eq!(
                other == feature,
                features.is_on(other),
                "{feature:?} reads {other:?}"
            );
        }
        let is_panel_own = feature == Feature::QuietDevMode;
        assert_eq!(
            !is_panel_own,
            features.needs_dll(),
            "{feature:?} needs the DLL"
        );
    }
}
