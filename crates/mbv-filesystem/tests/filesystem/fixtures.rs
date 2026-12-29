//! Tagged audio and image files written at test time, so the repository holds
//! no binary fixture.

use std::fs;
use std::path::Path;

use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{Tag, TagExt, TagType};

/// A one-second silent WAV at `path`, carrying the tags `build` sets.
pub fn tagged_wav(path: &Path, build: impl FnOnce(&mut Tag)) {
    wav(path);
    let mut tag = Tag::new(TagType::Id3v2);
    build(&mut tag);
    tag.save_to_path(path, WriteOptions::default())
        .expect("write the fixture tags");
}

/// Push a `CoverFront` PNG picture with placeholder bytes; no decoder sees them.
pub fn cover_front_picture(tag: &mut Tag) {
    picture(tag, PictureType::CoverFront, b"placeholder png bytes");
}

/// Push one PNG picture of `kind` carrying `bytes`.
pub fn picture(tag: &mut Tag, kind: PictureType, bytes: &[u8]) {
    tag.push_picture(
        Picture::unchecked(bytes.to_vec())
            .pic_type(kind)
            .mime_type(MimeType::Png)
            .build(),
    );
}

/// Write the cover image `name` into `dir`.
pub fn image(dir: &Path, name: &str) {
    fs::write(dir.join(name), b"placeholder jpeg bytes").expect("write the cover image");
}

/// Write one second of 8-bit mono PCM at 8 kHz to `path`.
fn wav(path: &Path) {
    const SAMPLE_RATE: u32 = 8_000;
    const SAMPLES: usize = 8_000;

    let data_len = u32::try_from(SAMPLES).expect("the sample count fits a WAV length");
    let mut bytes = Vec::with_capacity(44 + SAMPLES);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // uncompressed PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes()); // bytes per second
    bytes.extend_from_slice(&1u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&8u16.to_le_bytes()); // bits per sample
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(44 + SAMPLES, 0x80);
    fs::write(path, &bytes).expect("write the fixture wav");
}
