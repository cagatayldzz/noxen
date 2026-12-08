//! The guide: progress, then one card per step with its state, instructions and action.

use crate::{
  i18n::{tr, trf},
  theme::{colors, FONT_SIZE_SM},
  workspace::Workspace,
};
use gpui_kit::{
  component::{
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    v_flex, Disableable as _, Sizable as _,
  },
  prelude::FluentBuilder as _,
  *,
};
use noxen_tizen::{guide::Step, jobs::Job};

const TMDB_API_PAGE: &str = "https://www.themoviedb.org/settings/api";

impl Workspace {
  pub(crate) fn render_guide(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    let l = self.language();
    let total = self.steps.len();
    let done = self.steps.iter().filter(|s| s.done).count();
    // The first step that is not done is the one to work on now.
    let current = self.steps.iter().position(|s| !s.done);
    let progress = h_flex()
      .gap_3()
      .items_center()
      .child(
        div()
          .flex_1()
          .h(px(6.))
          .rounded_full()
          .bg(c.surface_alt)
          .child(div().h_full().rounded_full().bg(c.primary_button).w(relative(done as f32 / total.max(1) as f32))),
      )
      .child(div().text_size(FONT_SIZE_SM).text_color(c.text_secondary).child(trf(l, "stepsDone", &[&done.to_string(), &total.to_string()])));
    let steps = self.steps.clone();
    // Only one step is open at a time: the one the user clicked, else the first that is not done.
    let open = self.expanded.or(current);
    let cards: Vec<AnyElement> = steps
      .iter()
      .enumerate()
      .map(|(index, step)| self.step_card(index, step, current == Some(index), open == Some(index), cx).into_any_element())
      .collect();
    v_flex().id("guide").flex_1().min_h_0().overflow_y_scrollbar().child(
      v_flex()
        .w_full()
        .max_w(rems(50.))
        .mx_auto()
        .px_6()
        .py_6()
        .gap_4()
        .child(
          v_flex()
            .gap_1()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(tr(l, "guideHeading")))
            .child(div().text_color(c.text_secondary).child(tr(l, "appSubtitle"))),
        )
        .child(progress)
        .children(cards),
    )
  }

  /// A step: a header row (number or check, title, state) that opens and closes it, and, when open, the numbered
  /// instructions one per line with the step's buttons under them.
  fn step_card(&mut self, index: usize, step: &Step, current: bool, open: bool, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    let l = self.language();
    let (badge_bg, badge_fg) = if step.done {
      (c.success, c.on_accent)
    } else if current {
      (c.accent, c.on_accent)
    } else {
      (c.surface_alt, c.text_secondary)
    };
    let badge = div()
      .size_8()
      .flex_none()
      .rounded_full()
      .flex()
      .items_center()
      .justify_center()
      .font_weight(FontWeight::SEMIBOLD)
      .bg(badge_bg)
      .text_color(badge_fg)
      .child(if step.done { "✓".to_string() } else { (index + 1).to_string() });
    let (status, status_color) = if step.done {
      (tr(l, "done"), c.success)
    } else if current {
      (tr(l, "next"), c.accent)
    } else {
      (tr(l, "todo"), c.text_secondary)
    };
    let header = h_flex()
      .id(("step-header", index))
      .w_full()
      .gap_3()
      .items_center()
      .cursor_pointer()
      .on_click(cx.listener(move |this, _, _, cx| {
        // Clicking the open step closes it (no step open until another is chosen).
        let open_now = this.expanded.or(this.steps.iter().position(|s| !s.done)) == Some(index);
        this.expanded = Some(if open_now { usize::MAX } else { index });
        cx.notify();
      }))
      .child(badge)
      .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(tr(l, &format!("step_{}_title", step.id))))
      .child(div().text_size(FONT_SIZE_SM).text_color(status_color).child(status))
      .child(div().text_color(c.text_secondary).child(if open { "▾" } else { "▸" }));
    let body = open.then(|| {
      let detail = if step.id == "developer" {
        // The TV asks for this Mac's address in its Developer Mode box, so it is told here.
        let mac = noxen_sdb::discover::local_ip().map_or_else(|| tr(l, "macIpUnknown").to_string(), |ip| ip.to_string());
        trf(l, "step_developer_detail", &[&mac])
      } else {
        tr(l, &format!("step_{}_detail", step.id))
      };
      // One line per `\n`: the numbered instructions are listed under each other, indented under the title.
      v_flex()
        .gap_3()
        .pl(px(44.))
        .child(v_flex().gap_1p5().text_color(c.text_secondary).children(detail.split('\n').map(|line| div().child(line.to_string()))))
        .child(h_flex().child(self.step_actions(step.id, cx)))
    });
    v_flex()
      .w_full()
      .gap_3()
      .px_4()
      .py_3()
      .rounded_lg()
      .border_1()
      .border_color(if current { c.accent } else { c.border })
      .bg(c.surface)
      .when(step.done && !open, |d| d.opacity(0.75))
      .child(header)
      .children(body)
  }

  fn token_row(&mut self, l: noxen_storage::Language, cx: &mut Context<Self>) -> impl IntoElement {
    h_flex()
      .gap_2()
      .child(div().w_80().child(Input::new(&self.token).small()))
      .child(Button::new("act-token-save").label(tr(l, "save")).small().primary().on_click(cx.listener(|this, _, _, cx| this.save_token(cx))))
      .child(Button::new("act-token-open").label(tr(l, "openTmdb")).small().ghost().on_click(cx.listener(|_, _, _, cx| cx.open_url(TMDB_API_PAGE))))
  }

  fn step_actions(&mut self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
    let l = self.language();
    match id {
      "toolchain" => self.job_button("act-check", &tr(l, "checkAgain"), Job::Doctor, false, cx).into_any_element(),
      "certificate" => h_flex()
        .gap_2()
        .flex_wrap()
        .child(self.tv_button("act-cert-create", &tr(l, "createCertificate"), |ip| Job::CreateCertificate { ip }, true, cx))
        .child(div().w_80().child(Input::new(&self.cert_folder).small()))
        .child(
          Button::new("act-cert-import")
            .label(tr(l, "importCertificate"))
            .small()
            .primary()
            .on_click(cx.listener(|this, _, _, cx| this.import_certificate(cx))),
        )
        .into_any_element(),
      "token" => {
        let saved = self.steps.iter().any(|step| step.id == "token" && step.done);
        let note = saved.then(|| div().text_sm().text_color(colors(cx).text_secondary).child(tr(l, "tokenSaved")));
        v_flex().gap_2().children(note).child(self.token_row(l, cx)).into_any_element()
      }
      "account" => self.job_button("act-account", &tr(l, "connectTmdb"), Job::TmdbLogin, true, cx).into_any_element(),
      "developer" => {
        let label = if self.finding { tr(l, "findingTv") } else { tr(l, "findTv") };
        Button::new("act-find-tv")
          .label(label)
          .small()
          .primary()
          .disabled(self.finding)
          .on_click(cx.listener(|this, _, window, cx| this.find_tv(false, window, cx)))
          .into_any_element()
      }
      "connect" => self.tv_button("act-connect", &tr(l, "connect"), |ip| Job::Connect { ip }, false, cx).into_any_element(),
      "deploy" => self.tv_button("act-deploy", &tr(l, "deploy"), |ip| Job::Deploy { ip }, true, cx).into_any_element(),
      _ => div().into_any_element(),
    }
  }
}
