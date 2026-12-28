//! Help › Report a Bug, and the macOS menu bar behind its page. A test binary of its own: the page
//! is one switch for the whole process.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use std::rc::Rc;

use craft_publik::report;
use serde_json::json;
use vectorcraft_engine::Session;
use vectorcraft_ui_egui::native_menu::{self, Backend, Event, Item, MenuBar, NativeMenu};
use vectorcraft_ui_egui::{VectorcraftApp, shortcuts, unsaved};

/// The menu bar the app showed last, and what is chosen in it next.
#[derive(Clone, Default)]
struct Bar(Rc<RefCell<(MenuBar, Vec<Event>)>>);

impl Backend for Bar {
    fn sync(&mut self, bar: &MenuBar) {
        self.0.borrow_mut().0 = bar.clone();
    }
    fn drain(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.0.borrow_mut().1)
    }
}

impl Bar {
    fn item(&self, command: &str) -> Item {
        self.0.borrow().0.items().into_iter().find(|it| it.command == Some(command)).unwrap().clone()
    }
    fn click(&self, command: &str) {
        let item = self.item(command);
        self.0.borrow_mut().1.push(Event::Click(item));
    }
}

/// One frame in the order of the desktop app: the page is drawn in place of the app.
fn frame(app: &mut VectorcraftApp, ctx: &egui::Context) {
    // A window: egui's own default is 10000 points wide, more than a texture holds. The canvas, which a
    // thread draws, then panicked in the frame that showed it.
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0)));
    let mut raw = egui::RawInput { screen_rect, max_texture_side: Some(8192), ..Default::default() };
    app.raw_input_hook(ctx, &mut raw);
    let mut out = ctx.run_ui(raw, |ui| {
        if report::is_open() {
            native_menu::run_covered(app, ui.ctx());
        }
        if !report::is_open() {
            app.covered = false;
            app.ui(ui);
        }
    });
    out.textures_delta.clear();
}

#[test]
fn the_menu_opens_the_page_and_behind_it_only_quit_runs_which_asks_about_unsaved_work() {
    let bar = Bar::default();
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.services.native_menu = Some(NativeMenu::new(Box::new(bar.clone())));
    app.run("file.new", json!({"width": 100, "height": 100})).unwrap();
    app.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap();
    let ctx = egui::Context::default();
    for _ in 0..3 {
        frame(&mut app, &ctx);
    }
    let item = bar.item("help.reportBug");
    assert_eq!((item.label.as_str(), item.enabled), ("Report a Bug", true));
    bar.click("help.reportBug");
    frame(&mut app, &ctx);
    assert!(report::is_open());

    // The menus are grey but for what works on the page. A click that raced it never runs.
    let rulers = app.ui.view.rulers;
    assert!(bar.item("view.rulers").enabled);
    bar.click("view.rulers");
    frame(&mut app, &ctx);
    let on = |command| bar.item(command).enabled;
    assert!(!on("view.rulers") && !on("file.newDialog") && on("edit.paste") && on("app.quit"));
    report::close();
    frame(&mut app, &ctx);
    assert!(bar.item("view.rulers").enabled && app.ui.view.rulers == rulers);

    // Cmd+Q asks about the document, over the app and not behind the page.
    report::open();
    bar.0.borrow_mut().1.push(Event::Key(shortcuts::parse("Cmd+Q").unwrap()));
    frame(&mut app, &ctx);
    assert!(!report::is_open());
    assert_eq!(app.ui.dialog.as_ref().map(|d| d.kind.as_str()), Some(unsaved::KIND));
}
