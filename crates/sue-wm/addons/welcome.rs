//! Welcome to Sue: the Start panel of Sue's Home, with the New and Open
//! buttons. Edit it, or delete it to get Sue's built-in one back. Sue
//! compiles it with `rustc` the first time it runs and again whenever you
//! change it. Other scripts in this folder add their own buttons and
//! windows; `sdk.rs` says what a script can use.

#[path = "sdk.rs"]
mod sdk;

use sdk::{App, Place, Ui, run};

struct Welcome;

impl App for Welcome {
    fn view(&self, ui: &mut Ui) {
        ui.row(|ui| {
            ui.heading("@hub-welcome");
            ui.right(|ui| {
                ui.command_button("file.open", "@hub-open", false, "open", "@hub-open-hint");
                ui.new_button("@hub-new", true, "plus", "@hub-new-hint");
            });
        });
    }
}

fn main() {
    run("@hub-welcome", Place::StartPanel, "home", Welcome);
}
