//! The window: a toolbar of steps, the history list on the left and the output of the selected entry on the right.

use crate::{format, TITLE_BAR_HEIGHT};
use gpui_kit::{
  component::{
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    scroll::ScrollableElement as _,
    tag::Tag,
    v_flex, ActiveTheme, Disableable as _, Sizable as _, TitleBar,
  },
  prelude::FluentBuilder as _,
  *,
};
use noxen_activity::{data_dir, load, Entry};
use noxen_tizen::jobs::Job;
use std::path::PathBuf;

const HISTORY_LIMIT: usize = 200;
const DEFAULT_PROFILE: &str = "noxen";

pub struct Workspace {
  entries: Vec<Entry>,
  selected: usize,
  /// Name of the step that is running; steps run one at a time.
  running: Option<&'static str>,
  tv_ip: Entity<InputState>,
  root: PathBuf,
  task: Option<Task<()>>,
}

impl Workspace {
  pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
    // The workspace root: the Cargo workspace this executable was built from.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap_or_default();
    let tv_ip = cx.new(|cx| InputState::new(window, cx).placeholder("TV IP, e.g. 192.168.1.20"));
    Self { entries: load(&data_dir(), HISTORY_LIMIT), selected: 0, running: None, tv_ip, root, task: None }
  }

  fn start(&mut self, job: Job, cx: &mut Context<Self>) {
    if self.running.is_some() {
      return;
    }
    self.running = Some(job.name());
    let root = self.root.clone();
    self.task = Some(cx.spawn(async move |this, cx| {
      cx.background_spawn(async move { job.run_recorded(&root, &data_dir()) }).await;
      this
        .update(cx, |this, cx| {
          this.running = None;
          this.entries = load(&data_dir(), HISTORY_LIMIT);
          this.selected = 0;
          cx.notify();
        })
        .ok();
    }));
    cx.notify();
  }

  fn ip(&self, cx: &App) -> String {
    self.tv_ip.read(cx).value().trim().to_string()
  }

  /// A button for a step that needs the TV address; does nothing until one is typed.
  fn tv_button(&self, id: &'static str, label: &'static str, make: fn(String) -> Job, cx: &mut Context<Self>) -> Button {
    Button::new(id).label(label).small().outline().disabled(self.running.is_some()).on_click(cx.listener(move |this, _, _, cx| {
      let ip = this.ip(cx);
      if !ip.is_empty() {
        this.start(make(ip), cx);
      }
    }))
  }

  fn step_button(&self, id: &'static str, label: &'static str, job: Job, cx: &mut Context<Self>) -> Button {
    Button::new(id)
      .label(label)
      .small()
      .outline()
      .disabled(self.running.is_some())
      .on_click(cx.listener(move |this, _, _, cx| this.start(job.clone(), cx)))
  }

  fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let profile = DEFAULT_PROFILE.to_string();
    let deploy_profile = profile.clone();
    h_flex()
      .gap_2()
      .p_3()
      .items_center()
      .border_b_1()
      .border_color(cx.theme().border)
      .child(self.step_button("doctor", "Doctor", Job::Doctor, cx))
      .child(self.step_button("build", "Build", Job::Build, cx))
      .child(self.step_button("package", "Package", Job::Package { profile }, cx))
      .child(div().w_56().child(Input::new(&self.tv_ip)))
      .child(self.tv_button("connect", "Connect", |ip| Job::Connect { ip }, cx))
      .child(self.tv_button("install", "Install", |ip| Job::Install { ip }, cx))
      .child(self.tv_button("run", "Run", |ip| Job::Run { ip }, cx))
      .child(Button::new("deploy").label("Deploy").small().primary().disabled(self.running.is_some()).on_click(cx.listener(move |this, _, _, cx| {
        let ip = this.ip(cx);
        if !ip.is_empty() {
          this.start(Job::Deploy { ip, profile: deploy_profile.clone() }, cx);
        }
      })))
      .child(div().flex_1())
      .children(self.running.map(|name| Tag::info().child(format!("running {name}…"))))
  }

  fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let rows = self.entries.iter().enumerate().map(|(index, entry)| {
      let tag = if entry.ok { Tag::success().child("ok") } else { Tag::danger().child("failed") };
      h_flex()
        .id(("entry", entry.at * 1000 + index as u64))
        .w_full()
        .gap_2()
        .px_3()
        .py_2()
        .items_center()
        .cursor_pointer()
        .when(index == self.selected, |row| row.bg(theme.list_active))
        .on_click(cx.listener(move |this, _, _, cx| {
          this.selected = index;
          cx.notify();
        }))
        .child(tag)
        .child(div().flex_1().child(entry.step.clone()))
        .child(div().text_xs().text_color(theme.muted_foreground).child(format!("{} · {}", format::ago(entry.at), format::duration(entry.millis))))
    });
    let body = if self.entries.is_empty() {
      div().p_4().text_color(theme.muted_foreground).child("Nothing has run on this Mac yet. Start with Doctor.").into_any_element()
    } else {
      v_flex().children(rows).into_any_element()
    };
    v_flex().id("history").w(px(380.)).h_full().border_r_1().border_color(theme.border).overflow_y_scrollbar().child(body)
  }

  fn output(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let text = self.entries.get(self.selected).map(|entry| entry.output.clone()).unwrap_or_default();
    v_flex()
      .id("output")
      .flex_1()
      .min_w_0()
      .h_full()
      .p_4()
      .overflow_y_scrollbar()
      .font_family("Menlo")
      .text_xs()
      .text_color(theme.foreground)
      .child(text)
  }
}

impl Render for Workspace {
  fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme().clone();
    v_flex()
      .size_full()
      .bg(theme.background)
      .text_color(theme.foreground)
      .child(
        TitleBar::new()
          .h(TITLE_BAR_HEIGHT)
          .pl(px(96.))
          .border_b_1()
          .border_color(theme.border)
          .child(div().font_weight(FontWeight::SEMIBOLD).child("Noxen")),
      )
      .child(self.toolbar(cx))
      .child(h_flex().flex_1().min_h_0().child(self.list(cx)).child(self.output(cx)))
  }
}
