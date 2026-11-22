//! Export seam: hands a text payload to the platform. The JNI implementation
//! lives in `android`; tests use `FakeExporter`.

#[cfg(target_os = "android")]
pub mod android;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportError(pub String);

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "export failed: {}", self.0)
    }
}

/// Delivers an export document to the user (share sheet on Android).
pub trait Exporter {
    /// Share `text` as plain text under `title`. Fire and forget: there is no
    /// result callback.
    fn share_text(&self, title: &str, text: &str) -> Result<(), ExportError>;
}

/// Records what it was asked to share.
#[derive(Default)]
pub struct FakeExporter {
    pub shared: std::cell::RefCell<Vec<(String, String)>>,
}

impl Exporter for FakeExporter {
    fn share_text(&self, title: &str, text: &str) -> Result<(), ExportError> {
        self.shared
            .borrow_mut()
            .push((title.to_owned(), text.to_owned()));
        Ok(())
    }
}

/// Prototype-sized payload (~63 bytes per entry) for size testing.
pub fn sample_payload(bytes: usize) -> String {
    let entry = "{\"period\":\"2026-W45\",\"level\":\"plus\",\"value\":83.2},\n";
    let mut s = String::from("[\n");
    while s.len() < bytes {
        s.push_str(entry);
    }
    s.truncate(bytes);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_records_shares() {
        let f = FakeExporter::default();
        f.share_text("t", "body").unwrap();
        assert_eq!(f.shared.borrow()[0], ("t".into(), "body".into()));
    }

    #[test]
    fn sample_payload_has_requested_size() {
        assert_eq!(sample_payload(1000).len(), 1000);
    }
}
