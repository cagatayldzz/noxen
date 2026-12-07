use noxen_storage::Language;
use noxen_ui::i18n::{keys, tr, trf};

#[test]
fn every_language_has_the_same_keys() {
  let mut english = keys(Language::English);
  let mut turkish = keys(Language::Turkish);
  english.sort_unstable();
  turkish.sort_unstable();
  assert_eq!(english, turkish);
}

#[test]
fn every_guide_step_has_a_title_and_detail() {
  for step in noxen_tizen::guide::steps(&[], "noxen") {
    for language in Language::ALL {
      for part in ["title", "detail"] {
        let key = format!("step_{}_{part}", step.id);
        assert_ne!(tr(language, &key).as_ref(), key, "{key} is missing in {language:?}");
      }
    }
  }
}

#[test]
fn placeholders_are_filled_in_order() {
  assert_eq!(trf(Language::English, "stepsDone", &["2", "7"]).as_ref(), "2 of 7 done");
  assert_eq!(tr(Language::Turkish, "no-such-key").as_ref(), "no-such-key");
}
