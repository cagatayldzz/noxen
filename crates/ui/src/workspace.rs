//! The window state and the layout: title band with the TV address, activity bar, sidebar (Settings only) and main area.

use crate::{
  i18n::{tr, trf},
  sidebar::SettingsPage,
  theme::{apply_theme, colors, FONT_SIZE},
  TITLE_BAR_HEIGHT,
};
use gpui_kit::{
  component::{
    h_flex,
    input::{Input, InputState},
    notification::Notification,
    select::{SelectEvent, SelectState},
    v_flex, ActiveTheme as _, IndexPath, Sizable as _, TitleBar, WindowExt as _,
  },
  *,
};
use noxen_activity::{load, Entry};
use noxen_storage::{data_dir, Language, Settings, ThemePreference};
use noxen_tizen::{guide, jobs::Job, settings};
use std::path::PathBuf;

const HISTORY_LIMIT: usize = 200;

/// Marks the "working…" toast, so it can be taken away when the work is done.
struct Progress;

/// What the main area shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
  Guide,
  History,
  Settings,
}

pub struct Workspace {
  pub(crate) settings: Settings,
  /// Set when `settings.json` could not be read; saving is then refused so the file is never overwritten.
  settings_locked: bool,
  pub(crate) page: Page,
  pub(crate) settings_page: SettingsPage,
  pub(crate) entries: Vec<Entry>,
  pub(crate) steps: Vec<guide::Step>,
  /// The guide step the user opened; none: the first step that is not done is open.
  pub(crate) expanded: Option<usize>,
  pub(crate) selected: usize,
  /// Name of the step that is running; steps run one at a time.
  pub(crate) running: Option<&'static str>,
  window: AnyWindowHandle,
  /// True while the network is searched for the TV.
  pub(crate) finding: bool,
  pub(crate) tv_ip: Entity<InputState>,
  pub(crate) token: Entity<InputState>,
  pub(crate) cert_folder: Entity<InputState>,
  pub(crate) language_select: Entity<SelectState<Vec<SharedString>>>,
  root: PathBuf,
  task: Option<Task<()>>,
  task_find: Option<Task<()>>,
  _subscriptions: Vec<Subscription>,
}

impl Workspace {
  pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
    settings::migrate_secrets();
    let (settings, settings_locked) = match Settings::load(&data_dir().join("settings.json")) {
      Ok(settings) => (settings, false),
      Err(_) => (Settings::default(), true),
    };
    apply_theme(settings.theme, window, cx);
    let l = settings.language;
    // The workspace root: the Cargo workspace this executable was built from.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap_or_default();
    let tv_ip = cx.new(|cx| InputState::new(window, cx).placeholder(tr(l, "tvIpPlaceholder")));
    // The saved token is already in the box (hidden), so it never looks like it has to be typed again.
    let saved_token = settings::tmdb_token().unwrap_or_default();
    let token = cx.new(|cx| InputState::new(window, cx).placeholder(tr(l, "tmdbTokenPlaceholder")).masked(true).default_value(saved_token));
    let cert_folder = cx.new(|cx| InputState::new(window, cx).placeholder(tr(l, "certFolderPlaceholder")));
    let names: Vec<SharedString> = Language::ALL.iter().map(|language| SharedString::new_static(language.native_name())).collect();
    let selected_language = Language::ALL.iter().position(|language| *language == settings.language).map(IndexPath::new);
    let language_select = cx.new(|cx| SelectState::new(names, selected_language, window, cx));
    let subscription = cx.subscribe_in(&language_select, window, |this, _, event: &SelectEvent<Vec<SharedString>>, window, cx| {
      let SelectEvent::Confirm(Some(name)) = event else { return };
      if let Some(language) = Language::ALL.iter().find(|language| language.native_name() == name.as_ref()) {
        this.set_language(*language, window, cx);
      }
    });
    let mut this = Self {
      settings,
      settings_locked,
      page: Page::Guide,
      settings_page: SettingsPage::General,
      entries: Vec::new(),
      steps: Vec::new(),
      expanded: None,
      selected: 0,
      running: None,
      window: window.window_handle(),
      finding: false,
      tv_ip,
      token,
      cert_folder,
      language_select,
      root,
      task: None,
      task_find: None,
      _subscriptions: vec![subscription],
    };
    this.refresh();
    // The TV is looked for as soon as the app opens, so its address is usually already typed.
    this.find_tv(true, window, cx);
    this
  }

  /// Reloads the history and re-detects the state of every guide step.
  pub(crate) fn refresh(&mut self) {
    self.entries = load(&data_dir(), HISTORY_LIMIT);
    self.steps = guide::steps(&self.entries);
    self.expanded = None;
    self.selected = 0;
  }

  pub(crate) fn language(&self) -> Language {
    self.settings.language
  }

  pub(crate) fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
    if self.settings.language == language {
      return;
    }
    self.settings.language = language;
    for (input, key) in [(&self.tv_ip, "tvIpPlaceholder"), (&self.token, "tmdbTokenPlaceholder"), (&self.cert_folder, "certFolderPlaceholder")] {
      input.update(cx, |input, cx| input.set_placeholder(tr(language, key), window, cx));
    }
    self.save_settings(cx);
    cx.notify();
  }

  pub(crate) fn set_theme(&mut self, theme: ThemePreference, window: &mut Window, cx: &mut Context<Self>) {
    if self.settings.theme == theme {
      return;
    }
    self.settings.theme = theme;
    apply_theme(theme, window, cx);
    self.save_settings(cx);
    cx.notify();
  }

  fn save_settings(&mut self, cx: &mut Context<Self>) {
    if self.settings_locked {
      eprintln!("settings.json is unreadable; not overwriting it");
      return;
    }
    if let Err(error) = self.settings.save(&data_dir().join("settings.json")) {
      eprintln!("Could not save the settings: {error}");
    }
    cx.notify();
  }

  pub(crate) fn start(&mut self, job: Job, cx: &mut Context<Self>) {
    if self.running.is_some() {
      return;
    }
    self.running = Some(job.name());
    let working = trf(self.language(), "running", &[&tr(self.language(), job.name())]);
    // Deferred: a click handler is already inside the window's update.
    let window = self.window;
    cx.defer(move |cx| {
      cx.update_window(window, |_, window, cx| window.push_notification(Notification::info(working).id::<Progress>().autohide(false), cx)).ok();
    });
    let root = self.root.clone();
    self.task = Some(cx.spawn(async move |this, cx| {
      let entry = cx.background_spawn(async move { job.run_recorded(&root, &data_dir()) }).await;
      this
        .update(cx, |this, cx| {
          this.running = None;
          cx.update_window(this.window, |_, window, cx| window.remove_notification::<Progress>(cx)).ok();
          // The guide has no output pane, so the result is told in a toast: the last line says what went wrong.
          let line = entry.output.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or_default().chars().take(140).collect::<String>();
          let note = if entry.ok { Notification::success(line) } else { Notification::error(line) };
          cx.update_window(this.window, |_, window, cx| window.push_notification(note, cx)).ok();
          this.refresh();
          cx.notify();
        })
        .ok();
    }));
    cx.notify();
  }

  /// The TV address typed at the top. Empty: tells the user to type it (a button that did nothing looked broken).
  pub(crate) fn ip(&mut self, window: &mut Window, cx: &mut Context<Self>) -> String {
    let ip = self.tv_ip.read(cx).value().trim().to_string();
    if ip.is_empty() {
      window.push_notification(Notification::warning(tr(self.language(), "tvIpNeeded")), cx);
    }
    ip
  }

  /// Looks for the TV in this Mac's network (Developer Mode on) and types its address in the field at the top.
  ///
  /// `quiet` (the search at startup): no toasts unless the TV is found, and an address already typed stays.
  pub(crate) fn find_tv(&mut self, quiet: bool, window: &mut Window, cx: &mut Context<Self>) {
    if self.finding {
      return;
    }
    self.finding = true;
    let l = self.language();
    if !quiet {
      window.push_notification(Notification::info(tr(l, "findingTv")).id::<Progress>().autohide(false), cx);
    }
    self.task_find = Some(cx.spawn_in(window, async move |this, cx| {
      let found = cx.background_spawn(async { noxen_sdb::discover::find_tvs() }).await;
      this
        .update_in(cx, |this, window, cx| {
          this.finding = false;
          window.remove_notification::<Progress>(cx);
          match found.first() {
            Some(_) if quiet && !this.tv_ip.read(cx).value().trim().is_empty() => {}
            Some(ip) => {
              this.tv_ip.update(cx, |input, cx| input.set_value(ip.to_string(), window, cx));
              let others = if found.len() > 1 { trf(l, "foundTvMore", &[&found.len().to_string()]) } else { "".into() };
              window.push_notification(Notification::success(format!("{} {ip}. {others}", tr(l, "foundTv"))), cx);
            }
            None if quiet => {}
            None => window.push_notification(Notification::warning(tr(l, "noTvFound")), cx),
          }
          cx.notify();
        })
        .ok();
    }));
    cx.notify();
  }

  /// Imports the certificate folder typed in the guide.
  pub(crate) fn import_certificate(&mut self, cx: &mut Context<Self>) {
    let folder = self.cert_folder.read(cx).value().trim().trim_matches('\'').to_string();
    if !folder.is_empty() {
      self.start(Job::Certificate { folder: folder.into() }, cx);
    }
  }

  pub(crate) fn save_token(&mut self, cx: &mut Context<Self>) {
    let token = self.token.read(cx).value().trim().to_string();
    if token.is_empty() {
      return;
    }
    match settings::save_tmdb_token(&token) {
      Ok(()) => self.refresh(),
      // The Keychain can refuse (locked, or access denied): say so instead of looking saved.
      Err(error) => {
        let window = self.window;
        cx.defer(move |cx| {
          cx.update_window(window, |_, window, cx| window.push_notification(Notification::error(error.to_string()), cx)).ok();
        });
      }
    }
    cx.notify();
  }

  fn title_band(&self, cx: &mut Context<Self>) -> impl IntoElement {
    let c = colors(cx);
    TitleBar::new()
      .h(TITLE_BAR_HEIGHT)
      .pl(px(96.))
      .bg(c.rail)
      .border_b_1()
      .border_color(c.border)
      .child(div().font_weight(FontWeight::SEMIBOLD).child("Noxen"))
      .child(h_flex().flex_1().justify_end().gap_2().pr_3().items_center().child(div().w_56().child(Input::new(&self.tv_ip).small())))
  }
}

impl Render for Workspace {
  fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let main = match self.page {
      Page::Guide => self.render_guide(cx).into_any_element(),
      Page::History => self.render_history(cx).into_any_element(),
      Page::Settings => self.render_settings(cx).into_any_element(),
    };
    let sidebar = (self.page == Page::Settings).then(|| self.render_sidebar(cx));
    let body =
      h_flex().flex_1().min_h_0().child(self.render_rail(cx)).children(sidebar).child(v_flex().flex_1().h_full().min_w_0().min_h_0().child(main));
    v_flex().size_full().bg(theme.background).text_color(theme.foreground).text_size(FONT_SIZE).child(self.title_band(cx)).child(body)
  }
}
