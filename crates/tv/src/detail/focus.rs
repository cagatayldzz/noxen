//! Remote focus for detail actions, recommendations, and the season and episode rows.

use super::{FOCUS, OVERLAY};
use crate::html::document;
use wasm_bindgen::JsCast;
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

fn vertical(focused: &Element, direction: i32) -> Option<Element> {
  let document = document()?;
  if focused.id() == "d-back" {
    return (direction > 0).then(|| document.get_element_by_id("d-actions")?.first_element_child()).flatten();
  }
  let current_row = focused.parent_element()?;
  let rows = document.query_selector_all("#detail .d-row").ok()?;
  let index = (0..rows.length()).find(|&index| rows.item(index).as_ref() == Some(current_row.as_ref()))?;
  let positions = ((index + 1)..rows.length()).filter(|_| direction > 0).chain((0..index).rev().filter(|_| direction < 0));
  let column = if current_row.id() == "d-actions" && document.get_element_by_id("d-episode-content").is_some() { 0 } else { index_in_row(focused) };
  for position in positions {
    let row = rows.item(position)?.dyn_into::<Element>().ok()?;
    let children = row.children();
    if let Some(target) = children.item(column.min(children.length().saturating_sub(1))) {
      return Some(target);
    }
  }
  (direction < 0).then(|| document.get_element_by_id("d-back")).flatten()
}

/// Moves laterally inside each row and vertically through the detail screen.
pub fn step(rows: i32, columns: i32) -> bool {
  let Some(focused) = current() else {
    focus_first();
    return false;
  };
  let target = if columns == 0 {
    vertical(&focused, rows)
  } else if focused.id() == "d-back" {
    None
  } else if columns < 0 {
    focused.previous_element_sibling()
  } else {
    focused.next_element_sibling()
  };
  target.is_some_and(|target| {
    set_focus(&target);
    true
  })
}
