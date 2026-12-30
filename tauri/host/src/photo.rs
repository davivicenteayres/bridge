use std::fmt;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::time::timeout;

use crate::launch::PHOTO;

const SIDE: u32 = 128;
pub(crate) const BYTES: usize = 128 * 128 * 3;
const MOST_BYTES: usize = 2 * 1024 * 1024;
const MOST_SIDE: u32 = 2048;
const MOST_MEMORY: u64 = 32 * 1024 * 1024;
const MOST_OF_THE_CHILD: u64 = 256 * 1024 * 1024;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PATIENCE: Duration = Duration::from_secs(10);
const PLACES: [&str; 2] = ["avatars.githubusercontent.com", "lh3.googleusercontent.com"];

#[derive(Clone, PartialEq, Eq)]
pub struct Photo(Box<[u8]>);

impl fmt::Debug for Photo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Photo")
    }
}

impl Photo {
    pub fn of(pixels: Vec<u8>) -> Option<Self> {
        (pixels.len() == BYTES).then(|| Self(pixels.into()))
    }

    pub fn pixels(&self) -> &[u8] {
        &self.0
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        let format = image::guess_format(bytes).ok()?;
        if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg) {
            return None;
        }
        let mut limits = Limits::default();
        limits.max_image_width = Some(MOST_SIDE);
        limits.max_image_height = Some(MOST_SIDE);
        limits.max_alloc = Some(MOST_MEMORY);
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().ok()?;
        let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let whole = DynamicImage::from_decoder(decoder).ok()?;
        let side = whole.width().min(whole.height());
        let (left, top) = ((whole.width() - side) / 2, (whole.height() - side) / 2);
        let square = whole.crop_imm(left, top, side, side);
        let mut small = square.resize_exact(SIDE, SIDE, FilterType::Triangle);
        small.apply_orientation(turned);
        let clear = small.to_rgba8();
        let solid = RgbImage::from_fn(SIDE, SIDE, |x, y| {
            let [red, green, blue, seen] = clear.get_pixel(x, y).0;
            Rgb([red, green, blue].map(|it| on_white(it, seen)))
        });
        Self::of(solid.into_raw())
    }

    pub async fn fetch(place: &str) -> Option<Self> {
        let bytes = fetch(theirs(place)?).await?;
        Self::read_by(&std::env::current_exe().ok()?, bytes).await
    }

    pub async fn read_by(ourselves: &Path, bytes: Vec<u8>) -> Option<Self> {
        let mut program = Command::new(ourselves);
        program.arg(PHOTO);
        opened(program, bytes, PATIENCE).await
    }
}

fn on_white(colour: u8, seen: u8) -> u8 {
    let (colour, seen) = (u32::from(colour), u32::from(seen));
    u8::try_from((colour * seen + 255 * (255 - seen)) / 255).unwrap_or(u8::MAX)
}

fn theirs(place: &str) -> Option<Url> {
    let place = Url::parse(place).ok()?;
    let is_plain = place.username().is_empty() && place.password().is_none();
    let is_theirs = place.host_str().is_some_and(|it| PLACES.contains(&it));
    let is_https = place.scheme() == "https" && place.port().is_none();
    (is_plain && is_theirs && is_https).then_some(place)
}

async fn fetch(place: Url) -> Option<Vec<u8>> {
    let client = Client::builder().redirect(Policy::none()).timeout(PATIENCE);
    let mut answer = client.build().ok()?.get(place).send().await.ok()?;
    if !answer.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MOST_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

pub fn read_apart() -> Option<()> {
    #[cfg(unix)]
    keep_to(MOST_OF_THE_CHILD);
    let mut bytes = Vec::new();
    let most = u64::try_from(MOST_BYTES).ok()?;
    std::io::stdin()
        .take(most + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    let photo = Photo::read(&bytes).filter(|_| bytes.len() <= MOST_BYTES)?;
    std::io::stdout().write_all(&photo.0).ok()
}

#[cfg(unix)]
fn keep_to(most: u64) {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let most = Some(most);
    let limit = Rlimit {
        current: most,
        maximum: most,
    };
    let _ = setrlimit(Resource::As, limit);
}

async fn opened(mut program: Command, bytes: Vec<u8>, patience: Duration) -> Option<Photo> {
    program
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    program.creation_flags(CREATE_NO_WINDOW);
    let mut child = program.spawn().ok()?;
    #[cfg(windows)]
    let _job = {
        let job = bridge_win_sys::Job::with_memory(usize::try_from(MOST_OF_THE_CHILD).ok()?);
        let job = job.ok()?;
        job.assign(child.id()?).ok()?;
        job
    };
    let (mut to, from) = (child.stdin.take()?, child.stdout.take()?);
    let mut pixels = Vec::new();
    let most = u64::try_from(BYTES).ok()? + 1;
    let whole = async {
        let writes = async move {
            let _ = to.write_all(&bytes).await;
        };
        let mut from = from.take(most);
        let (read, ()) = tokio::join!(from.read_to_end(&mut pixels), writes);
        read.ok()?;
        child.wait().await.ok()?.success().then_some(())
    };
    timeout(patience, whole).await.ok()??;
    Photo::of(pixels)
}

impl Serialize for Photo {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Photo {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let pixels = STANDARD.decode(text).ok().and_then(Self::of);
        pixels.ok_or_else(|| D::Error::custom("not a photo"))
    }
}

#[cfg(test)]
mod tests {
    use image::{ImageFormat, Rgba, RgbaImage};
    use tokio::net::TcpListener;

    use super::*;

    const RED: [u8; 3] = [255, 0, 0];

    fn file(image: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.into().write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    fn at(photo: &Photo, x: usize, y: usize) -> [u8; 3] {
        let from = (y * 128 + x) * 3;
        photo.0[from..from + 3].try_into().unwrap()
    }

    fn red(width: u32, height: u32) -> RgbImage {
        RgbImage::from_pixel(width, height, Rgb(RED))
    }

    #[test]
    fn it_keeps_the_middle_and_puts_what_is_clear_on_white() {
        let wide = RgbaImage::from_fn(300, 100, |x, y| match (x, y) {
            (100..200, 0..50) => Rgba([255, 0, 0, 255]),
            (100..200, _) => Rgba([0, 0, 0, 0]),
            _ => Rgba([0, 0, 255, 255]),
        });
        let photo = Photo::read(&file(wide, ImageFormat::Png)).unwrap();
        assert_eq!([at(&photo, 0, 0), at(&photo, 127, 20)], [RED, RED]);
        assert_eq!(at(&photo, 64, 120), [255, 255, 255]);
        assert!(Photo::read(&file(red(1, 1), ImageFormat::Jpeg)).is_some());
    }

    #[test]
    fn one_stored_on_its_side_is_turned() {
        let half = RgbImage::from_fn(200, 200, |x, _| {
            Rgb(if x < 100 { RED } else { [0, 0, 255] })
        });
        let mut bytes = file(half, ImageFormat::Jpeg);
        let turned = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        bytes.splice(2..2, turned.iter().copied());
        let photo = Photo::read(&bytes).unwrap();
        assert!(at(&photo, 120, 5)[0] > 200 && at(&photo, 5, 5)[0] > 200);
        assert!(at(&photo, 5, 120)[2] > 200 && at(&photo, 120, 120)[2] > 200);
    }

    #[test]
    fn what_is_too_big_or_is_not_a_png_or_jpeg_is_refused() {
        assert!(Photo::read(&file(red(2048, 1), ImageFormat::Png)).is_some());
        assert!(Photo::read(&file(red(2049, 1), ImageFormat::Png)).is_none());
        assert!(Photo::read(&file(red(1, 2049), ImageFormat::Png)).is_none());
        let mut cut = file(red(200, 200), ImageFormat::Png);
        cut.truncate(60);
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>";
        for bytes in [&cut[..], svg, b"GIF89a\x01\0\x01\0\0\0\0;", b""] {
            assert!(Photo::read(bytes).is_none());
        }
    }

    #[test]
    fn only_the_two_places_of_photos_are_asked() {
        for good in PLACES {
            assert!(theirs(&format!("https://{good}/u/1?v=4")).is_some());
        }
        for bad in [
            "http://avatars.githubusercontent.com/u/1",
            "https://avatars.githubusercontent.com:8443/u/1",
            "https://me@avatars.githubusercontent.com/u/1",
            "https://avatars.githubusercontent.com.example/u/1",
            "https://other.googleusercontent.com/a",
            "https://127.0.0.1/a",
            "file:///etc/passwd",
            "",
        ] {
            assert!(theirs(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn it_travels_as_points_and_only_with_its_exact_size() {
        let photo = Photo::of(vec![7; BYTES]).unwrap();
        let text = serde_json::to_string(&photo).unwrap();
        assert_eq!(text.len(), 65_538);
        assert_eq!(serde_json::from_str::<Photo>(&text).unwrap(), photo);
        for bad in [BYTES - 1, BYTES + 1, 0] {
            let text = format!("\"{}\"", STANDARD.encode(vec![7; bad]));
            assert!(serde_json::from_str::<Photo>(&text).is_err());
        }
        assert_eq!(format!("{photo:?}"), "Photo");
    }

    async fn answers(head: String, body: Vec<u8>) -> Option<Vec<u8>> {
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let place = format!("http://{}/a", door.local_addr().unwrap());
        let serves = tokio::spawn(async move {
            loop {
                let (mut line, _) = door.accept().await.unwrap();
                let _ = line.read(&mut [0; 2048]).await;
                let _ = line.write_all(head.as_bytes()).await;
                let _ = line.write_all(&body).await;
            }
        });
        let photo = fetch(place.parse().unwrap()).await;
        serves.abort();
        photo
    }

    #[tokio::test]
    async fn it_follows_nobody_and_stops_at_two_megabytes() {
        let good = file(red(10, 10), ImageFormat::Png);
        let ok = "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n".to_owned();
        assert!(answers(ok.clone(), good.clone()).await.is_some());
        let mut long = good.clone();
        long.resize(MOST_BYTES, 0);
        assert!(answers(ok.clone(), long.clone()).await.is_some());
        long.push(0);
        assert!(answers(ok, long).await.is_none());
        let moved = "HTTP/1.1 302 Found\r\nlocation: /b\r\nconnection: close\r\n\r\n";
        assert!(answers(moved.to_owned(), good).await.is_none());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn only_the_exact_points_of_one_that_ended_well_are_taken() {
        for (script, is_good) in [
            ("cat >/dev/null; head -c 49152 /dev/zero", true),
            ("head -c 49152 /dev/zero", true),
            ("head -c 49151 /dev/zero", false),
            ("head -c 49153 /dev/zero", false),
            ("head -c 49152 /dev/zero; exit 1", false),
            ("head -c 49152 /dev/zero; kill -ABRT $$", false),
            ("head -c 49152 /dev/zero; exec sleep 60", false),
        ] {
            let mut program = Command::new("/bin/sh");
            program.args(["-c", &format!("PATH=/usr/bin:/bin; {script}")]);
            let bytes = vec![1; MOST_BYTES];
            let photo = opened(program, bytes, Duration::from_secs(1)).await;
            assert_eq!(photo.is_some(), is_good, "{script}");
        }
    }
}
