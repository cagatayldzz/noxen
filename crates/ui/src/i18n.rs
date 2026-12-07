//! Interface translations, kept in `locales/<language>.json` as flat `"key": "text"` objects. `{}` in a text is a
//! placeholder that `trf` fills in order. Unknown keys are shown as they are.
//!
//! To add a language: add a `locales/xx.json`, a `Language` variant in `noxen-storage`, and a line in `source`.

use gpui_kit::SharedString;
use noxen_storage::Language;
use std::{collections::HashMap, sync::OnceLock};

const ENGLISH: &str = include_str!("../locales/en.json");
const TURKISH: &str = include_str!("../locales/tr.json");

fn source(language: Language) -> &'static str {
  match language {
    Language::English => ENGLISH,
    Language::Turkish => TURKISH,
  }
}

fn catalog(language: Language) -> &'static HashMap<String, String> {
  static ENGLISH_CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
  static TURKISH_CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
  let cell = match language {
    Language::English => &ENGLISH_CATALOG,
    Language::Turkish => &TURKISH_CATALOG,
  };
  cell.get_or_init(|| serde_json::from_str(source(language)).expect("the locale file is valid JSON of text keys and values"))
}

/// Every key of a language, for tests.
pub fn keys(language: Language) -> Vec<&'static str> {
  catalog(language).keys().map(String::as_str).collect()
}

/// The text of `key` in `language`. A key missing from the language falls back to English, then to the key itself.
pub fn tr(language: Language, key: &str) -> SharedString {
  catalog(language).get(key).or_else(|| catalog(Language::English).get(key)).map_or_else(|| key.to_string(), Clone::clone).into()
}

/// `tr`, with each `{}` replaced by the next of `args`.
pub fn trf(language: Language, key: &str, args: &[&str]) -> SharedString {
  let template = tr(language, key);
  let mut parts = template.split("{}");
  let mut out = String::from(parts.next().unwrap_or_default());
  for (part, arg) in parts.zip(args.iter().copied().chain(std::iter::repeat(""))) {
    out.push_str(arg);
    out.push_str(part);
  }
  out.into()
}
