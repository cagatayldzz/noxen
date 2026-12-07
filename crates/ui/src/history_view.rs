//! The history: single steps to run by hand, the list of what ran, and the output of the selected entry.

use crate::{
  format,
  i18n::tr,
  theme::{colors, FONT_SIZE_SM},
  widgets::list_row,
  workspace::{Workspace, PROFILE},
};
use gpui_kit::{
  component::{
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex, Disableable as _, Sizable as _,
  },
  *,
};
use noxen_tizen::jobs::Job;

impl Workspace {
  /// A button that runs `job`; disabled while another step runs.
  pub(crate) fn job_button(&self, id: &'static str, label: &str, job: Job, primary: bool, cx: &mut Context<Self>) -> Button {
    let button = Button::new(id).label(label.to_string()).small().disabled(self.running.is_some());
    let button = if primary { button.primary() } else { button.outline() };
    button.on_click(cx.listener(move |this, _, _, cx| this.start(job.clone(), cx)))
  }

  /// Like `job_button`, for steps that need the TV's address; does nothing until one is typed.
  pub(crate) fn tv_button(&self, id: &'static str, label: &str, make: fn(String) -> Job, primary: bool, cx: &mut Context<Self>) -> Button {
    let button = Button::new(id).label(label.to_string()).small().disabled(self.running.is_some());
    let button = if primary { button.primary() } else { button.outline() };
    button.on_click(cx.listener(move |this, _, _, cx| {
      let ip = this.ip(cx);
      if !ip.is_empty() {
        this.start(make(ip), cx);
      }
    }))
  }

  fn step_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let l = self.language();
    h_flex()
      .gap_2()
      .px_4()
      .py_3()
      .border_b_1()
      .border_color(colors(cx).border)
      .child(self.job_button("h-doctor", &tr(l, "doctor"), Job::Doctor, false, cx))
      .child(self.job_button("h-build", &tr(l, "build"), Job::Build, false, cx))
      .child(self.job_button("h-package", &tr(l, "package"), Job::Package { profile: PROFILE.to_string() }, false, cx))
      .child(self.tv_button("h-connect", &tr(l, "connect"), |ip| Job::Connect { ip }, false, cx))
      .child(self.tv_button("h-install", &tr(l, "install"), |ip| Job::Install { ip }, false, cx))
      .child(self.tv_button("h-run", &tr(l, "run"), |ip| Job::Run { ip }, false, cx))
      .child(self.tv_button("h-deploy", &tr(l, "deploy"), |ip| Job::Deploy { ip, profile: PROFILE.to_string() }, true, cx))
  }

  fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    let l = self.language();
    let rows: Vec<AnyElement> = self
      .entries
      .iter()
      .enumerate()
      .map(|(index, entry)| {
        let (label, color) = if entry.ok { (tr(l, "ok"), c.success) } else { (tr(l, "failed"), c.danger) };
        list_row(("entry", entry.at * 1000 + index as u64), index == self.selected, cx)
          .py_2()
          .on_click(cx.listener(move |this, _, _, cx| {
            this.selected = index;
            cx.notify();
          }))
          .child(div().size_2().flex_none().rounded_full().bg(color))
          .child(v_flex().flex_1().min_w_0().child(div().font_weight(FontWeight::MEDIUM).child(tr(l, &entry.step))).child(
            div().text_size(FONT_SIZE_SM).text_color(c.text_secondary).child(format!(
              "{} · {} · {}",
              label,
              format::ago(l, entry.at),
              format::duration(entry.millis)
            )),
          ))
          .into_any_element()
      })
      .collect();
    let body = if rows.is_empty() {
      div().p_4().text_color(c.text_secondary).child(tr(l, "nothingRanYet")).into_any_element()
    } else {
      v_flex().p_2().gap_0p5().children(rows).into_any_element()
    };
    v_flex().id("history").w(px(320.)).h_full().flex_none().border_r_1().border_color(c.border).overflow_y_scrollbar().child(body)
  }

  fn output(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    let text = self.entries.get(self.selected).map(|entry| entry.output.clone()).unwrap_or_default();
    v_flex().id("output").flex_1().min_w_0().h_full().p_4().child(
      v_flex()
        .id("output-text")
        .size_full()
        .p_3()
        .rounded_lg()
        .bg(c.surface_alt)
        .border_1()
        .border_color(c.border)
        .overflow_y_scrollbar()
        .font_family("Menlo")
        .text_size(FONT_SIZE_SM)
        .child(text),
    )
  }

  pub(crate) fn render_history(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    v_flex().flex_1().min_h_0().child(self.step_toolbar(cx)).child(h_flex().flex_1().min_h_0().child(self.list(cx)).child(self.output(cx)))
  }
}
