//! Scenes of what Sue Paint's View menu shows over the picture.

use super::super::Tour;

/// 32a. View, Safety Margin on a page. 32b. The View menu with
/// them on. 32c. Show Playback FPS while the timeline plays. Everything
/// is turned back off after, so the scenes after look as they did.
pub(super) fn marks(tour: &mut Tour<'_>) -> Result<(), String> {
    let marks = ["view.safety_margin"];
    for command in marks {
        tour.paint_command(command);
    }
    tour.shoot("32a-sue-paint-view-marks")?;
    tour.paint_go(&["menu/View"]);
    tour.shoot("32b-sue-paint-view-menu")?;
    tour.paint_go(&["dialog/close"]);
    for command in marks {
        tour.paint_command(command);
    }
    tour.paint_command("view.playback_fps");
    tour.paint_command("anim.play");
    let path = tour.dir.join("32c-sue-paint-playback-fps.png");
    tour.camera.shoot_after(&mut tour.runtime, &path, 90)?;
    tour.taken(path);
    tour.paint_command("anim.play");
    tour.paint_command("view.playback_fps");
    // Back on the fourth frame, where the timeline scene left it.
    for command in ["anim.first", "anim.next", "anim.next", "anim.next"] {
        tour.paint_command(command);
    }
    tour.settle();
    Ok(())
}
