//! Files that come with a post. Nothing about one is believed: its type is what its content shows, and its name is
//! only ever shown.

use crate::{AttachmentId, Caller, Refusal, text};

/// The largest file, in bytes.
pub const MAX_SIZE: usize = 10 * 1024 * 1024;
/// The most files with one post.
pub const MAX_FILES: usize = 10;
pub const MAX_NAME: usize = 200;
/// How long a file waits for its post.
pub const WAITS_MS: i64 = 24 * 60 * 60 * 1000;

/// What a file is, by its content alone. What its name or its sender say counts for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AttachmentType {
    #[cfg_attr(feature = "serde", serde(rename = "image/png"))]
    Png,
    #[cfg_attr(feature = "serde", serde(rename = "image/jpeg"))]
    Jpeg,
    #[cfg_attr(feature = "serde", serde(rename = "image/gif"))]
    Gif,
    #[cfg_attr(feature = "serde", serde(rename = "image/webp"))]
    Webp,
    #[cfg_attr(feature = "serde", serde(rename = "application/pdf"))]
    Pdf,
    /// Any text in UTF-8, so also a web page, a script or an SVG.
    #[cfg_attr(feature = "serde", serde(rename = "text/plain"))]
    Text,
    #[cfg_attr(feature = "serde", serde(rename = "application/octet-stream"))]
    Other,
}

impl AttachmentType {
    pub const ALL: [Self; 7] = [
        Self::Png,
        Self::Jpeg,
        Self::Gif,
        Self::Webp,
        Self::Pdf,
        Self::Text,
        Self::Other,
    ];

    pub fn of(content: &[u8]) -> Self {
        match content {
            [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Self::Png,
            [0xff, 0xd8, 0xff, ..] => Self::Jpeg,
            [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Self::Gif,
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => Self::Webp,
            [b'%', b'P', b'D', b'F', b'-', ..] => Self::Pdf,
            // Text of any kind may break its lines and use tabs, and holds no other control character.
            _ if std::str::from_utf8(content).is_ok_and(is_text) => Self::Text,
            _ => Self::Other,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Pdf => "application/pdf",
            Self::Text => "text/plain",
            Self::Other => "application/octet-stream",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == raw)
    }

    /// A browser draws these without running anything in them.
    pub fn is_image(self) -> bool {
        matches!(self, Self::Png | Self::Jpeg | Self::Gif | Self::Webp)
    }

    /// The ending that a file of this type always has on the disk, or `None` when its name may choose.
    fn ending(self) -> Option<&'static str> {
        match self {
            Self::Png => Some("png"),
            Self::Jpeg => Some("jpg"),
            Self::Gif => Some("gif"),
            Self::Webp => Some("webp"),
            Self::Pdf => Some("pdf"),
            Self::Text | Self::Other => None,
        }
    }
}

fn is_text(content: &str) -> bool {
    let may_be = |c: char| !c.is_control() || matches!(c, '\n' | '\r' | '\t' | '\u{c}' | '\u{1b}');
    content.chars().all(may_be)
}

/// Checks the size of a file.
pub fn check_size(size: usize) -> Result<(), Refusal> {
    match size {
        0 => Err(Refusal::invalid(
            "that file is empty: choose one with something in it",
        )),
        1..=MAX_SIZE => Ok(()),
        _ => Err(Refusal::invalid(too_large())),
    }
}

pub fn too_large() -> String {
    format!(
        "a file has at most {}: send a smaller one",
        size_words(MAX_SIZE as u64)
    )
}

/// The name to show, on one line. Of a path only the last part is kept.
pub fn name(raw: &str) -> Result<String, Refusal> {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    // Quotes stand around it wherever an agent reads it.
    let plain = text::printable_line(last).replace(['\u{2028}', '\u{2029}', '"'], "\u{fffd}");
    text::one_line(&plain, MAX_NAME, || {
        format!("a file needs a name of 1 to {MAX_NAME} characters")
    })
}

/// What the file is called on the disk. An agent writes this into commands, so of the name that somebody gave it only
/// a plain ending is used, and none that says something else than the content does.
pub fn file_name(id: &AttachmentId, name: &str, kind: AttachmentType) -> String {
    let ending = kind.ending().map(str::to_owned).unwrap_or_else(|| {
        let fallback = if kind == AttachmentType::Text {
            "txt"
        } else {
            "bin"
        };
        let given = name.rsplit_once('.').map(|(_, ending)| ending);
        given
            .map(str::to_ascii_lowercase)
            .filter(|ending| {
                let is_plain = ending.bytes().all(|b| b.is_ascii_alphanumeric());
                let lies = AttachmentType::ALL
                    .iter()
                    .any(|kind| kind.ending() == Some(ending))
                    || ending == "jpeg";
                (1..=10).contains(&ending.len()) && is_plain && !lies
            })
            .unwrap_or_else(|| fallback.to_owned())
    });
    format!("{id}.{ending}")
}

/// Whose file it is, from what it is called on the disk.
pub fn id_in(file_name: &str) -> Option<AttachmentId> {
    AttachmentId::parse(file_name.split('.').next()?).ok()
}

/// A size as people read it.
pub fn size_words(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * KB;
    match bytes {
        0..KB => format!("{bytes} bytes"),
        KB..MB => format!("{} KB", bytes.div_ceil(KB)),
        _ => match (bytes * 10).div_ceil(MB) {
            tenths if tenths % 10 == 0 => format!("{} MB", tenths / 10),
            tenths => format!("{}.{} MB", tenths / 10, tenths % 10),
        },
    }
}

/// Only a person has files to give. An agent names a file by its path.
pub fn may_send(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the person sends files: write down where yours is",
        )),
    }
}

/// Checks the files that a post names.
pub fn check_files(files: &[AttachmentId]) -> Result<(), Refusal> {
    if files.len() > MAX_FILES {
        return Err(Refusal::invalid(format!(
            "a post has at most {MAX_FILES} files: send the others with another one"
        )));
    }
    let is_twice = |(at, file): (usize, &AttachmentId)| files[..at].contains(file);
    if files.iter().enumerate().any(is_twice) {
        return Err(Refusal::invalid("a post names each of its files once"));
    }
    Ok(())
}

/// A post took it already, or it waited too long for one, or it never came.
pub fn not_waiting() -> Refusal {
    Refusal::conflict("one of the files is not there any more: choose it again")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_says_what_a_file_is() {
        use AttachmentType::*;
        let cases: [(&[u8], AttachmentType); 14] = [
            (b"\x89PNG\r\n\x1a\nrest", Png),
            (b"\xff\xd8\xff\xe0rest", Jpeg),
            (b"GIF89arest", Gif),
            (b"RIFF\x01\x02\x03\x04WEBPVP8 ", Webp),
            (b"RIFF\x01\x02\x03\x04WAVE", Other),
            (b"%PDF-1.7", Pdf),
            (b"<html><script>alert(1)</script>", Text),
            (b"<svg xmlns='http://www.w3.org/2000/svg'/>", Text),
            ("naïve 漢字\r\n\tline".as_bytes(), Text),
            (b"\x1b[31mred\x1b[0m", Text),
            (b"PK\x03\x04", Other),
            (b"a\0b", Other),
            (b"caf\xe9", Other),
            (b"\x89PNG", Other),
        ];
        for (content, kind) in cases {
            assert_eq!(AttachmentType::of(content), kind, "{content:?}");
        }
        for kind in AttachmentType::ALL {
            assert_eq!(AttachmentType::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(AttachmentType::parse("text/html"), None);
    }

    #[test]
    fn a_name_is_one_line_and_no_path() {
        for (raw, shown) in [
            ("the board.png", "the board.png"),
            ("../../etc/passwd", "passwd"),
            ("C:\\fakepath\\a.txt", "a.txt"),
            (" a.txt ", "a.txt"),
            ("a\nb.txt", "a\u{fffd}b.txt"),
            ("a\u{2028}b", "a\u{fffd}b"),
            ("gnp.\u{202e}exe", "gnp.\u{fffd}exe"),
            ("say \"hi\"", "say \u{fffd}hi\u{fffd}"),
        ] {
            assert_eq!(name(raw).as_deref(), Ok(shown), "{raw:?}");
        }
        for bad in ["", " ", "a/", &"a".repeat(201)] {
            assert!(name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn what_stands_on_the_disk_is_plain_and_ends_as_its_content_says() {
        let id = AttachmentId::mint(1);
        for (name, kind, ending) in [
            ("x.html", AttachmentType::Png, "png"),
            ("notes.CSV", AttachmentType::Text, "csv"),
            ("notes", AttachmentType::Text, "txt"),
            ("page.png", AttachmentType::Text, "txt"),
            ("page.jpeg", AttachmentType::Other, "bin"),
            ("a.$(reboot)", AttachmentType::Text, "txt"),
            ("a.b c", AttachmentType::Other, "bin"),
            ("a.averylongending", AttachmentType::Other, "bin"),
            ("a.", AttachmentType::Text, "txt"),
            ("a.zip", AttachmentType::Other, "zip"),
        ] {
            let stored = file_name(&id, name, kind);
            assert_eq!(stored, format!("at_0000000000000001.{ending}"), "{name:?}");
            assert_eq!(id_in(&stored), Some(id.clone()));
        }
        assert_eq!(id_in(".DS_Store"), None);
    }

    #[test]
    fn sizes_and_numbers_are_bounded() {
        assert!(check_size(0).is_err() && check_size(MAX_SIZE + 1).is_err());
        assert!(check_size(1).is_ok() && check_size(MAX_SIZE).is_ok());
        let files: Vec<_> = (0..=MAX_FILES as u64).map(AttachmentId::mint).collect();
        assert!(check_files(&files).is_err());
        assert!(check_files(&files[1..]).is_ok() && check_files(&[]).is_ok());
        assert!(check_files(&[files[0].clone(), files[0].clone()]).is_err());
        for (bytes, words) in [
            (1023, "1023 bytes"),
            (1024, "1 KB"),
            (1025, "2 KB"),
            (1_572_864, "1.5 MB"),
            (MAX_SIZE as u64, "10 MB"),
        ] {
            assert_eq!(size_words(bytes), words);
        }
    }
}
