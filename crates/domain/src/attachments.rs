//! Files that come with a post.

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
}
