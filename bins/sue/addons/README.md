# Add-ons

Add-ons are plain Rust built into Sue. Put a `.rs` file in this folder and
build Sue: the build finds it and calls its `pub fn register()`. There is no
list to edit, no loader and no second program.

Sue's own add-ons (the Start panel with Welcome, New and Open, and its
banner and profile picture from `~/.config/sue/assets/`) are the
`crates/sue-addon` crate; `welcome.rs` here registers them. To change the
Start panel, edit `crates/sue-addon/src/welcome.rs`.

An add-on implements `sue_wm::HubAddon` and is one of two kinds:

- `AddonPlace::Start`: it draws in the Start panel, after Welcome, New and
  Open (a row of your own buttons).
- `AddonPlace::Window`: it is a window of its own on Home, a dockable panel
  that tabs, resizes and keeps its place. Up to 8.

`AddonPlace::StartPanel` (or an `id()` of `start`) replaces the whole Start
panel, so the welcome area can be yours.

In `ui` use `cx.theme` for colors and sizes, and ask Sue for things with
`cx.command("file.open")` or `cx.request(ShellRequest::...)`.

## Example: a Start button and a notes window

Save as `bins/sue/addons/my_things.rs`:

```rust
use sue_wm::{AddonCx, AddonPlace, HubAddon, register_hub_addon};

struct Shortcut;

impl HubAddon for Shortcut {
    fn id(&self) -> &str {
        "my-shortcut"
    }
    fn title(&self) -> String {
        "Shortcut".to_owned()
    }
    fn place(&self) -> AddonPlace {
        AddonPlace::Start
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut AddonCx<'_>) {
        if ui.button("Open recent").clicked() {
            cx.command("file.open");
        }
    }
}

struct Notes {
    text: String,
}

impl HubAddon for Notes {
    fn id(&self) -> &str {
        "my-notes"
    }
    fn title(&self) -> String {
        "Notes".to_owned()
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut AddonCx<'_>) {
        ui.text_edit_multiline(&mut self.text);
    }
}

pub fn register() {
    register_hub_addon(Box::new(Shortcut));
    register_hub_addon(Box::new(Notes { text: String::new() }));
}
```

Window slots follow the order of the ids, so a saved layout keeps pointing
at the same add-on. Keep an add-on's id the same once you have used it.
