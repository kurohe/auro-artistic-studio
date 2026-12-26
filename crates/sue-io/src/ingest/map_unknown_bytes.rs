//! The entropy of unknown bytes, used by the sniffer.

/// Shannon entropy in bits per byte (`0.0` to `8.0`). Values above about 7.5
/// suggest compressed or encrypted data.
#[must_use]
pub fn shannon_entropy(bytes: &[u8]) -> f32 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut counts = [0_usize; 256];
    for &byte in bytes {
        counts[usize::from(byte)] += 1;
    }
    let total = bytes.len() as f64;
    let bits: f64 = counts
        .iter()
        .filter(|&&count| count > 0)
        .map(|&count| {
            let p = count as f64 / total;
            -p * p.log2()
        })
        .sum();
    bits as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_bounds() {
        assert!(shannon_entropy(&[]).abs() < f32::EPSILON);
        assert!(shannon_entropy(&[42; 1000]).abs() < f32::EPSILON);
        let uniform: Vec<u8> = (0..=255).collect();
        assert!((shannon_entropy(&uniform) - 8.0).abs() < 1e-5);
        assert!((shannon_entropy(b"abab") - 1.0).abs() < 1e-6);
    }
}
