//! Remote focus for detail actions, recommendations, and the episode picker.

use super::{FOCUS, OVERLAY};
use crate::html::document;
use web_sys::{Element, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition};

pub(super) fn current() -> Option<Element> {
  document()?.query_selector(&format!("#{OVERLAY} .{FOCUS}")).ok().flatten()
}

pub(super) fn set_focus(target: &Element) {
  if let Some(old) = current() {
    let _ = old.class_list().remove_1(FOCUS);
  }
  let _ = target.class_list().add_1(FOCUS);
  let options = ScrollIntoViewOptions::new();
  options.set_behavior(ScrollBehavior::Smooth);
  options.set_block(ScrollLogicalPosition::Nearest);
  options.set_inline(ScrollLogicalPosition::Center);
  target.scroll_into_view_with_scroll_into_view_options(&options);
}

/// Focus starts on the Play button.
pub(super) fn focus_first() {
  if let Some(play) = document().and_then(|d| d.query_selector(&format!("#{OVERLAY} .d-button")).ok().flatten()) {
    set_focus(&play);
  }
}

fn index_in_row(element: &Element) -> u32 {
  let mut index = 0;
  let mut sibling = element.previous_element_sibling();
  while let Some(previous) = sibling {
    index += 1;
    sibling = previous.previous_element_sibling();
  }
  index
}

/// Moves focus (true when it moved): left/right inside the row, up/down between the buttons and the similar titles.
pub fn step(rows: i32, columns: i32) -> bool {
  let Some(focused) = current() else {
    focus_first();
    return false;
  };
  if super::episodes::is_open() {
    return super::episodes::step(&focused, rows, columns).is_some_and(|target| {
      set_focus(&target);
      true
    });
  }
  let on_back = focused.id() == "d-back";
  let target = if on_back {
    // The Back button sits alone in the top-left corner: only Down leaves it, onto Play.
    if rows > 0 {
      document().and_then(|d| d.get_element_by_id("d-actions")).and_then(|actions| actions.first_element_child())
    } else {
      None
    }
  } else if columns != 0 {
    if columns > 0 {
      focused.next_element_sibling()
    } else {
      focused.previous_element_sibling()
    }
  } else {
    let Some(row) = focused.parent_element() else { return false };
    let wanted_similar = rows > 0;
    // Up from the buttons reaches the Back button in the corner.
    let other = if row.id() == "d-actions" && !wanted_similar {
      return match document().and_then(|d| d.get_element_by_id("d-back")) {
        Some(back) => {
          set_focus(&back);
          true
        }
        None => false,
      };
    } else {
      document().and_then(|d| d.get_element_by_id(if wanted_similar { "d-recs" } else { "d-actions" }))
    };
    match other {
      Some(other) if other != row => {
        let count = other.child_element_count();
        other.children().item(index_in_row(&focused).min(count.saturating_sub(1)))
      }
      _ => None,
    }
  };
  match target {
    Some(target) => {
      set_focus(&target);
      true
    }
    None => false,
  }
}
