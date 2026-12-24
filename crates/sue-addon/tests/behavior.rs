use egui::Ui;
use sue_addon::{
    AddonCx, AddonPlace, Host, HubAddon, START_ID, is_start_panel, register, take_registered,
};

struct One;
struct Two;

impl Host for One {
    type Theme = u8;
    type Request = String;
    type Icon = char;
    fn command(name: &str) -> String {
        format!("run {name}")
    }
}

impl Host for Two {
    type Theme = ();
    type Request = ();
    type Icon = ();
    fn command(_name: &str) {}
}

struct Note(&'static str, AddonPlace);

impl HubAddon<One> for Note {
    fn id(&self) -> &str {
        self.0
    }
    fn title(&self) -> String {
        self.0.to_owned()
    }
    fn place(&self) -> AddonPlace {
        self.1
    }
    fn ui(&mut self, _ui: &mut Ui, _cx: &mut AddonCx<'_, One>) {}
}

impl HubAddon<Two> for Note {
    fn id(&self) -> &str {
        self.0
    }
    fn title(&self) -> String {
        self.0.to_owned()
    }
    fn ui(&mut self, _ui: &mut Ui, _cx: &mut AddonCx<'_, Two>) {}
}

#[test]
fn registered_add_ons_are_taken_once_per_kind_of_window() {
    register::<One>(Box::new(Note("a", AddonPlace::Window)));
    register::<Two>(Box::new(Note("b", AddonPlace::Window)));
    register::<One>(Box::new(Note("a", AddonPlace::Start)));
    let ones = take_registered::<One>();
    assert_eq!(ones.len(), 1, "the second `a` replaced the first");
    assert_eq!(ones[0].place(), AddonPlace::Start);
    assert!(take_registered::<One>().is_empty());
    assert_eq!(take_registered::<Two>().len(), 1, "the other window kept its own");
}

#[test]
fn the_start_panel_is_found_by_place_or_id() {
    assert!(is_start_panel::<One>(&Note("x", AddonPlace::StartPanel)));
    assert!(is_start_panel::<One>(&Note(START_ID, AddonPlace::Window)));
    assert!(!is_start_panel::<One>(&Note("x", AddonPlace::Window)));
}

#[test]
fn commands_become_the_hosts_requests() {
    let theme = 3_u8;
    let mut cx = AddonCx::<One>::new(&theme);
    cx.command("file.open");
    cx.request("other".to_owned());
    let asked = cx.take();
    assert_eq!(asked.requests, ["run file.open", "other"]);
}
