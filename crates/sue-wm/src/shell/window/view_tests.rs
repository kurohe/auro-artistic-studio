//! Tests of the applets' views as tiles of the vertical strip.

use std::sync::{Arc, Mutex};

use sue_core::{Arena, UndoStack};
use sue_platform::{HeadlessWindows, NoTextures};
use sue_rice::{HardwareProfile, RiceSchema};

use super::*;
use crate::{
    AppletContext, AppletManifest, AppletRole, Applets, Catalog, Launchpad, ShellRequest,
    SueApplet, Theme, Transport, Typing, WmConfig, WorkList, World,
};

/// What the viewer heard: each view drawn (with the room it had), each
/// click on its button, its page drawn, each view closed.
#[derive(Default)]
struct Heard {
    drawn: Vec<(String, Rect)>,
    clicked: Vec<String>,
    pages: usize,
    closed: Vec<String>,
}

/// A studio with a page and views, each view one button filling it.
struct Viewer(Arc<Mutex<Heard>>);

impl SueApplet for Viewer {
    fn manifest(&self) -> AppletManifest {
        AppletManifest::new(
            "viewer",
            "Viewer",
            AppletRole::Studio,
            crate::icons::Icon::AppGeneric,
        )
    }

    fn page_ui(&mut self, ui: &mut Ui, _cx: &mut AppletContext<'_>) {
        self.0.lock().unwrap().pages += 1;
        // A button where the views have theirs: a click meant for a view
        // must not reach it.
        let _ = ui.button("page");
    }

    fn view_ui(&mut self, view: &str, ui: &mut Ui, _cx: &mut AppletContext<'_>) {
        let room = ui.max_rect();
        let clicked = ui.add_sized(room.size(), egui::Button::new(view)).clicked();
        let mut heard = self.0.lock().unwrap();
        heard.drawn.push((view.to_owned(), room));
        if clicked {
            heard.clicked.push(view.to_owned());
        }
    }

    fn view_closed(&mut self, view: &str, _cx: &mut AppletContext<'_>) {
        self.0.lock().unwrap().closed.push(view.to_owned());
    }
}

/// Everything a shell draws with.
struct Rig {
    world: World,
    history: UndoStack<World>,
    typing: Typing,
    applets: Applets,
    catalog: Catalog,
    transport: Transport,
    requests: Vec<ShellRequest>,
    work: WorkList,
    transfers: crate::Transfers,
    shell: Shell,
    heard: Arc<Mutex<Heard>>,
}

const SCREEN: [f32; 2] = [1440.0, 900.0];

impl Rig {
    fn new(form: FormFactor) -> Self {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let mut launchpad = Launchpad::new();
        let shared = Arc::clone(&heard);
        launchpad
            .register(move || Box::new(Viewer(Arc::clone(&shared))))
            .unwrap();
        let mut rice = RiceSchema::new();
        crate::register_rice(&mut rice).unwrap();
        rice.register_all(&launchpad.rice_declarations()).unwrap();
        let world = World {
            arena: Arena::new(),
            rice,
        };
        let mut shell = Shell::new(
            WmConfig::from_rice(&world.rice).unwrap(),
            Theme::from_rice(&world.rice),
            HardwareProfile::Balanced,
            60,
            form,
        );
        let applets = launchpad.instantiate();
        shell.open(viewer(), &applets);
        Self {
            world,
            history: UndoStack::new(),
            typing: Typing::default(),
            applets,
            catalog: Catalog::default(),
            transport: Transport::default(),
            requests: Vec::new(),
            work: WorkList::default(),
            transfers: crate::Transfers::default(),
            shell,
            heard,
        }
    }

    fn with<R>(&mut self, work: impl FnOnce(&mut Shell, &mut ShellIo<'_>) -> R) -> R {
        let mut io = ShellIo {
            world: &mut self.world,
            history: &mut self.history,
            sue_history: None,
            typing: &mut self.typing,
            applets: &mut self.applets,
            catalog: &self.catalog,
            textures: &mut NoTextures,
            audio: None,
            transport: &mut self.transport,
            requests: &mut self.requests,
            work: &self.work,
            transfers: &mut self.transfers,
            fps: None,
        };
        work(&mut self.shell, &mut io)
    }

    /// Hands `request` to the shell, as the runtime does.
    fn ask(&mut self, request: ShellRequest) {
        let left = self.with(|shell, io| shell.handle(request, io, Instant::now()));
        assert!(left.is_none(), "the shell takes it");
    }

    /// One frame of the main window.
    fn frame(&mut self, host: &mut HeadlessWindows) {
        host.sync(&[], 1.0);
        self.with(|shell, io| {
            host.main_frame(0, &[], |ui| shell.ui(ui, io, Instant::now()));
        });
    }

    fn frames(&mut self, host: &mut HeadlessWindows, count: usize) {
        for _ in 0..count {
            self.frame(host);
        }
    }
}

fn viewer() -> AppletId {
    AppletId::new("viewer").unwrap()
}

fn open(view: &str, title: &str) -> ShellRequest {
    ShellRequest::OpenView {
        applet: viewer(),
        view: view.to_owned(),
        title: title.to_owned(),
    }
}

/// A rig with a host, the strip settled after `open`ing each of `views`.
fn strip_of(form: FormFactor, views: &[&str]) -> (Rig, HeadlessWindows) {
    let mut rig = Rig::new(form);
    let ctx = egui::Context::default();
    let mut host = HeadlessWindows::new(&ctx, SCREEN, 1.0);
    for view in views {
        rig.ask(open(view, view));
    }
    rig.frames(&mut host, 240);
    (rig, host)
}

#[test]
fn a_view_is_a_tile_of_the_strip_never_a_window_of_its_own() {
    let (rig, host) = strip_of(FormFactor::Desktop, &["canvas"]);
    assert!(host.windows().is_empty());
    let (tile, close) = rig.shell.view_rects(&view_key(&viewer(), "canvas")).unwrap();
    let page = rig.shell.page_rect();
    assert!(page.contains_rect(tile), "{tile:?} on {page:?}");
    assert!(tile.width() < page.width(), "padding at the sides");
    assert!(tile.top() > page.top(), "and above");
    assert!(tile.contains_rect(close));
}

#[test]
fn tiles_run_down_the_page_with_the_main_interface_first() {
    let (mut rig, mut host) = strip_of(FormFactor::Desktop, &["a", "b"]);
    let page = rig.shell.page_rect();
    let rect = |rig: &Rig, view: &str| rig.shell.view_rects(&view_key(&viewer(), view));
    // The last opened is in focus: padded in from the page's top, the one
    // before it above it and out of the page.
    let (b, _) = rect(&rig, "b").unwrap();
    assert!(b.top() > page.top() && b.top() < page.top() + 100.0, "{b:?}");
    assert!(rect(&rig, "a").is_none(), "a is out of the page");
    // Moving the focus up brings the strip down, tile by tile.
    rig.shell.focus_view(1);
    rig.frames(&mut host, 240);
    let (a, _) = rect(&rig, "a").unwrap();
    assert!((a.top() - b.top()).abs() < 1.0, "a is where b was");
    let (b2, _) = rect(&rig, "b").unwrap();
    assert!(b2.top() >= a.bottom(), "b is under a");
    // And to the main interface, the first tile.
    rig.shell.focus_view(0);
    rig.frames(&mut host, 240);
    assert!(rect(&rig, "a").is_some_and(|(a, _)| a.top() >= page.bottom() - 40.0));
    assert_eq!(rig.shell.focus, 0);
}

#[test]
fn asking_again_for_an_open_view_moves_the_strip_to_it_without_moving_it() {
    let (mut rig, mut host) = strip_of(FormFactor::Desktop, &["a", "b"]);
    rig.ask(open("a", "A again"));
    rig.frames(&mut host, 240);
    assert_eq!(rig.shell.views().len(), 2);
    assert_eq!(rig.shell.views()[0], view_key(&viewer(), "a"));
    assert_eq!(rig.shell.focus, 1);
}

#[test]
fn closing_the_focused_tile_rests_the_strip_on_the_one_before() {
    let (mut rig, mut host) = strip_of(FormFactor::Desktop, &["a", "b"]);
    let key = view_key(&viewer(), "b");
    rig.with(|shell, io| shell.close_view(&key, io, Instant::now()));
    rig.frames(&mut host, 240);
    assert_eq!(rig.shell.views(), vec![view_key(&viewer(), "a")]);
    assert_eq!(rig.shell.focus, 1);
    assert_eq!(rig.heard.lock().unwrap().closed, vec!["b".to_owned()]);
    let key = view_key(&viewer(), "a");
    rig.with(|shell, io| shell.close_view(&key, io, Instant::now()));
    assert_eq!(rig.shell.focus, 0, "the main interface is left");
}

#[test]
fn on_a_phone_a_tile_is_the_pages_width() {
    let (rig, _host) = strip_of(FormFactor::Mobile, &["canvas"]);
    let (tile, _) = rig.shell.view_rects(&view_key(&viewer(), "canvas")).unwrap();
    let page = rig.shell.page_rect();
    assert!((tile.width() - page.width()).abs() < 1.0);
}
