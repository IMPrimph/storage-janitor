//! Licensing: a signed licence verified offline, and what the free version may do.
//!
//! A licence is `<payload>.<signature>`, both base64url. The payload is JSON; the
//! signature is Ed25519 over the payload bytes, checked against the public key
//! embedded here. Nothing in this module touches the network: a payment provider
//! hands the buyer a licence (directly, or through one activation call made by the
//! app shell), and from then on the check is local.

use crate::audit::{append_line, AuditEntry};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How much the free version may remove in total before a licence is needed.
pub const FREE_ALLOWANCE_BYTES: u64 = 2_000_000_000;

const PRODUCT: &str = "storage-janitor";

// ponytail: this is the DEVELOPMENT signing key (private half in
// ~/.tauri/storage-janitor-licence-dev.key, made by `examples/licence_tool`). Generate a
// production key and replace this before the first paid release.
const PUBLIC_KEY: [u8; 32] = [
    90, 248, 186, 161, 138, 38, 178, 174, 110, 205, 133, 136, 19, 181, 200, 101, 142, 170, 121, 112, 19, 116, 81, 40, 97, 172,
    37, 134, 78, 108, 66, 244,
];

/// What a licence unlocks. The one place that says which features are paid:
/// change `needs_licence` here and every check in the app follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Feature {
    /// The lists behind the home screen's suggestions (unused apps, leftovers, old backups…).
    Suggestions,
    /// One-click fixes for what the scan can't remove as files: local snapshots, the Spotlight index.
    SystemFixes,
    /// What grew since an earlier scan.
    Growth,
    /// The hourly background check that warns when the disk is nearly full.
    LowDiskWarning,
}

impl Feature {
    pub const ALL: [Feature; 4] = [Feature::Suggestions, Feature::SystemFixes, Feature::Growth, Feature::LowDiskWarning];

    pub fn needs_licence(self) -> bool {
        match self {
            Feature::Suggestions => true,
            Feature::SystemFixes => true,
            Feature::Growth => true,
            Feature::LowDiskWarning => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Licence {
    product: String,
    /// The provider's order or licence reference; shown in Settings.
    pub id: String,
    /// ISO date the licence was issued.
    pub issued: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenceError {
    /// Not `<payload>.<signature>` in base64url.
    Malformed,
    /// The signature doesn't match: edited, or signed with another key.
    BadSignature,
    /// A valid licence for a different product.
    WrongProduct,
}

impl LicenceError {
    pub fn message(self) -> &'static str {
        match self {
            LicenceError::Malformed => "That doesn't look like a licence key. Paste the whole key, with nothing added.",
            LicenceError::BadSignature => "This licence key isn't valid.",
            LicenceError::WrongProduct => "This licence key is for a different app.",
        }
    }
}

/// Signs a licence. Used by the issuing side (the licence tool, later a provider hook), never by the app.
pub fn sign(id: &str, issued: &str, signing_key: &[u8; 32]) -> String {
    let payload = serde_json::to_vec(&Licence { product: PRODUCT.into(), id: id.into(), issued: issued.into() })
        .expect("a licence always serialises");
    let signature = SigningKey::from_bytes(signing_key).sign(&payload);
    format!("{}.{}", URL_SAFE_NO_PAD.encode(&payload), URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

/// Checks a licence key against the embedded public key.
pub fn verify(token: &str) -> Result<Licence, LicenceError> {
    verify_with(token, &PUBLIC_KEY)
}

fn verify_with(token: &str, public_key: &[u8; 32]) -> Result<Licence, LicenceError> {
    let (payload, signature) = token.trim().split_once('.').ok_or(LicenceError::Malformed)?;
    let payload = URL_SAFE_NO_PAD.decode(payload).map_err(|_| LicenceError::Malformed)?;
    let signature = URL_SAFE_NO_PAD.decode(signature).map_err(|_| LicenceError::Malformed)?;
    let signature = Signature::from_slice(&signature).map_err(|_| LicenceError::Malformed)?;
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| LicenceError::BadSignature)?;
    key.verify(&payload, &signature).map_err(|_| LicenceError::BadSignature)?;
    let licence: Licence = serde_json::from_slice(&payload).map_err(|_| LicenceError::Malformed)?;
    if licence.product != PRODUCT {
        return Err(LicenceError::WrongProduct);
    }
    Ok(licence)
}

/// The licence key on disk. It is re-verified on every read, so an edited file is just "no licence".
pub struct LicenceStore {
    file_path: PathBuf,
}

impl LicenceStore {
    pub fn new(file_path: impl Into<PathBuf>) -> Self {
        Self { file_path: file_path.into() }
    }

    pub fn load(&self) -> Option<Licence> {
        std::fs::read_to_string(&self.file_path).ok().and_then(|token| verify(&token).ok())
    }

    pub fn save(&self, token: &str) -> std::io::Result<()> {
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.file_path, token.trim())
    }

    pub fn clear(&self) -> std::io::Result<()> {
        match std::fs::remove_file(&self.file_path) {
            Err(remove_error) if remove_error.kind() != std::io::ErrorKind::NotFound => Err(remove_error),
            _ => Ok(()),
        }
    }
}

/// Bytes the free allowance has been spent on: what the history says was removed without a licence.
/// The history can be deleted, so `AllowanceMark` keeps a second note of the total.
pub fn allowance_used(history: &[AuditEntry]) -> u64 {
    history
        .iter()
        // A removal that failed part-way still counts for the part that went; one that was refused freed nothing.
        .filter(|entry| entry.metered && !entry.status.starts_with("rejected"))
        .map(|entry| entry.bytes_freed)
        .sum()
}

#[cfg(any(test, feature = "test-support"))]
impl Licence {
    /// A licence for tests in other crates, which can't sign one against the embedded key.
    pub fn for_tests() -> Self {
        Self { product: PRODUCT.into(), id: "test-licence".into(), issued: "2026-10-01".into() }
    }
}

/// What this copy of the app may do right now.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlement {
    pub licence: Option<Licence>,
    pub allowance_bytes: u64,
    pub allowance_used: u64,
}

impl Entitlement {
    pub fn new(licence: Option<Licence>, history: &[AuditEntry]) -> Self {
        Self { licence, allowance_bytes: FREE_ALLOWANCE_BYTES, allowance_used: allowance_used(history) }
    }

    pub fn licensed(&self) -> bool {
        self.licence.is_some()
    }

    pub fn allows(&self, feature: Feature) -> bool {
        self.licensed() || !feature.needs_licence()
    }

    /// Bytes the free version may still remove; `None` when licensed (no limit).
    pub fn allowance_left(&self) -> Option<u64> {
        (!self.licensed()).then(|| self.allowance_bytes.saturating_sub(self.allowance_used))
    }
}

/// A second note of how much of the free allowance has been used, kept apart from the removal
/// history, so that deleting the history doesn't hand the allowance back. It only ever goes up.
/// It is a plain number in a small file: a speed bump for the casual case, not a lock. Anyone
/// who deletes both starts again, and anyone can still remove by hand what the app shows them.
// ponytail: once the app is signed with a Developer ID, keep this in the Keychain as well. On an
// unsigned build macOS would ask for the login password again after every update.
pub struct AllowanceMark {
    path: PathBuf,
}

impl AllowanceMark {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Bytes noted as used; nothing when the note is missing or isn't a number.
    pub fn read(&self) -> u64 {
        std::fs::read_to_string(&self.path).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
    }

    /// Notes `used` if that is more than the note already says.
    pub fn raise(&self, used: u64) {
        if used <= self.read() {
            return;
        }
        if let Some(folder) = self.path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        // A note that can't be written just stays behind the history; a removal is never held up for it.
        let _ = std::fs::write(&self.path, used.to_string());
    }
}

impl Entitlement {
    /// Counts whichever is larger, the history or the note, and brings the note up to date.
    pub fn remembering(mut self, mark: &AllowanceMark) -> Self {
        self.allowance_used = self.allowance_used.max(mark.read());
        mark.raise(self.allowance_used);
        self
    }
}

/// One line in the licence log: activations, rejected keys, removals of the licence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenceEvent {
    pub timestamp: String,
    pub event: String,
    pub detail: String,
}

/// Appends a licence event as one JSON line, next to the removal history.
pub fn record_event(file_path: &std::path::Path, event: &LicenceEvent) -> std::io::Result<()> {
    append_line(file_path, &serde_json::to_string(event).map_err(std::io::Error::other)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: [u8; 32] = [7; 32];

    fn test_public_key() -> [u8; 32] {
        SigningKey::from_bytes(&TEST_KEY).verifying_key().to_bytes()
    }

    fn removal(bytes: u64, status: &str) -> AuditEntry {
        AuditEntry {
            operation_id: "op-1".into(),
            timestamp: "2026-10-01T10:00:00Z".into(),
            trigger: "Free up space".into(),
            app: None,
            path: "/a".into(),
            bytes_freed: bytes,
            status: status.into(),
            regenerates: true,
            metered: true,
        }
    }

    #[test]
    fn only_metered_removals_use_the_allowance() {
        let licensed_removal = AuditEntry { metered: false, ..removal(900, "deleted") };
        assert_eq!(allowance_used(&[removal(100, "deleted"), licensed_removal]), 100);
    }

    #[test]
    fn a_signed_licence_verifies() {
        let token = sign("order-42", "2026-10-01", &TEST_KEY);
        let licence = verify_with(&token, &test_public_key()).expect("valid licence");
        assert_eq!(licence.id, "order-42");
        assert_eq!(licence.issued, "2026-10-01");
    }

    #[test]
    fn an_edited_licence_is_rejected() {
        let token = sign("order-42", "2026-10-01", &TEST_KEY);
        let (payload, signature) = token.split_once('.').unwrap();
        let mut bytes = URL_SAFE_NO_PAD.decode(payload).unwrap();
        let position = bytes.iter().position(|byte| *byte == b'4').unwrap();
        bytes[position] = b'9';
        let edited = format!("{}.{}", URL_SAFE_NO_PAD.encode(bytes), signature);
        assert_eq!(verify_with(&edited, &test_public_key()), Err(LicenceError::BadSignature));
    }

    #[test]
    fn a_licence_signed_with_another_key_is_rejected() {
        let token = sign("order-42", "2026-10-01", &[9; 32]);
        assert_eq!(verify_with(&token, &test_public_key()), Err(LicenceError::BadSignature));
    }

    #[test]
    fn garbage_is_malformed() {
        assert_eq!(verify_with("not a key", &test_public_key()), Err(LicenceError::Malformed));
        assert_eq!(verify_with("abc.def", &test_public_key()), Err(LicenceError::Malformed));
    }

    #[test]
    fn another_products_licence_is_rejected() {
        let payload = br#"{"product":"other-app","id":"x","issued":"2026-10-01"}"#;
        let signature = SigningKey::from_bytes(&TEST_KEY).sign(payload);
        let token = format!("{}.{}", URL_SAFE_NO_PAD.encode(payload), URL_SAFE_NO_PAD.encode(signature.to_bytes()));
        assert_eq!(verify_with(&token, &test_public_key()), Err(LicenceError::WrongProduct));
    }

    #[test]
    fn the_allowance_counts_only_what_was_removed() {
        let history = [removal(700, "deleted"), removal(300, "trashed"), removal(0, "rejected:AppRunning"), removal(0, "failed:x")];
        assert_eq!(allowance_used(&history), 1000);
    }

    #[test]
    fn the_free_version_is_metered_and_a_licence_is_not() {
        let history = [removal(FREE_ALLOWANCE_BYTES - 500, "deleted")];
        let free = Entitlement::new(None, &history);
        assert_eq!(free.allowance_left(), Some(500));
        assert!(!free.allows(Feature::Suggestions));

        let over = Entitlement::new(None, &[removal(FREE_ALLOWANCE_BYTES + 1, "deleted")]);
        assert_eq!(over.allowance_left(), Some(0), "never goes negative");

        let licence = verify_with(&sign("order-42", "2026-10-01", &TEST_KEY), &test_public_key()).unwrap();
        let paid = Entitlement::new(Some(licence), &history);
        assert_eq!(paid.allowance_left(), None);
        assert!(Feature::ALL.iter().all(|feature| paid.allows(*feature)));
    }

    #[test]
    fn licence_events_append_as_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("licence.jsonl");
        for event in ["activated", "removed"] {
            record_event(&path, &LicenceEvent { timestamp: "t".into(), event: event.into(), detail: "order-42".into() }).unwrap();
        }
        let lines: Vec<LicenceEvent> = std::fs::read_to_string(&path).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].event, "removed");
    }

    #[test]
    fn an_event_after_a_torn_line_starts_on_its_own_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("licence.jsonl");
        std::fs::write(&path, "{\"timestamp\":\"t\",\"eve").unwrap();
        record_event(&path, &LicenceEvent { timestamp: "t".into(), event: "activated".into(), detail: "order-42".into() }).unwrap();
        let contents = std::fs::read_to_string(&path).unwrap();
        let last: LicenceEvent = serde_json::from_str(contents.lines().last().unwrap()).unwrap();
        assert_eq!(last.event, "activated");
    }

    #[test]
    fn deleting_the_history_does_not_bring_the_allowance_back() {
        let folder = tempfile::tempdir().unwrap();
        let mark = AllowanceMark::new(folder.path().join("mark"));
        let spent = Entitlement::new(None, &[removal(1_500_000_000, "deleted")]).remembering(&mark);
        assert_eq!(spent.allowance_left(), Some(500_000_000));

        let after_the_history_is_deleted = Entitlement::new(None, &[]).remembering(&mark);
        assert_eq!(after_the_history_is_deleted.allowance_left(), Some(500_000_000));
    }

    #[test]
    fn the_mark_never_goes_down() {
        let folder = tempfile::tempdir().unwrap();
        let mark = AllowanceMark::new(folder.path().join("mark"));
        mark.raise(100);
        mark.raise(40);
        assert_eq!(mark.read(), 100);
    }

    #[test]
    fn a_garbled_mark_counts_as_nothing_and_is_written_over() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mark");
        std::fs::write(&path, "not a number").unwrap();
        let mark = AllowanceMark::new(path);
        assert_eq!(mark.read(), 0);
        mark.raise(7);
        assert_eq!(mark.read(), 7);
    }

    #[test]
    fn a_deleted_mark_is_written_again_from_the_history() {
        let folder = tempfile::tempdir().unwrap();
        let mark = AllowanceMark::new(folder.path().join("not/there/yet/mark"));
        let entitlement = Entitlement::new(None, &[removal(1_500_000_000, "deleted")]).remembering(&mark);
        assert_eq!(entitlement.allowance_left(), Some(500_000_000));
        assert_eq!(mark.read(), 1_500_000_000);
    }
}
