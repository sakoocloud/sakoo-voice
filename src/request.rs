//! What a caller may send.

use std::io::Read;

use crate::Failure;

/// Two minutes of speech from a browser are well below this.
const MAX_BYTES: u64 = 3 * 1024 * 1024;
const MAX_PHRASES: usize = 60;
const MAX_PHRASE_CHARS: usize = 80;

/// The demuxer of ffmpeg for `?format=`. Only these: no other parser ever sees what a caller sends.
pub fn format(url: &str) -> Option<&'static str> {
    let query = url.split_once('?')?.1;
    match query.split('&').find_map(|pair| pair.strip_prefix("format="))? {
        "webm" => Some("matroska"),
        "mp4" => Some("mov"),
        "ogg" => Some("ogg"),
        _ => None,
    }
}

/// Names the speaker may use: a JSON array of strings, percent-encoded because a header holds only ASCII.
pub fn phrases(header: Option<&str>) -> Option<Vec<String>> {
    let Some(header) = header else { return Some(Vec::new()) };
    let phrases: Vec<String> = serde_json::from_slice(&percent_decoded(header)?).ok()?;
    let short = phrases.iter().all(|phrase| phrase.chars().count() <= MAX_PHRASE_CHARS);
    (phrases.len() <= MAX_PHRASES && short).then_some(phrases)
}

pub fn body(reader: &mut dyn Read) -> Result<Vec<u8>, Failure> {
    let mut file = Vec::new();
    reader.take(MAX_BYTES + 1).read_to_end(&mut file).map_err(|_| (400, "unreadable"))?;
    match file.len() as u64 {
        0 => Err((400, "empty")),
        size if size > MAX_BYTES => Err((413, "too_large")),
        _ => Ok(file),
    }
}

fn percent_decoded(text: &str) -> Option<Vec<u8>> {
    let mut parts = text.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        bytes.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        bytes.extend_from_slice(part[2..].as_bytes());
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_the_formats_of_browsers() {
        assert_eq!(format("/v1/transcriptions?format=webm"), Some("matroska"));
        assert_eq!(format("/v1/transcriptions?a=b&format=mp4"), Some("mov"));
        for url in ["/v1/transcriptions", "/v1/transcriptions?format=", "/v1/transcriptions?format=concat"] {
            assert_eq!(format(url), None, "{url}");
        }
    }

    #[test]
    fn reads_names_in_any_script() {
        assert_eq!(phrases(None), Some(vec![]));
        assert_eq!(phrases(Some("%5B%22kino-admin%22%2C%22%D8%B3%DA%A9%D9%88%22%5D")), Some(vec!["kino-admin".into(), "سکو".into()]));
        for bad in ["kino", "%5", "%zz", "%5B1%5D", "%\u{633}"] {
            assert_eq!(phrases(Some(bad)), None, "{bad}");
        }
        let many = format!("[{}]", vec!["\"a\""; MAX_PHRASES + 1].join(","));
        assert_eq!(phrases(Some(&many)), None);
        assert_eq!(phrases(Some(&format!("[\"{}\"]", "a".repeat(MAX_PHRASE_CHARS + 1)))), None);
    }

    #[test]
    fn refuses_nothing_and_too_much() {
        assert_eq!(body(&mut &b""[..]), Err((400, "empty")));
        assert_eq!(body(&mut std::io::repeat(1)), Err((413, "too_large")));
        assert_eq!(body(&mut &b"sound"[..]), Ok(b"sound".to_vec()));
    }
}
