use image::DynamicImage;
use sha2::{Digest, Sha256};

/// Stable digest used to cheaply skip unchanged frame regions before a model call.
pub fn region_digest(image: &DynamicImage) -> [u8; 32] {
    let resized = image.thumbnail(64, 64).to_rgba8();
    Sha256::digest(resized.as_raw()).into()
}

pub fn changed(previous: &[u8; 32], current: &[u8; 32]) -> bool {
    previous != current
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_regions_are_ignored() {
        let a = DynamicImage::new_rgba8(10, 10);
        let b = DynamicImage::new_rgba8(10, 10);
        assert!(!changed(&region_digest(&a), &region_digest(&b)));
    }
    #[test]
    fn changed_regions_are_detected() {
        let mut a = DynamicImage::new_rgba8(10, 10);
        let mut b = DynamicImage::new_rgba8(10, 10);
        a.as_mut_rgba8()
            .unwrap()
            .put_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        b.as_mut_rgba8()
            .unwrap()
            .put_pixel(2, 2, image::Rgba([0, 0, 0, 255]));
        assert!(changed(&region_digest(&a), &region_digest(&b)));
    }
}
