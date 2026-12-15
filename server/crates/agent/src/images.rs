//! Images attached to a message (PRD §6.1 Image input): which ones a model
//! can be sent, checked before the message is accepted so a bad one gives a
//! clear message instead of a failed request.

use api_types::{ImageAttachment, ImageInfo};

use crate::model::{ChatMessage, ContentBlock, ImageSource};

/// The largest image sent, in bytes: the strictest limit of the providers
/// Ingenious speaks to (the Anthropic API refuses larger ones).
pub const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;

/// The most images one message carries.
pub const MAX_IMAGES: usize = 10;

/// The image formats every provider reads.
pub const MEDIA_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// Checks the images of one message; on success, what the session log
/// records of each. The error names the image and says what is wrong.
pub fn check_all(images: &[ImageAttachment]) -> Result<Vec<ImageInfo>, String> {
    if images.len() > MAX_IMAGES {
        return Err(format!(
            "a message can carry at most {MAX_IMAGES} images; this one has {}",
            images.len()
        ));
    }
    images.iter().map(check).collect()
}

/// Checks one image: a format every provider reads, base64 data whose first
/// bytes match that format, and no larger than [`MAX_IMAGE_BYTES`].
pub fn check(image: &ImageAttachment) -> Result<ImageInfo, String> {
    let name = &image.name;
    if !MEDIA_TYPES.contains(&image.media_type.as_str()) {
        return Err(format!(
            "{name} cannot be sent: models read PNG, JPEG, GIF and WebP images, not {}",
            if image.media_type.is_empty() {
                "this kind of file"
            } else {
                image.media_type.as_str()
            }
        ));
    }
    let bytes = decoded_len(&image.data)
        .ok_or_else(|| format!("{name} cannot be sent: its data is not valid base64"))?;
    if bytes == 0 {
        return Err(format!("{name} cannot be sent: the file is empty"));
    }
    if bytes > MAX_IMAGE_BYTES {
        return Err(format!(
            "{name} is too large to send ({}); images can be at most {}",
            megabytes(bytes),
            megabytes(MAX_IMAGE_BYTES)
        ));
    }
    let head = decode_head(&image.data);
    if !matches_format(&image.media_type, &head) {
        return Err(format!(
            "{name} cannot be sent: it is not a readable {} image",
            format_name(&image.media_type)
        ));
    }
    Ok(ImageInfo {
        name: name.clone(),
        media_type: image.media_type.clone(),
        bytes,
    })
}

/// The block an image goes to the model as.
pub fn block(image: &ImageAttachment) -> ContentBlock {
    ContentBlock::Image {
        source: ImageSource::Base64 {
            media_type: image.media_type.clone(),
            data: image.data.clone(),
        },
    }
}

/// What an image becomes for a model that cannot read images.
pub const IMAGE_NOTE: &str = "[An image was attached here, but this model cannot read images.]";

/// Replaces each image in `messages` with [`IMAGE_NOTE`], for a model that
/// cannot read images.
pub fn replace_images(messages: &mut [ChatMessage]) {
    for block in messages.iter_mut().flat_map(|m| m.content.iter_mut()) {
        if matches!(block, ContentBlock::Image { .. }) {
            *block = ContentBlock::Text {
                text: IMAGE_NOTE.to_string(),
            };
        }
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn format_name(media_type: &str) -> &str {
    match media_type {
        "image/png" => "PNG",
        "image/jpeg" => "JPEG",
        "image/gif" => "GIF",
        "image/webp" => "WebP",
        other => other,
    }
}

/// Whether `head`, an image's first bytes, starts the way `media_type`'s
/// files do.
fn matches_format(media_type: &str, head: &[u8]) -> bool {
    match media_type {
        "image/png" => head.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => head.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/gif" => head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a"),
        "image/webp" => head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP",
        _ => false,
    }
}

fn sextet(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// How many bytes standard, padded or unpadded base64 `data` decodes to;
/// `None` when it is not base64.
fn decoded_len(data: &str) -> Option<u64> {
    let body = data.trim_end_matches('=');
    let padding = data.len() - body.len();
    if padding > 2 || !body.bytes().all(|c| sextet(c).is_some()) {
        return None;
    }
    let len = body.len() as u64;
    if len % 4 == 1 || (padding > 0 && !(len + padding as u64).is_multiple_of(4)) {
        return None;
    }
    Some(len / 4 * 3 + (len % 4).saturating_sub(1))
}

/// The first bytes `data` decodes to, enough to recognise a format.
fn decode_head(data: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for chunk in data.as_bytes().chunks(4).take(4) {
        let values: Vec<u32> = chunk.iter().map_while(|&c| sextet(c)).collect();
        let mut word = 0;
        for (i, value) in values.iter().enumerate() {
            word |= value << (18 - 6 * i);
        }
        let bytes = word.to_be_bytes();
        out.extend_from_slice(&bytes[1..values.len().max(1)]);
        if values.len() < 4 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny base64 encoder, so tests can build images from bytes.
    fn encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let word = chunk
                .iter()
                .enumerate()
                .fold(0u32, |w, (i, b)| w | (*b as u32) << (16 - 8 * i));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(ALPHABET[(word >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    fn image(name: &str, media_type: &str, bytes: &[u8]) -> ImageAttachment {
        ImageAttachment {
            name: name.into(),
            media_type: media_type.into(),
            data: encode(bytes),
        }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn a_png_is_accepted_and_its_size_recorded() {
        let info = check(&image("shot.png", "image/png", PNG)).unwrap();
        assert_eq!(info.name, "shot.png");
        assert_eq!(info.media_type, "image/png");
        assert_eq!(info.bytes, PNG.len() as u64);
    }

    #[test]
    fn every_format_is_recognised_by_its_first_bytes() {
        assert!(check(&image(
            "a.jpg",
            "image/jpeg",
            &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16]
        ))
        .is_ok());
        assert!(check(&image("a.gif", "image/gif", b"GIF89a\x01\0\x01\0")).is_ok());
        assert!(check(&image("a.webp", "image/webp", b"RIFF\x24\0\0\0WEBPVP8 ")).is_ok());
    }

    #[test]
    fn decoded_sizes_follow_padding() {
        for len in 0..12 {
            let bytes = vec![7u8; len];
            assert_eq!(
                decoded_len(&encode(&bytes)),
                Some(len as u64),
                "{len} bytes"
            );
            let unpadded = encode(&bytes).trim_end_matches('=').to_string();
            assert_eq!(
                decoded_len(&unpadded),
                Some(len as u64),
                "{len} bytes unpadded"
            );
        }
        assert_eq!(decode_head(&encode(PNG)), PNG[..PNG.len().min(12)].to_vec());
    }

    #[test]
    fn a_format_models_cannot_read_is_refused_by_name() {
        let err = check(&image("photo.heic", "image/heic", b"\0\0\0\x18ftypheic")).unwrap_err();
        assert!(err.contains("photo.heic"), "{err}");
        assert!(err.contains("PNG, JPEG, GIF and WebP"), "{err}");
    }

    #[test]
    fn a_file_that_is_not_the_image_it_claims_is_refused() {
        let err = check(&image("notes.png", "image/png", b"hello, world")).unwrap_err();
        assert_eq!(
            err,
            "notes.png cannot be sent: it is not a readable PNG image"
        );
        let err = check(&ImageAttachment {
            name: "x.png".into(),
            media_type: "image/png".into(),
            data: "not base64!".into(),
        })
        .unwrap_err();
        assert!(err.contains("not valid base64"), "{err}");
    }

    #[test]
    fn an_image_over_the_limit_is_refused_with_its_size() {
        let mut bytes = PNG.to_vec();
        bytes.resize(6 * 1024 * 1024, 0);
        let err = check(&image("big.png", "image/png", &bytes)).unwrap_err();
        assert_eq!(
            err,
            "big.png is too large to send (6.0 MB); images can be at most 5.0 MB"
        );
        bytes.truncate(MAX_IMAGE_BYTES as usize + 1);
        assert!(check(&image("big.png", "image/png", &bytes)).is_err());
    }

    #[test]
    fn too_many_images_are_refused() {
        let images = vec![image("a.png", "image/png", PNG); MAX_IMAGES + 1];
        let err = check_all(&images).unwrap_err();
        assert!(err.contains("at most 10 images"), "{err}");
        assert_eq!(check_all(&images[..MAX_IMAGES]).unwrap().len(), MAX_IMAGES);
    }
}
