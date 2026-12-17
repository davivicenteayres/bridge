use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

pub const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum LineError {
    Closed,
    TooLong,
    NotUtf8,
    Io(std::io::ErrorKind),
}

pub async fn read_line<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<String, LineError> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_LINE + 1).map_err(|_| LineError::TooLong)?;
    let read = (&mut *reader)
        .take(limit)
        .read_until(b'\n', &mut bytes)
        .await
        .map_err(|e| LineError::Io(e.kind()))?;
    if read == 0 {
        return Err(LineError::Closed);
    }
    if bytes.last() != Some(&b'\n') {
        return Err(if bytes.len() > MAX_LINE {
            LineError::TooLong
        } else {
            LineError::Closed
        });
    }
    bytes.pop();
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    String::from_utf8(bytes).map_err(|_| LineError::NotUtf8)
}

pub fn ascii_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use tokio::io::BufReader;

    use super::*;

    #[tokio::test]
    async fn lines_come_one_by_one_without_the_line_break() {
        let mut reader = BufReader::new(&b"um\r\ndois\n"[..]);
        assert_eq!(read_line(&mut reader).await, Ok("um".to_owned()));
        assert_eq!(read_line(&mut reader).await, Ok("dois".to_owned()));
        assert_eq!(read_line(&mut reader).await, Err(LineError::Closed));
    }

    #[tokio::test]
    async fn a_line_longer_than_64_kib_is_refused_without_reading_it_all() {
        let mut long = vec![b'a'; MAX_LINE + 10];
        long.push(b'\n');
        let mut reader = BufReader::new(&long[..]);
        assert_eq!(read_line(&mut reader).await, Err(LineError::TooLong));
        let mut exact = vec![b'a'; MAX_LINE];
        exact.push(b'\n');
        let mut reader = BufReader::new(&exact[..]);
        assert_eq!(read_line(&mut reader).await.map(|l| l.len()), Ok(MAX_LINE));
    }

    #[tokio::test]
    async fn a_line_cut_by_the_end_of_the_connection_is_not_a_line() {
        let mut reader = BufReader::new(&b"{\"elo\":1"[..]);
        assert_eq!(read_line(&mut reader).await, Err(LineError::Closed));
    }

    #[test]
    fn what_goes_to_the_mac_is_ascii_with_the_same_json() {
        let json = r#"{"name":"são-🦝"}"#;
        let ascii = ascii_json(json);
        assert!(ascii.is_ascii());
        assert_eq!(ascii, "{\"name\":\"s\\u00e3o-\\ud83e\\udd9d\"}");
        let back: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&ascii).unwrap();
        assert_eq!(back.get("name").map(String::as_str), Some("são-🦝"));
    }
}
