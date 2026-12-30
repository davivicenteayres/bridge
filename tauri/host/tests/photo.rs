use std::io::{self, Cursor, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use bridge_host::photo::Photo;
use image::{DynamicImage, ImageFormat, RgbImage};

fn opened(bytes: &[u8]) -> io::Result<(bool, usize)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bridge-host"))
        .arg("--photo")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    if let Some(mut to) = child.stdin.take() {
        let _ = to.write_all(bytes);
    }
    let ended = child.wait_with_output()?;
    Ok((ended.status.success(), ended.stdout.len()))
}

#[test]
fn the_real_program_opens_a_photo_apart_and_says_nothing_of_a_bad_one() {
    let mut bytes = Cursor::new(Vec::new());
    let image = DynamicImage::from(RgbImage::new(1500, 1500));
    image.write_to(&mut bytes, ImageFormat::Jpeg).unwrap();
    let good = bytes.into_inner();
    assert_eq!(opened(&good).unwrap(), (true, 128 * 128 * 3));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let program = Path::new(env!("CARGO_BIN_EXE_bridge-host"));
    let apart = |bytes: &[u8]| {
        let photo = Photo::read_by(program, bytes.to_vec());
        runtime.as_ref().unwrap().block_on(photo)
    };
    assert_eq!(apart(&good), Photo::read(&good));
    assert!(apart(&good[..200]).is_none());
    let mut long = good.clone();
    long.resize(2 * 1024 * 1024 + 1, 0);
    let mut huge = Vec::from(&b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..]);
    huge.extend([
        0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff, 8, 2, 0, 0, 0,
    ]);
    huge.extend([0; 4]);
    for bad in [&[][..], b"<svg/>", &good[..200], &long, &huge] {
        assert_eq!(opened(bad).unwrap(), (false, 0));
    }
}
