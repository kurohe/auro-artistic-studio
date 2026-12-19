//! The brush sub tools are Sue's built-in presets (`sue_brush::presets`)
//! and paint as the sub tools of 0.0.75 did, but for those tuned in 0.0.8
//! (`sue_brush::presets::RETUNED`): the brush of each is the one that Sue
//! wrote (`crates/sue-paint/tests/golden/tips.txt`, package P0-4), which
//! this file only reads.

use sue_picture::tools::Tool;

const OLD: &str = include_str!("../../sue-paint/tests/golden/tips.txt");

#[test]
fn sub_tools_take_their_preset_settings() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let pen = Tool::Pen.sub_tools();
    assert_eq!((pen[0].stabilization, pen[0].flick), (10, true));
    let dot = &pen[9];
    assert_eq!((dot.name.as_str(), dot.stabilization), ("Dot pen", 5));
    assert!(dot.adjust_by_speed && dot.smart_shape);
    let eraser = Tool::Eraser.sub_tools();
    assert_eq!(
        eraser[3].kind, 1,
        "the vector eraser erases up to intersection"
    );
    assert_eq!(eraser[0].kind, 0);
    let decoration = Tool::Decoration.sub_tools();
    let modes: Vec<u8> = decoration.iter().map(|sub| sub.mode).collect();
    assert_eq!(modes, (0..18).collect::<Vec<u8>>());
}
