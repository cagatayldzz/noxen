//! Startup: initializes the Kit, opens the window, binds keys and the menu.

use gpui_kit::{component::TitleBar, *};
use noxen_ui::{install_fonts, Assets, Quit, Workspace, MIN_HEIGHT, MIN_WIDTH, TITLE_BAR_HEIGHT};

pub fn run() {
  let app = gpui_kit::application().with_assets(Assets);
  app.on_reopen(|cx| {
    if cx.windows().is_empty() {
      open_window(cx);
    }
    cx.activate(true);
  });
  app.run(|cx| {
    gpui_kit::init(cx);
    install_fonts(cx);
    cx.activate(true);
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus(vec![Menu::new("Noxen").items([MenuItem::action("Quit Noxen", Quit)])]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    open_window(cx);
  });
}

fn open_window(cx: &mut App) {
  let options = WindowOptions {
    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1100.), px(720.)), cx))),
    window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
    titlebar: Some(TitlebarOptions { traffic_light_position: Some(point(px(18.), TITLE_BAR_HEIGHT / 2. - px(6.))), ..TitleBar::title_bar_options() }),
    ..TitleBar::window_options()
  };
  gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Workspace::new(window, cx))).detach_and_log_err(cx);
}
