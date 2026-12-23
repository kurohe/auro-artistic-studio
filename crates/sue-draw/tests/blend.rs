//! Checks of the blend mode choice.

use sue_draw::BlendChoice;

#[test]
fn folders_list_their_own_modes() {
    let layer = BlendChoice::for_layer(false, &[1, 2], &[1, 2, 3], Some(2));
    assert_eq!((layer.modes.len(), layer.picked()), (2, Some(2)));
    let folder = BlendChoice::for_layer(true, &[1, 2], &[1, 2, 3], Some(3));
    assert_eq!((folder.modes.len(), folder.picked()), (3, Some(3)));
}

#[test]
fn an_unlisted_or_missing_mode_shows_the_first() {
    assert_eq!(BlendChoice::new(&[1, 2], Some(9)).picked(), Some(1));
    assert_eq!(BlendChoice::new(&[1, 2], None).picked(), Some(1));
}
