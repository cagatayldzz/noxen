//! The pages of Settings: general (language, theme) and about.

use crate::{
  i18n::{tr, trf},
  sidebar::SettingsPage,
  theme::{colors, FONT_SIZE_SM},
  widgets::setting_row,
  workspace::Workspace,
};
use gpui_kit::{
  component::{
    scroll::ScrollableElement as _,
    select::Select,
    tab::{Tab, TabBar},
    v_flex,
  },
  *,
};
use noxen_storage::{data_dir, ThemePreference};

/// How wide the fields in Settings get.
const FIELD_WIDTH: f32 = 280.;

impl Workspace {
  /// The look: System, Light or Dark, as one segmented control.
  fn theme_control(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let l = self.language();
    let choices = [ThemePreference::System, ThemePreference::Light, ThemePreference::Dark];
    let workspace = cx.entity();
    TabBar::new("theme-choice")
      .segmented()
      .selected_index(choices.iter().position(|choice| *choice == self.settings.theme).unwrap_or(0))
      .child(Tab::new().label(tr(l, "themeSystem")))
      .child(Tab::new().label(tr(l, "themeLight")))
      .child(Tab::new().label(tr(l, "themeDark")))
      .on_click(move |index, window, cx| {
        let choice = choices[(*index).min(2)];
        workspace.update(cx, |this, cx| this.set_theme(choice, window, cx));
      })
  }

  fn settings_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
    let l = self.language();
    let c = colors(cx);
    match self.settings_page {
      SettingsPage::General => v_flex()
        .child(setting_row(
          tr(l, "language"),
          Some(tr(l, "chooseTheLanguage")),
          div().w(px(FIELD_WIDTH)).max_w_full().child(Select::new(&self.language_select)),
          cx,
        ))
        .child(setting_row(tr(l, "theme"), Some(tr(l, "themeText")), self.theme_control(cx), cx))
        .into_any_element(),
      SettingsPage::About => v_flex()
        .gap_3()
        .child(div().text_color(c.text_secondary).child(trf(l, "version", &[env!("CARGO_PKG_VERSION")])))
        .child(div().child(tr(l, "aboutText")))
        .child(div().text_size(FONT_SIZE_SM).text_color(c.text_secondary).child(format!("{}: {}", tr(l, "dataFolder"), data_dir().display())))
        .into_any_element(),
    }
  }

  pub(crate) fn render_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    let l = self.language();
    let heading = div().text_xl().font_weight(FontWeight::SEMIBOLD).child(tr(l, self.settings_page.label()));
    let body = self.settings_body(cx);
    v_flex()
      .id("settings")
      .flex_1()
      .min_h_0()
      .overflow_y_scrollbar()
      .child(v_flex().w_full().max_w(rems(46.)).mx_auto().px_6().py_6().gap_4().child(heading).child(body))
  }
}
