//! Focus on posters: which one is focused, moving between rows and columns, and keeping it on screen.

use crate::html::document;
use std::cell::Cell;
use wasm_bindgen::JsCast;
use web_sys::{Element, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition};

const FOCUS: &str = "focus";

thread_local! {
  /// True once the user has moved focus on this page; until then the first poster keeps it.
  static MOVED: Cell<bool> = const { Cell::new(false) };
}

/// A new page starts untouched: focus will settle on its first poster.
pub fn reset() {
  MOVED.set(false);
}

/// Rows load in any order. Until the user moves, focus stays on the first poster in page order, so a row that
/// loads late at the top still gets it and the page never starts scrolled down.
pub fn settle() {
  if MOVED.get() {
    return ensure();
  }
  let Some(first) = document().and_then(|d| d.query_selector(".poster").ok().flatten()) else { return };
  if current().as_ref() != Some(&first) {
    focus(&first);
  }
}

pub fn current() -> Option<Element> {
  document()?.query_selector(".poster.focus").ok().flatten()
}

fn index_in_row(poster: &Element) -> u32 {
  let mut index = 0;
  let mut sibling = poster.previous_element_sibling();
  while let Some(element) = sibling {
    index += 1;
    sibling = element.previous_element_sibling();
  }
  index
}

/// The poster at `index` of a row (the last one when the row is shorter). Rows still loading have none.
fn poster_at(row: &Element, index: u32) -> Option<Element> {
  let posters = row.query_selector_all(".poster").ok()?;
  let count = posters.length();
  if count == 0 {
    return None;
  }
  posters.item(index.min(count - 1))?.dyn_into().ok()
}

/// Puts focus on `poster`: marks it, updates the banner and scrolls its row and the rows column.
pub fn focus(poster: &Element) {
  if let Some(old) = current() {
    let _ = old.class_list().remove_1(FOCUS);
  }
  let _ = poster.class_list().add_1(FOCUS);
  let smooth = |block, inline| {
    let options = ScrollIntoViewOptions::new();
    options.set_behavior(ScrollBehavior::Smooth);
    options.set_block(block);
    options.set_inline(inline);
    options
  };
  // Sideways the row jumps one poster (a smooth scroll on every press makes a TV drop frames); only the rows column glides.
  let instant = ScrollIntoViewOptions::new();
  instant.set_behavior(ScrollBehavior::Instant);
  instant.set_block(ScrollLogicalPosition::Nearest);
  instant.set_inline(ScrollLogicalPosition::Center);
  poster.scroll_into_view_with_scroll_into_view_options(&instant);
  if let Some(block) = poster.parent_element().and_then(|row| row.parent_element()) {
    // The first row shows the page from the top (the slider above it); the others glide to the middle of the screen.
    if !has_row_above(&block) {
      scroll_top();
    } else {
      block.scroll_into_view_with_scroll_into_view_options(&smooth(ScrollLogicalPosition::Center, ScrollLogicalPosition::Nearest));
    }
  }
}

/// True when a row block comes before `block` (what sits above the first row, like the slider or the profile card, is not one).
fn has_row_above(block: &Element) -> bool {
  let mut sibling = block.previous_element_sibling();
  while let Some(element) = sibling {
    if element.class_list().contains("row-block") {
      return true;
    }
    sibling = element.previous_element_sibling();
  }
  false
}

/// Scrolls the page back to its top (the header and the slider).
pub fn scroll_top() {
  for id in ["page", "results"] {
    if let Some(element) = document().and_then(|d| d.get_element_by_id(id)) {
      element.set_scroll_top(0);
    }
  }
}

/// Removes the focus mark (focus moves to the header).
pub fn clear() {
  if let Some(old) = current() {
    let _ = old.class_list().remove_1(FOCUS);
  }
}

/// Focuses the first poster if nothing has focus yet.
pub fn ensure() {
  if current().is_none() {
    if let Some(first) = document().and_then(|d| d.query_selector(".poster").ok().flatten()) {
      focus(&first);
    }
  }
}

/// Moves focus: `rows` up (-1) or down (+1), `columns` left (-1) or right (+1). True when focus moved.
pub fn step(rows: i32, columns: i32) -> bool {
  let Some(poster) = current() else {
    ensure();
    return false;
  };
  let target = if columns > 0 {
    poster.next_element_sibling()
  } else if columns < 0 {
    poster.previous_element_sibling()
  } else {
    let Some(row) = poster.parent_element() else { return false };
    let Some(block) = row.parent_element() else { return false };
    let mut neighbor = if rows > 0 { block.next_element_sibling() } else { block.previous_element_sibling() };
    // Rows that have no posters yet (still loading, or failed) are skipped.
    let mut found = None;
    while let Some(candidate) = neighbor {
      if let Some(track) = candidate.query_selector(".row").ok().flatten() {
        found = poster_at(&track, index_in_row(&poster));
        if found.is_some() {
          break;
        }
      }
      neighbor = if rows > 0 { candidate.next_element_sibling() } else { candidate.previous_element_sibling() };
    }
    found
  };
  match target {
    Some(target) => {
      MOVED.set(true);
      focus(&target);
      true
    }
    None => false,
  }
}
