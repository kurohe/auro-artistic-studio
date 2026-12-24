use super::*;

fn chroma(rgb: [f32; 3]) -> f32 {
    rgb[0].max(rgb[1]).max(rgb[2]) - rgb[0].min(rgb[1]).min(rgb[2])
}

#[test]
fn print_dulls_screen_colors_and_white_is_the_paper() {
    let white = proof_color([1.0, 1.0, 1.0], 0);
    assert!(
        (white[0] - PROFILES[0].1[0]).abs() < 1e-3,
        "white is the paper"
    );
    let blue = proof_color([0.0, 0.0, 1.0], 0);
    assert!(chroma(blue) < 0.9, "a screen blue cannot print as bright");
    let black = proof_color([0.0, 0.0, 0.0], 0);
    assert!(black.iter().all(|channel| *channel < 0.2));
    // Newsprint is duller than coated paper.
    let red = [1.0, 0.0, 0.0];
    assert!(chroma(proof_color(red, 2)) < chroma(proof_color(red, 0)));
    // Grayscale prints gray.
    let gray = proof_color([1.0, 0.0, 0.0], 3);
    assert!((gray[0] - gray[1]).abs() < 1e-3 && (gray[1] - gray[2]).abs() < 1e-3);
    let pixels = proof(&[255, 255, 255, 128, 0, 0, 255, 255], 0);
    assert_eq!(pixels.len(), 8);
    assert_eq!(pixels[3], 128, "alpha is kept");
}
