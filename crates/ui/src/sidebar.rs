//! The left side of the window: the activity bar (Guide, History, Settings) and, in Settings, the list of pages.

use crate::{
  i18n::tr,
  theme::{colors, FONT_SIZE},
  widgets::{list_row, rail_button, ACTIVITY_BAR_WIDTH, SIDEBAR_WIDTH},
  workspace::{Page, Workspace},
};
use gpui_kit::{
  component::{h_flex, v_flex, IconName},
  *,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsPage {
  General,
  About,
}

impl SettingsPage {
  pub(crate) const ALL: [SettingsPage; 2] = [SettingsPage::General, SettingsPage::About];

  pub(crate) fn label(self) -> &'static str {
    match self {
      SettingsPage::General => "general",
      SettingsPage::About => "about",
    }
  }
}

impl Workspace {
  fn rail_page(&self, id: &'static str, icon: IconName, label: &'static str, page: Page, cx: &mut Context<Self>) -> impl IntoElement {
    let workspace = cx.entity();
    rail_button(id, icon, tr(self.language(), label), self.page == page, cx, move |_, _, cx| {
      workspace.update(cx, |this, cx| {
        this.page = page;
        cx.notify();
      })
    })
  }

  pub(crate) fn render_rail(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    v_flex()
      .w(px(ACTIVITY_BAR_WIDTH))
      .h_full()
      .flex_none()
      .items_center()
      .py_2()
      .gap_2()
      .bg(c.rail)
      .border_r_1()
      .border_color(c.border)
      .child(self.rail_page("rail-guide", IconName::BookOpen, "guide", Page::Guide, cx))
      .child(self.rail_page("rail-history", IconName::File, "history", Page::History, cx))
      .child(div().flex_1())
      .child(self.rail_page("rail-settings", IconName::Settings, "settings", Page::Settings, cx))
  }

  /// The column next to the activity bar: the pages of Settings.
  pub(crate) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    let l = self.language();
    let rows: Vec<AnyElement> = SettingsPage::ALL
      .iter()
      .map(|page| {
        let page = *page;
        list_row(SharedString::from(format!("settings-page-{}", page.label())), self.settings_page == page, cx)
          .py_2()
          .child(tr(l, page.label()))
          .on_click(cx.listener(move |this, _, _, cx| {
            this.settings_page = page;
            cx.notify();
          }))
          .into_any_element()
      })
      .collect();
    v_flex()
      .w(px(SIDEBAR_WIDTH))
      .h_full()
      .flex_none()
      .bg(c.surface)
      .border_r_1()
      .border_color(c.border)
      .child(
        h_flex()
          .h_10()
          .px_4()
          .flex_none()
          .items_center()
          .child(div().text_size(FONT_SIZE).font_weight(FontWeight::SEMIBOLD).child(tr(l, "settings"))),
      )
      .child(v_flex().id("sidebar-list").flex_1().min_h_0().px_2().pt_2().gap_0p5().children(rows))
  }
}
