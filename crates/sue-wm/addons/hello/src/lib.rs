//! A window on Sue's Home with a counter: plain Rust, drawn with Sue's own
//! `egui::Ui`. Nothing to parse and nothing to send.

use sue_wm::{AddonCx, AddonPlace, HubAddon, export_addon};

struct Hello {
    clicks: u32,
}

impl HubAddon for Hello {
    fn id(&self) -> &str {
        "hello"
    }

    fn title(&self) -> String {
        "Hello".to_owned()
    }

    fn place(&self) -> AddonPlace {
        AddonPlace::Window
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AddonCx<'_>) {
        ui.heading("Hello from an add-on");
        if ui.button(format!("Clicked {} times", self.clicks)).clicked() {
            self.clicks += 1;
        }
        if ui.button("Open a file").clicked() {
            cx.command("file.open");
        }
    }
}

export_addon!(Hello { clicks: 0 });
