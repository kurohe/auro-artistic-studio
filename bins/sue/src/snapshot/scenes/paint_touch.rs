//! Scenes of Sue Paint on a phone and on a tablet.

use sue_wm::ShellRequest;

use super::super::Tour;
use super::open_paint;

/// Sue Paint on a touch screen: with no canvas, Simple Mode and Studio
/// Mode. `prefix` starts every picture's name (`20-phone`, `22-tablet`).
pub(super) fn touch(tour: &mut Tour<'_>, prefix: &str) -> Result<(), String> {
    open_paint(tour);
    tour.shoot(&format!("{prefix}-sue-paint"))?;
    // The New canvas page (Illustration and Comic), then the Hub's
    // Materials place.
    for (targets, name) in [
        (&["new-canvas"][..], "paint-new-canvas"),
        (&["new-canvas/2"], "paint-new-comic"),
    ] {
        tour.paint_go(targets);
        tour.shoot(&format!("{prefix}-{name}"))?;
    }
    tour.paint_go(&["new-canvas/close"]);
    tour.request(ShellRequest::HubPlace("materials".to_owned()));
    tour.shoot(&format!("{prefix}-hub-materials"))?;
    open_paint(tour);
    Ok(())
}
