use serde::Deserialize;
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const ROOT: &str = "/N3rdmade/RustyFences/main";
pub const MAX: u64 = 64 * 1024 * 1024;
#[derive(Debug, Deserialize, Clone)]
pub struct Release {
    pub version: String,
    pub sha256: String,
    pub bytes: u64,
    pub notes: String,
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let mut out = [0; 3];
    for value in &mut out {
        let part = parts.next()?;
        if !part.bytes().all(|v| v.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *value = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}
impl Release {
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        let r: Self = serde_json::from_slice(bytes).map_err(|_| "Invalid update information.")?;
        if version(&r.version).is_none()
            || r.sha256.len() != 64
            || !r.sha256.bytes().all(|v| v.is_ascii_hexdigit())
            || !(1024..=MAX).contains(&r.bytes)
            || r.notes.len() > 1024
            || r.notes.chars().any(|c| c.is_control())
        {
            return Err("Invalid update information.");
        }
        Ok(r)
    }
    pub fn newer(&self) -> bool {
        version(&self.version) > version(CURRENT)
    }
    pub fn path(&self) -> String {
        format!("{ROOT}/downloads/RustyFences-{}-Setup.exe", self.version)
    }
    pub fn accepts(&self, data: &[u8], sum: &str) -> bool {
        data.len() as u64 == self.bytes
            && data.starts_with(b"MZ")
            && sum.eq_ignore_ascii_case(&self.sha256)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn build(v: &str) -> Result<Release, &'static str> {
        Release::parse(&serde_json::to_vec(&serde_json::json!({"version":v,"sha256":"a".repeat(64),"bytes":1024,"notes":"Updates"})).unwrap())
    }
    #[test]
    fn compare() {
        assert!(!build(CURRENT).unwrap().newer());
        assert!(!build("0.9.0").unwrap().newer());
        assert!(build("1.0.0").unwrap().newer());
        assert!(version("0.100.0") > version("0.99.1"));
    }
    #[test]
    fn invalid() {
        for v in ["0.2", "../bad", "1.0.0/other", "1..3", "1.2.3.4", "01.2.3"] {
            assert!(build(v).is_err())
        }
        assert!(Release::parse(b"{}").is_err());
    }
    #[test]
    fn verify() {
        let r = build("2.0.0").unwrap();
        let mut d = vec![0; 1024];
        d[..2].copy_from_slice(b"MZ");
        assert!(r.accepts(&d, &"A".repeat(64)));
        assert!(!r.accepts(&d, &"0".repeat(64)));
        assert!(!r.accepts(&d[1..], &r.sha256));
        assert_eq!(
            r.path(),
            "/N3rdmade/RustyFences/main/downloads/RustyFences-2.0.0-Setup.exe"
        );
    }
}

#[test]
fn distribution_hold() {
    let feed = include_bytes!("../latest.json");
    let doc: serde_json::Value = serde_json::from_slice(feed).unwrap();
    // 0.41.0 installs need parseable metadata, but must not be offered anything.
    assert_eq!(doc["version"], CURRENT);
    assert!(!Release::parse(feed).unwrap().newer());
    assert!(include_str!("../setup.nsi").starts_with("!error "));
    let win = include_str!("win.rs");
    assert!(!win.contains("WM_COPYDATA"));
    assert!(!win.contains("updates::on_exit"));
    assert!(!include_str!("win/updates.rs").contains("Command::new"));
}
