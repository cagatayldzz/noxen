//! Shared building blocks: the activity bar button, list rows and settings rows.

use crate::theme::{colors, FONT_SIZE, FONT_SIZE_SM};
use gpui_kit::{
  component::{h_flex, tooltip::Tooltip, v_flex, Icon, IconName},
  prelude::FluentBuilder as _,
  *,
};

pub const SIDEBAR_WIDTH: f32 = 240.;
pub const ACTIVITY_BAR_WIDTH: f32 = 56.;

/// A square icon button of the activity bar. The Kit's `Button` fixes its icon at a small size, so this draws the icon itself.
pub fn rail_button(
  id: &'static str,
  icon: IconName,
  tooltip: SharedString,
  selected: bool,
  cx: &App,
  on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
  let c = colors(cx);
  let hover = c.rail_hover;
  div()
    .id(id)
    .size_10()
    .flex()
    .flex_none()
    .items_center()
    .justify_center()
    .rounded_md()
    .cursor_pointer()
    .text_color(if selected { c.text } else { c.rail_text })
    .when(selected, |button| button.bg(hover))
    .hover(move |button| button.bg(hover))
    .child(Icon::new(icon).size_5())
    .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
    .on_click(on_click)
}

/// One row of a sidebar list: chosen rows are tinted, others light up when hovered.
pub fn list_row(id: impl Into<ElementId>, selected: bool, cx: &App) -> Stateful<Div> {
  let c = colors(cx);
  h_flex()
    .id(id)
    .w_full()
    .px_2()
    .gap_3()
    .items_center()
    .rounded_md()
    .cursor_pointer()
    .text_size(FONT_SIZE)
    .when(selected, |row| row.bg(c.selected))
    .when(!selected, |row| row.hover(move |row| row.bg(c.hover)))
}

/// A settings row: a title with an optional description on the left, the control on the right.
pub fn setting_row(title: impl Into<SharedString>, description: Option<SharedString>, control: impl IntoElement, cx: &App) -> Div {
  let c = colors(cx);
  h_flex()
    .w_full()
    .gap_3()
    .flex_wrap()
    .py_3()
    .items_center()
    .justify_between()
    .border_b_1()
    .border_color(c.border)
    .child(
      v_flex()
        .flex_1()
        .flex_basis(rems(12.))
        .min_w_0()
        .gap_0p5()
        .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
        .children(description.map(|text| div().text_size(FONT_SIZE_SM).text_color(c.text_secondary).child(text))),
    )
    .child(div().max_w_full().child(control))
}

/// A bordered card.
pub fn card(cx: &App, highlighted: bool) -> Div {
  let c = colors(cx);
  h_flex().w_full().gap_4().p_4().items_start().rounded_lg().border_1().border_color(if highlighted { c.accent } else { c.border }).bg(c.surface)
}
