//! Links as the app handles them: checking a typed one, and the state of
//! the link editor ([`crate::shell::link_modal`]).

use reasoncraft_core::NodeId;
use reasoncraft_core::link;
pub use reasoncraft_core::link::{safe_link, visible_link};

use crate::i18n::t;

/// The link being edited: the box it belongs to and the field's text.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkEdit {
    pub node: NodeId,
    pub text: String,
    /// Shown under the field after a Save with an invalid link.
    pub error: Option<String>,
    /// The field should take keyboard focus on its next frame.
    pub focus: bool,
}

impl LinkEdit {
    pub fn new(node: NodeId, link: Option<&str>) -> Self {
        Self {
            node,
            text: link.unwrap_or_default().to_owned(),
            error: None,
            focus: true,
        }
    }
}

/// Why a link was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    Invalid,
}

impl LinkError {
    pub fn message(self) -> String {
        match self {
            LinkError::Invalid => t("link.invalid"),
        }
    }
}

/// Check a typed link: see [`reasoncraft_core::link::normalize_link`].
pub fn normalize_link(s: &str) -> Result<Option<String>, LinkError> {
    link::normalize_link(s).map_err(|_| LinkError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_link_cases() {
        let ok = |s: &str| Ok(Some(s.to_owned()));
        assert_eq!(normalize_link("https://a.b"), ok("https://a.b"));
        assert_eq!(normalize_link("http://a.b/x?y=1"), ok("http://a.b/x?y=1"));
        assert_eq!(normalize_link("  https://a.b  "), ok("https://a.b"));
        assert_eq!(normalize_link("a.b/c"), ok("https://a.b/c"));
        assert_eq!(
            normalize_link("example.org:8080/x"),
            ok("https://example.org:8080/x")
        );
        assert_eq!(normalize_link("mailto:x@y.z"), ok("mailto:x@y.z"));
        assert_eq!(normalize_link(""), Ok(None));
        assert_eq!(normalize_link("   "), Ok(None));
        for bad in [
            "javascript:alert(1)",
            "ftp://x",
            "file:///etc/passwd",
            "https://",
            "mailto:",
            "not a link",
            "localhost",
            "a.b/c d",
            ".b",
            "JAVASCRIPT:x",
            "file:///C:/Windows/System32/calc.exe",
            "file:x",
            "https:///x",
            r"http://\\server\share",
            r"\\server\share\x.exe",
            "//host",
            "//host.example/x",
            "user@host",
            "https://a.b/x\ny",
            "https://a\u{202E}b.example/exe.txt",
            "a\u{200B}.b/x",
            "\u{FEFF}https://a.b",
            "https://a.b\u{2066}/x",
            "mailto:x@y.z?attach=/etc/passwd",
            "mailto:x@y.z?subject=hi&Attachment=C:/secret.txt",
            "MAILTO:x@y.z?ATTACH=a",
            "mailto:x@y.z?%61ttach=a",
            "mailto:x@y.z?body=b;attach=a",
            "mailto:x@y.z?attach",
        ] {
            assert_eq!(normalize_link(bad), Err(LinkError::Invalid), "{bad:?}");
            assert_eq!(safe_link(bad), None, "{bad:?}");
        }
        assert_eq!(normalize_link("Https://a.b"), ok("Https://a.b"));
        // After the host, invisible marks are escaped, not refused.
        assert_eq!(
            normalize_link("https://a.b/\u{202E}exe.txt"),
            ok("https://a.b/%E2%80%AEexe.txt")
        );
        // Only a parameter named attach/attachment is refused.
        for fine in [
            "mailto:x@y.z?subject=attach&body=attachment",
            "mailto:x@y.z?attached=1",
            "mailto:attach@y.z",
            "https://a.b/?attach=x",
        ] {
            assert_eq!(normalize_link(fine), ok(fine), "{fine:?}");
            assert_eq!(safe_link(fine), Some(fine.into()), "{fine:?}");
        }
        assert_eq!(safe_link("example.org"), Some("https://example.org".into()));
        assert_eq!(
            safe_link("https://ok.example"),
            Some("https://ok.example".into())
        );
        assert_eq!(visible_link("a\u{202E}b\n"), "a\u{FFFD}b\u{FFFD}");
        assert_eq!(LinkError::Invalid.message(), t("link.invalid"));
        assert_ne!(t("link.invalid"), "link.invalid");
    }

    #[test]
    fn mailto_fragment_and_encoded_names_refused() {
        for bad in [
            "mailto:x@y.z?subject=a#&attach=/etc/passwd",
            "mailto:x@y.z?attach%00=/x",
            "mailto:x@y.z?%00attach=/x",
            "mailto:x@y.z?att%25ach=/x",
            "mailto:x@y.z?a%zzb=1",
            "mailto:x@y.z?subject=a#;Attachment=/x",
        ] {
            assert_eq!(normalize_link(bad), Err(LinkError::Invalid), "{bad:?}");
            assert_eq!(safe_link(bad), None, "{bad:?}");
        }
        for fine in [
            "mailto:x@y.z?subject=hi",
            "mailto:x@y.z?subject=a%25b&body=100%25",
            "mailto:x@y.z?subject=a#frag",
        ] {
            assert_eq!(safe_link(fine), Some(fine.into()), "{fine:?}");
        }
    }
}
