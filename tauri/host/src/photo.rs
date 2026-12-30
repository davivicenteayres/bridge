use std::fmt;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::order::encoded;

pub(crate) const BYTES: usize = 128 * 128 * 3;
const MOST_BYTES: usize = 128 * 1024;
const MOST_SIDE: u32 = 512;
const PATIENCE: Duration = Duration::from_secs(10);
const GITHUB: &str = "avatars.githubusercontent.com";
const GOOGLE: &str = "lh3.googleusercontent.com";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR";
const JPEG: &[u8] = b"\xff\xd8\xff";

#[derive(Clone, PartialEq, Eq)]
pub struct Photo(Box<[u8]>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Png,
    Jpeg,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unopened {
    pub kind: Kind,
    #[serde(with = "encoded")]
    pub bytes: Vec<u8>,
}

impl fmt::Debug for Photo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Photo")
    }
}

impl fmt::Debug for Unopened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Unopened")
    }
}

impl Photo {
    pub fn of(pixels: Vec<u8>) -> Option<Self> {
        (pixels.len() == BYTES).then(|| Self(pixels.into()))
    }

    pub fn pixels(&self) -> &[u8] {
        &self.0
    }
}

impl Unopened {
    pub async fn fetch(place: &str) -> Option<Self> {
        Self::checked(fetch(small(place)?).await?)
    }

    pub fn checked(bytes: Vec<u8>) -> Option<Self> {
        let (kind, sides) = if bytes.starts_with(PNG) {
            (Kind::Png, png_sides(&bytes)?)
        } else if bytes.starts_with(JPEG) {
            (Kind::Jpeg, jpeg_sides(&bytes)?)
        } else {
            return None;
        };
        let fits = sides.iter().all(|it| (1..=MOST_SIDE).contains(it));
        (fits && bytes.len() <= MOST_BYTES).then_some(Self { kind, bytes })
    }
}

fn png_sides(bytes: &[u8]) -> Option<[u32; 2]> {
    let sides = bytes.get(PNG.len()..)?;
    let side = |from: usize| Some(u32::from_be_bytes(*sides.get(from..)?.first_chunk()?));
    Some([side(0)?, side(4)?])
}

fn jpeg_sides(bytes: &[u8]) -> Option<[u32; 2]> {
    let two = |from: usize| Some(u16::from_be_bytes(*bytes.get(from..)?.first_chunk()?));
    let mut at = 2;
    loop {
        let [0xff, mark] = *bytes.get(at..)?.first_chunk()? else {
            return None;
        };
        let length = two(at + 2)?;
        match mark {
            0xff => {
                at += 1;
                continue;
            }
            0xc4 | 0xc8 | 0xcc => {}
            0xc0..=0xcf => return Some([two(at + 5)?.into(), two(at + 7)?.into()]),
            0x00..=0x01 | 0xd0..=0xda => return None,
            _ => {}
        }
        if length < 2 {
            return None;
        }
        at += 2 + usize::from(length);
    }
}

fn small(place: &str) -> Option<Url> {
    let mut place = Url::parse(place).ok()?;
    let is_plain = place.username().is_empty() && place.password().is_none();
    let is_https = place.scheme() == "https" && place.port().is_none();
    if !is_plain || !is_https {
        return None;
    }
    match place.host_str()? {
        GITHUB => {
            place.set_query(Some("s=128"));
        }
        GOOGLE => {
            let path = place.path();
            let path = path.rsplit_once('=').map_or(path, |(path, _)| path);
            let path = format!("{path}=s128-c");
            place.set_path(&path);
        }
        _ => return None,
    }
    Some(place)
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
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        [
            PNG,
            &width.to_be_bytes(),
            &height.to_be_bytes(),
            &[8, 2, 0, 0, 0],
        ]
        .concat()
    }

    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let before =
            b"\xff\xd8\xff\xe0\x00\x04\xff\xc0\xff\xff\xc4\x00\x03\x00\xff\xc2\x00\x11\x08";
        let after = [3, 1, 0x22, 0];
        [
            &before[..],
            &height.to_be_bytes(),
            &width.to_be_bytes(),
            &after,
        ]
        .concat()
    }

    #[test]
    fn only_a_small_png_or_jpeg_goes_to_the_app() {
        for (bytes, kind) in [
            (png(128, 128), Kind::Png),
            (png(512, 1), Kind::Png),
            (jpeg(128, 128), Kind::Jpeg),
            (jpeg(1, 512), Kind::Jpeg),
        ] {
            let checked = Unopened::checked(bytes.clone()).unwrap();
            assert_eq!((checked.kind, checked.bytes), (kind, bytes));
        }
        let mut long = png(128, 128);
        long.resize(MOST_BYTES, 0);
        assert!(Unopened::checked(long.clone()).is_some());
        long.push(0);
        let cut = |bytes: Vec<u8>, by: usize| bytes[..bytes.len() - by].to_vec();
        for bad in [
            long,
            png(513, 1),
            png(1, 513),
            png(0, 9),
            png(u32::MAX, u32::MAX),
            jpeg(513, 1),
            jpeg(1, 513),
            jpeg(0, 9),
            cut(png(9, 9), 6),
            cut(jpeg(9, 9), 5),
            b"\xff\xd8\xff\xe0\0\0\xff\xc0".to_vec(),
            [b"\xff\xd8\xff\xe0\0\0".to_vec(), jpeg(9, 9)[2..].to_vec()].concat(),
            b"\xff\xd8\xff\xe0\0\0\xff\xc0\0\x11\x08\0\x09\0\x09".to_vec(),
            b"\xff\xd8\xff\xda\0\x04\0\0\xff\xc0\0\x11\x08\0\x09\0\x09".to_vec(),
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
            b"GIF89a\x01\0\x01\0\0\0\0;".to_vec(),
            Vec::new(),
        ] {
            assert!(Unopened::checked(bad.clone()).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn only_the_two_places_of_photos_are_asked_and_for_a_small_one() {
        for (place, asked) in [
            (
                "https://avatars.githubusercontent.com/u/1?v=4",
                "https://avatars.githubusercontent.com/u/1?s=128",
            ),
            (
                "https://lh3.googleusercontent.com/a/one=s96-c",
                "https://lh3.googleusercontent.com/a/one=s128-c",
            ),
            (
                "https://lh3.googleusercontent.com/a/one",
                "https://lh3.googleusercontent.com/a/one=s128-c",
            ),
        ] {
            assert_eq!(small(place).unwrap().as_str(), asked);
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
            assert!(small(bad).is_none(), "{bad}");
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
    async fn it_follows_nobody_and_stops_at_the_limit() {
        let good = png(10, 10);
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
}
