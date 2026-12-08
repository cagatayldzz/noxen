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

/// Puts focus on `poster`: marks it, opens up its row, writes the row's text and scrolls row and page.
pub fn focus(poster: &Element) {
  if let Some(old) = current() {
    let _ = old.class_list().remove_1(FOCUS);
  }
  let _ = poster.class_list().add_1(FOCUS);
  let block = poster.closest(".row-block").ok().flatten();
  if let Some(block) = &block {
    open_row(block, poster);
  }
  // Sideways the row jumps (a smooth scroll on every press makes a TV drop frames): the focused card goes to the
  // left edge, where the row's `scroll-padding-left` puts it. Only the page glides.
  let instant = ScrollIntoViewOptions::new();
  instant.set_behavior(ScrollBehavior::Instant);
  instant.set_block(ScrollLogicalPosition::Nearest);
  instant.set_inline(ScrollLogicalPosition::Start);
  poster.scroll_into_view_with_scroll_into_view_options(&instant);
  if let Some(block) = block {
    if !has_row_above(&block) {
      scroll_top();
    } else {
      let options = ScrollIntoViewOptions::new();
      options.set_behavior(ScrollBehavior::Smooth);
      options.set_inline(ScrollLogicalPosition::Nearest);
      // The row that opens up goes to the top, under the header; the cards of a grid only come into view.
      options.set_block(if poster.class_list().contains("tile") { ScrollLogicalPosition::Nearest } else { ScrollLogicalPosition::Start });
      block.scroll_into_view_with_scroll_into_view_options(&options);
    }
  }
}

/// Opens the row of the focused card: the other rows close, the row remembers the card and prints its text.
fn open_row(block: &Element, poster: &Element) {
  if let Some(document) = document() {
    if let Ok(open) = document.query_selector_all(".row-block.open") {
      for index in 0..open.length() {
        if let Some(other) = open.item(index).and_then(|node| node.dyn_into::<Element>().ok()) {
          if &other != block {
            let _ = other.class_list().remove_1("open");
          }
        }
      }
    }
  }
  if !poster.class_list().contains("wide") {
    return;
  }
  let _ = block.class_list().add_1("open");
  if let Some(row) = poster.parent_element() {
    let _ = row.set_attribute("data-last", &index_in_row(poster).to_string());
  }
  if let (Some(meta), Some(text), Some(card)) =
    (block.query_selector(".ri-meta").ok().flatten(), block.query_selector(".ri-text").ok().flatten(), poster.dyn_ref::<web_sys::HtmlElement>())
  {
    let data = card.dataset();
    meta.set_text_content(Some(&data.get("meta").unwrap_or_default()));
    text.set_text_content(Some(&data.get("overview").unwrap_or_default()));
  }
}

/// True when a row block comes before `block` (what sits above the first row, like the profile card, is not one).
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

/// Scrolls the page back to its top.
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
  // The row closes again.
  if let Some(open) = document().and_then(|d| d.query_selector(".row-block.open").ok().flatten()) {
    let _ = open.class_list().remove_1("open");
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
        // A grid keeps the column; the home rows come back to the card they were left on.
        let column = if poster.class_list().contains("tile") {
          index_in_row(&poster)
        } else {
          track.get_attribute("data-last").and_then(|last| last.parse().ok()).unwrap_or(0)
        };
        found = poster_at(&track, column);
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
