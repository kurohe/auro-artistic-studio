#![allow(dead_code)]
//! The Sue add-on SDK: what a script in `~/.config/sue/addons/` uses to
//! put things on Sue's Home. Sue compiles the script with `rustc`, runs it
//! as its own program and talks to it over stdin and stdout, so a script
//! needs nothing but this file (include it with `#[path = "sdk.rs"] mod sdk;`).
//!
//! A script implements [`App`]: `view` describes what to show (Sue draws it
//! and keeps it until the script says otherwise) and `event` hears about
//! button clicks. Text that starts with `@` is a name from Sue's language
//! database (`@hub-welcome`), so Sue's own words follow the language.

use std::io::{BufRead, Write};

/// Where an add-on's view goes on Home.
#[derive(Clone, Copy)]
pub enum Place {
    /// Beside Welcome, New and Open, in the Start panel.
    Start,
    /// A window of its own.
    Window,
    /// The Start panel itself: it replaces the built-in one.
    StartPanel,
}

/// What a script is.
pub trait App {
    /// Describes the view. Called at the start and after every event.
    fn view(&self, ui: &mut Ui);
    /// A button made with [`Ui::button`] was clicked; `id` is its id.
    fn event(&mut self, _id: &str) {}
}

/// The view being described.
pub struct Ui {
    out: String,
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}

impl Ui {
    fn line(&mut self, fields: &[&str]) {
        let parts: Vec<String> = fields.iter().map(|field| escape(field)).collect();
        self.out.push_str(&parts.join("\t"));
        self.out.push('\n');
    }

    /// Big title text.
    pub fn heading(&mut self, text: &str) {
        self.line(&["heading", text]);
    }

    /// A line of text.
    pub fn label(&mut self, text: &str) {
        self.line(&["label", text]);
    }

    /// A thin line between parts.
    pub fn separator(&mut self) {
        self.line(&["separator"]);
    }

    /// Things side by side.
    pub fn row(&mut self, inside: impl FnOnce(&mut Ui)) {
        self.line(&["row"]);
        inside(self);
        self.line(&["endrow"]);
    }

    /// Things pushed to the right edge (the first one is the rightmost).
    pub fn right(&mut self, inside: impl FnOnce(&mut Ui)) {
        self.line(&["right"]);
        inside(self);
        self.line(&["endright"]);
    }

    /// A button that runs a Sue command, such as `file.open`.
    pub fn command_button(&mut self, command: &str, label: &str, primary: bool, icon: &str, hint: &str) {
        let style = if primary { "primary" } else { "plain" };
        self.line(&["command", command, label, style, icon, hint]);
    }

    /// Sue's New button: its menu of every studio's kinds of work.
    pub fn new_button(&mut self, label: &str, primary: bool, icon: &str, hint: &str) {
        let style = if primary { "primary" } else { "plain" };
        self.line(&["new", label, style, icon, hint]);
    }

    /// A button of your own: a click reaches [`App::event`] with `id`.
    pub fn button(&mut self, id: &str, label: &str, primary: bool, icon: &str, hint: &str) {
        let style = if primary { "primary" } else { "plain" };
        self.line(&["button", id, label, style, icon, hint]);
    }
}

fn send(out: &mut impl Write, app: &impl App) {
    let mut ui = Ui { out: String::new() };
    ui.line(&["begin"]);
    app.view(&mut ui);
    ui.line(&["end"]);
    let _ = out.write_all(ui.out.as_bytes());
    let _ = out.flush();
}

/// Runs the script: says what it is, shows its view, then listens for
/// clicks until Sue closes. `icon` is one of `plus`, `open`, `home`,
/// `recent`, `folder`.
pub fn run(title: &str, place: Place, icon: &str, mut app: impl App) {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let place = match place {
        Place::Start => "start",
        Place::Window => "window",
        Place::StartPanel => "start-panel",
    };
    let mut meta = Ui { out: String::new() };
    meta.line(&["addon", title, place, icon]);
    let _ = out.write_all(meta.out.as_bytes());
    send(&mut out, &app);
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let mut fields = line.split('\t');
        if fields.next() == Some("click") {
            if let Some(id) = fields.next() {
                app.event(id);
                send(&mut out, &app);
            }
        }
    }
}
