use image::imageops;
use slint::{Image, SharedPixelBuffer};

use crate::photo::Photo;

const PHOTO_BLUR: f32 = 30.0;

pub fn load(photo: &Photo) -> Option<(Image, Image)> {
    let photo = image::open(photo.thumbnail()).ok()?.into_rgb8();
    let blurred = imageops::fast_blur(&photo, PHOTO_BLUR);
    let convert = |image: image::RgbImage| {
        let (width, height) = image.dimensions();
        Image::from_rgb8(SharedPixelBuffer::clone_from_slice(&image, width, height))
    };

    Some((convert(photo), convert(blurred)))
}
