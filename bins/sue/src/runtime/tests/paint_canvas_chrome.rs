//! Sue Paint's canvas chrome (P4-1f), through the whole runtime: the tab
//! strip, a canvas in a window of its own (gap CT-16, on P3-20's views),
//! New Window as a tab of its own (CC-6), pictures dropped on the canvas
//! (X-7, H-7), the status strip and the scroll bars.

use std::sync::Arc;

use super::*;
use sue_platform::WindowSupport;

fn paint_id() -> AppletId {
    AppletId::new(sue_paint::ID).unwrap()
}

/// A file dropped on Sue's window, as the system hands it over.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

/// One frame of Sue's main window with `events` and the files `dropped`;
/// the whole of what it drew. The driver's texts follow it.
fn main_frame(
    driver: &mut PaintDriver,
    events: Vec<egui::Event>,
    dropped: &[PathBuf],
) -> egui::FullOutput {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
        events,
        dropped_files: dropped
            .iter()
            .map(|path| Arc::new(Dropped(path.clone())) as egui::DroppedFileHandle)
            .collect(),
        time: Some(driver.ctx.input(|input| input.time) + 0.016),
        ..egui::RawInput::default()
    };
    driver.now += Duration::from_millis(16);
    let (runtime, now) = (&mut driver.runtime, driver.now);
    let mut output = driver
        .ctx
        .run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, now));
    output.textures_delta.clear();
    driver.texts = text_rects(&output);
    output
}

/// One frame of the window of the view named `key`, 960 by 640 points,
/// with `events`, as the desktop host draws it; what it drew.
fn view_frame(driver: &mut PaintDriver, key: &str, events: Vec<egui::Event>) -> egui::FullOutput {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(960.0, 640.0))),
        events,
        // The window's own clock, which goes on while only it is drawn.
        time: Some(
            driver
                .ctx
                .input_for(sue_platform::windows::viewport_of(key), |input| input.time)
                .max(driver.ctx.input(|input| input.time))
                + 0.016,
        ),
        ..egui::RawInput::default()
    };
    driver.now += Duration::from_millis(16);
    let (runtime, now) = (&mut driver.runtime, driver.now);
    let mut output = sue_platform::windows::window_pass(&driver.ctx, key, raw, |ui| {
        runtime.window_ui(key, ui, &mut NoTextures, now);
    });
    output.textures_delta.clear();
    output
}

/// A click at `at` in the window of view `key`.
fn click_in_view(driver: &mut PaintDriver, key: &str, at: Pos2) {
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    view_frame(driver, key, vec![egui::Event::PointerMoved(at)]);
    view_frame(driver, key, vec![press(true)]);
    view_frame(driver, key, vec![press(false)]);
    view_frame(driver, key, Vec::new());
}

/// The pictures drawn as pictures this frame: without textures (as in
/// these tests) the view fills the picture's quad with one light gray
/// (faded with what it is drawn in), so each such quad is a canvas on
/// screen. Their rects.
fn pictures_drawn(output: &egui::FullOutput) -> Vec<egui::Rect> {
    fn walk(shape: &egui::Shape, found: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, found);
                }
            }
            egui::Shape::Path(path)
                if path.closed && path.points.len() == 4 && is_ground(path.fill) =>
            {
                found.push(egui::Rect::from_points(&path.points));
            }
            _ => {}
        }
    }
    /// The light gray of a picture without its texture, at any opacity.
    fn is_ground(fill: egui::Color32) -> bool {
        let [r, g, b, a] = fill.to_array();
        let gray = f32::from(r) * 255.0 / f32::from(a.max(1));
        a > 0 && r == g && g == b && (gray - 235.0).abs() < 2.5
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

/// The canvas Sue Paint works on now.
fn current(driver: &PaintDriver) -> sue_core::EntityId {
    driver
        .runtime
        .applets
        .get(&paint_id())
        .and_then(|applet| applet.focus())
        .expect("a canvas is current")
}

/// The name of picture `id`, as its tab reads it.
fn name_of(driver: &PaintDriver, id: sue_core::EntityId) -> String {
    driver
        .runtime
        .engine
        .world
        .arena
        .get_by_id(id)
        .unwrap()
        .name()
        .to_owned()
}

/// The tabs that read `name` (with a star while it has changes not
/// saved), left to right: the texts named so in the strip over the
/// canvas (the topmost row of them).
fn tabs_named(driver: &PaintDriver, name: &str) -> Vec<egui::Rect> {
    let starred = format!("{name}*");
    let mut found: Vec<egui::Rect> = driver
        .texts
        .iter()
        .filter(|(text, _)| text == name || *text == starred)
        .map(|(_, rect)| *rect)
        .collect();
    let Some(top) = found.iter().map(|rect| rect.top()).reduce(f32::min) else {
        return found;
    };
    found.retain(|rect| (rect.top() - top).abs() < 2.0);
    found.sort_by(|a, b| a.left().total_cmp(&b.left()));
    found
}

/// The window title Sue Paint asks for now (with the zoom in it).
fn title(driver: &PaintDriver) -> String {
    driver
        .runtime
        .applets
        .get(&paint_id())
        .and_then(|applet| applet.window_title(&driver.runtime.engine.world.arena))
        .unwrap_or_default()
}

/// A second canvas, made with Ctrl+N; it is current. Its id.
fn second_canvas(driver: &mut PaintDriver) -> sue_core::EntityId {
    let first = current(driver);
    driver.step(vec![key(egui::Key::N, egui::Modifiers::COMMAND)]);
    driver.step(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    driver.settle(30);
    let second = current(driver);
    assert_ne!(first, second, "Ctrl+N made a second canvas");
    second
}

/// The keys of the canvas views open now.
fn canvas_views(driver: &PaintDriver) -> Vec<String> {
    driver
        .runtime
        .shell
        .views()
        .into_iter()
        .filter(|key| key.contains("canvas:"))
        .collect()
}

#[test]
fn a_tabs_menu_moves_its_canvas_into_a_window_and_closing_the_canvas_closes_it() {
    let mut driver = PaintDriver::new("chrome-tab-menu");
    driver.runtime.shell.set_window_support(WindowSupport::Many);
    let second = second_canvas(&mut driver);
    let name = name_of(&driver, second);
    driver.settle(2);
    let tab = *tabs_named(&driver, &name).last().unwrap();
    let press = |pressed| egui::Event::PointerButton {
        pos: tab.center(),
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    driver.step(vec![egui::Event::PointerMoved(tab.center())]);
    driver.step(vec![press(true)]);
    driver.step(vec![press(false)]);
    driver.settle(3);
    for item in ["Save", "Close", "Canvas in Its Own Window"] {
        assert!(driver.rect_of(item).is_some(), "{item}: {:?}", driver.texts);
    }
    driver.click_text("Canvas in Its Own Window");
    assert_eq!(driver.runtime.windows().len(), 1);
    // Its window has a button that puts it back in the tabs.
    let view = driver.runtime.windows()[0].key.clone();
    let texts = text_rects(&view_frame(&mut driver, &view, Vec::new()));
    assert!(
        texts.iter().any(|(text, _)| text == "%"),
        "the zoom: {texts:?}"
    );
    // File, Close on the windowed canvas closes its window too.
    assert_eq!(current(&driver), second);
    driver.command("file.close");
    driver.settle(6);
    if let Some(dont) = driver.rect_of("Don't Save") {
        let _ = dont;
        driver.click_text("Don't Save");
    }
    driver.settle(4);
    assert!(
        driver.runtime.windows().is_empty(),
        "its window closed with it"
    );
}

/// A 4 by 4 picture file in `dir`, named `name`.
fn picture_file(dir: &std::path::Path, name: &str) -> PathBuf {
    let pixels: Vec<u8> = (0..16).flat_map(|_| [200, 40, 40, 255]).collect();
    let png = sue_io::encode_png_rgba(4, 4, &pixels).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, png).unwrap();
    path
}

#[test]
fn a_canvas_windows_button_puts_it_back_in_the_tabs() {
    let mut driver = PaintDriver::new("chrome-back");
    driver.runtime.shell.set_window_support(WindowSupport::Many);
    let second = second_canvas(&mut driver);
    driver.command("window.float");
    driver.settle(3);
    let view = driver.runtime.windows()[0].key.clone();
    view_frame(&mut driver, &view, Vec::new());
    // The button at the end of the window's status strip, which says it
    // puts the canvas back.
    let output = view_frame(&mut driver, &view, Vec::new());
    let strip = text_rects(&output)
        .into_iter()
        .find(|(text, _)| text == "%")
        .map(|(_, rect)| rect)
        .expect("the window's status strip");
    let button = egui::pos2(960.0 - 14.0, strip.center().y);
    view_frame(&mut driver, &view, vec![egui::Event::PointerMoved(button)]);
    let mut tip = Vec::new();
    for _ in 0..60 {
        tip = text_rects(&view_frame(&mut driver, &view, Vec::new()));
        if tip.iter().any(|(text, _)| text == "Back to the Tabs") {
            break;
        }
    }
    assert!(
        tip.iter().any(|(text, _)| text == "Back to the Tabs"),
        "its tooltip: {tip:?}"
    );
    click_in_view(&mut driver, &view, button);
    driver.settle(3);
    assert!(driver.runtime.windows().is_empty(), "the window closed");
    assert!(canvas_views(&driver).is_empty());
    assert_eq!(current(&driver), second, "back in the tabs, current");
}

/// Where the last frame of the main window laid the scroll bar `salt`.
fn bar_rect(driver: &PaintDriver, salt: &str) -> egui::Rect {
    driver
        .ctx
        .read_response(egui::Id::unique(salt))
        .unwrap_or_else(|| panic!("{salt} was drawn"))
        .rect
}

#[test]
fn a_tab_dragged_along_the_strip_changes_the_order_of_the_canvases() {
    let mut driver = PaintDriver::new("chrome-reorder");
    let first = current(&driver);
    let second = second_canvas(&mut driver);
    driver.settle(2);
    let name = name_of(&driver, first);
    let mut tabs = tabs_named(&driver, &name);
    if name != name_of(&driver, second) {
        tabs.extend(tabs_named(&driver, &name_of(&driver, second)));
        tabs.sort_by(|a, b| a.left().total_cmp(&b.left()));
    }
    assert_eq!(tabs.len(), 2, "{:?}", driver.texts);
    // The first tab, along the strip past the middle of the second.
    let to = egui::pos2(tabs[1].right() + 12.0, tabs[0].center().y);
    driver.drag(tabs[0].center(), to, egui::PointerButton::Primary);
    assert!(driver.runtime.windows().is_empty());
    assert!(canvas_views(&driver).is_empty(), "moved, not torn off");
    // Window, Canvas, 1 is now the canvas that was second.
    driver.command("window.canvas.0");
    driver.settle(2);
    assert_eq!(current(&driver), second);
    driver.command("window.canvas.1");
    driver.settle(2);
    assert_eq!(current(&driver), first);
}
