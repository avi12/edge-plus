//! The lists that need no service: the languages of Edge's own voices and the playback devices.

use super::*;
use crate::voice_providers::box_layout::BoxLayout;

const HEBREW_WINDOWS_VOICE: &str = "Microsoft Asaf - Hebrew (Israel)";
const CATALAN_VOICE: &str = "Microsoft Joana Online (Natural) - Catalan";

/// What the DLL was last told of the box in each step.
fn told_layouts(steps: &[Shown]) -> Vec<Option<BoxLayout>> {
    let layout_in = |text: &String| ToldLayout::from_text(text).unwrap().layout;
    steps
        .iter()
        .map(|step| step.told_layouts.last().map(layout_in))
        .collect()
}

/// Edge's own link is on the line under the voices.
const OUTPUTS_ALONE: BoxLayout = BoxLayout {
    has_provider_list: false,
    has_language_list: false,
    has_output_list: true,
    under_voices: UnderVoices::Link,
};
const LANGUAGES_ALONE: BoxLayout = BoxLayout {
    has_language_list: true,
    has_output_list: false,
    ..OUTPUTS_ALONE
};

#[test]
fn the_outputs_alone_leave_the_voices_as_edge_lists_them() {
    let steps = play("outputsAlone");
    let with_service = 5;
    for (i, step) in steps.iter().enumerate() {
        let is_alone = i != with_service;
        assert_eq!(step.providers.is_empty(), is_alone, "step {i}");
        assert_eq!(step.is_list_edges_own, is_alone, "step {i}");
        assert_eq!(step.language, None, "step {i}");
    }
    let output_counts: Vec<_> = steps.iter().map(|step| step.outputs.len()).collect();
    assert_eq!(output_counts, [2, 2, 2, 2, 1, 1, 1, 0]);
    assert_eq!(steps[1].told_of_output, ["{headset}"]);
    assert_eq!(steps[2].voice, ARIA_VOICE);
    for i in [0, 1, 2, 3, 4, 7] {
        assert_eq!(steps[i].list_writes, 0, "step {i}");
    }
    assert!(!steps[6].is_box_edges_own);
    assert!(steps[7].is_box_edges_own, "with nothing on");
    let told = told_layouts(&steps);
    assert_eq!(told[..5], [Some(OUTPUTS_ALONE), None, None, None, None]);
    assert_eq!(told[6..], [Some(OUTPUTS_ALONE), None]);
}

#[test]
fn edges_own_voices_are_listed_by_language_without_a_service() {
    let steps = play("edgesLanguages");
    assert!(steps.iter().all(|step| step.providers.is_empty()));
    assert_eq!(
        languages_and_voices(&steps),
        [
            (Some("English"), MICROSOFT_VOICE, 3),
            (Some("English"), MICROSOFT_VOICE, 3),
            // The first online one, not the first.
            (Some("Hebrew"), HEBREW_VOICE, 2),
            (Some("Hebrew"), HEBREW_WINDOWS_VOICE, 2),
            // The one in use is of it.
            (Some("Hebrew"), HEBREW_WINDOWS_VOICE, 2),
            (Some("Catalan"), CATALAN_VOICE, 1),
            (Some("Catalan"), CATALAN_VOICE, 1),
            (Some("Catalan"), CATALAN_VOICE, 1),
            (None, CATALAN_VOICE, 9),
        ]
    );
    let opened = steps[1].language.as_ref().unwrap();
    assert_eq!(opened.listed, ["Catalan", "English", "Hebrew"]);
    assert_eq!(opened.active.as_deref(), Some("English"));
    assert_eq!(steps[6].list_writes, 0, "Edge told of the same voices");
    let last = &steps[8];
    assert!(last.is_list_edges_own && last.is_box_edges_own);
    let told = told_layouts(&steps);
    assert_eq!(told[0], Some(LANGUAGES_ALONE));
    assert_eq!(told[1..], [None; 8]);
}

#[test]
fn a_row_under_its_language_has_the_place_alone() {
    let steps = play("edgesLanguages");
    let label_of = |voice: &str| {
        let row = steps[0].rows.iter().find(|row| row.value == voice);
        assert_eq!(row.unwrap().text, voice, "the text stays Edge's own");
        row.unwrap().label.as_deref()
    };
    let expected = [
        (ARIA_VOICE, "Aria · Female · Positive · United States"),
        (GUY_VOICE, "Guy · United States"),
        (HEBREW_VOICE, "הילה · Israel"),
        (CATALAN_VOICE, "Joana"),
        // Those of Windows.
        (MICROSOFT_VOICE, "Microsoft Ava · United States"),
        (HEBREW_WINDOWS_VOICE, "Microsoft Asaf · Israel"),
    ];
    for (voice, label) in expected {
        assert_eq!(label_of(voice), Some(label));
    }
    assert_eq!(label_of(GOOGLE_VOICE), None);
}

#[test]
fn the_field_starts_with_the_language_of_the_page() {
    assert_eq!(
        languages_and_voices(&play("edgesLanguagesOfHebrewPage"))[0],
        (Some("Hebrew"), HEBREW_WINDOWS_VOICE, 2)
    );
    // Looked at while Google's reads a page in a language Edge has no voice for.
    assert_eq!(
        languages_and_voices(&play("edgesHaveNoVoiceForPage"))[1],
        (Some("English"), PROMPT, 3)
    );
}

#[test]
fn what_microsoft_says_comes_while_the_user_types() {
    let steps = play("edgesLanguagesWhileTyping");
    let typed_in = |step: &Shown| step.language.as_ref().unwrap().text.clone();
    assert_eq!([typed_in(&steps[0]), typed_in(&steps[1])], ["Heb", "Heb"]);
    let row = steps[1].rows.iter().find(|row| row.value == HEBREW_VOICE);
    let label = row.unwrap().label.as_deref();
    assert_eq!(label, Some("הילה · Female · Friendly · Israel"));
}

#[test]
fn voices_of_no_known_language_are_listed_together() {
    let last = play("edgesLanguagesWhileTyping").pop().unwrap();
    assert_eq!(
        languages_and_voices(&[last]),
        [(Some("Other"), "Robot - Unstated", 2)]
    );
}

#[test]
fn a_language_comes_back_with_the_voice_last_used_of_it() {
    assert_eq!(
        languages_and_voices(&play("edgesLanguagesOfHebrewPage"))[1..],
        [
            // Not the first online one, which is of a country the user reads nothing of.
            (Some("English"), ARIA_VOICE, 4),
            (Some("Hebrew"), HEBREW_WINDOWS_VOICE, 2),
            (Some("Hebrew"), HEBREW_VOICE, 2),
            (Some("English"), ARIA_VOICE, 4),
            (Some("Hebrew"), HEBREW_VOICE, 2),
        ]
    );
}

#[test]
fn edges_own_provider_has_its_languages_beside_the_others() {
    let steps = play("edgesLanguagesBesideService");
    let providers: Vec<_> = steps.iter().map(|step| step.provider.as_deref()).collect();
    let (microsoft, google) = (Some("Microsoft"), Some("Google"));
    assert_eq!(
        providers,
        [
            google, microsoft, microsoft, google, microsoft, None, google, None, None
        ]
    );
    assert_eq!(
        languages_and_voices(&steps),
        [
            (None, GOOGLE_VOICE, 1),
            // Of the page.
            (Some("Hebrew"), HEBREW_VOICE, 2),
            (Some("English"), ARIA_VOICE, 3),
            (None, GOOGLE_VOICE, 1),
            // Not the English one that was used last.
            (Some("Hebrew"), HEBREW_VOICE, 2),
            (Some("Hebrew"), PROMPT, 2),
            (None, GOOGLE_VOICE, 1),
            (Some("Hebrew"), PROMPT, 2),
            (Some("Hebrew"), HEBREW_VOICE, 2),
        ]
    );
}
