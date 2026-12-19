use serde::Deserialize;
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const MAX: u64 = 64 * 1024 * 1024;
/// Which build line the app follows. Stable is the `main` branch; Beta is the `beta` branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Channel {
    #[default]
    Stable,
    Beta,
}
impl Channel {
    pub fn root(self) -> &'static str {
        match self {
            Channel::Stable => "/N3rdmade/RustyFences/main",
            Channel::Beta => "/N3rdmade/RustyFences/beta",
        }
    }
    pub fn branch(self) -> &'static str {
        match self {
            Channel::Stable => "main",
            Channel::Beta => "beta",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }
}
#[derive(Debug, Deserialize, Clone)]
pub struct Release {
    pub version: String,
    pub sha256: String,
    pub bytes: u64,
    pub notes: String,
}
/// `X.Y.Z`, or `X.Y.Z-beta.N` for a beta build. A beta sorts before its own release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [u32; 3],
    /// `u32::MAX` for a release, so betas of the same numbers come first.
    beta: u32,
}
impl Version {
    pub fn is_beta(self) -> bool {
        self.beta != u32::MAX
    }
}
fn digits(part: &str) -> Option<u32> {
    if part.is_empty()
        || part.len() > 5
        || !part.bytes().all(|v| v.is_ascii_digit())
        || (part.len() > 1 && part.starts_with('0'))
    {
        return None;
    }
    part.parse().ok()
}
pub fn version(s: &str) -> Option<Version> {
    let (core, beta) = match s.split_once("-beta.") {
        Some((core, n)) => (core, digits(n).filter(|n| *n > 0)?),
        None => (s, u32::MAX),
    };
    let mut parts = core.split('.');
    let mut numbers = [0; 3];
    for value in &mut numbers {
        *value = digits(parts.next()?)?;
    }
    parts.next().is_none().then_some(Version { numbers, beta })
}
impl Release {
    /// Reads a release feed. The stable feed may never carry a beta build.
    pub fn parse(bytes: &[u8], channel: Channel) -> Result<Self, &'static str> {
        let r: Self = serde_json::from_slice(bytes).map_err(|_| "Invalid update information.")?;
        let Some(v) = version(&r.version) else {
            return Err("Invalid update information.");
        };
        if (v.is_beta() && channel == Channel::Stable)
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
    /// Whether to offer this release to someone running `installed`. Checking offers newer
    /// builds only. Switching channels offers whatever the other channel has, even an older
    /// build, so that going back to the working version is always possible.
    pub fn offered(&self, installed: &str, switching: bool) -> bool {
        if switching {
            self.version != installed
        } else {
            version(&self.version) > version(installed)
        }
    }
    pub fn path(&self, channel: Channel) -> String {
        format!(
            "{}/downloads/RustyFences-{}-Setup.exe",
            channel.root(),
            self.version
        )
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
    fn build(v: &str, channel: Channel) -> Result<Release, &'static str> {
        Release::parse(&serde_json::to_vec(&serde_json::json!({"version":v,"sha256":"a".repeat(64),"bytes":1024,"notes":"Updates"})).unwrap(), channel)
    }
    #[test]
    fn compare() {
        let stable = |v: &str| build(v, Channel::Stable).unwrap();
        // Whatever version this is built as, it is not offered to itself.
        assert!(version(CURRENT).is_some());
        assert!(!stable("0.41.10").offered("0.41.10", false));
        assert!(!stable("0.9.0").offered("0.41.10", false));
        assert!(stable("1.0.0").offered("0.41.10", false));
        assert!(stable("1.0.0").offered(CURRENT, false));
        assert!(version("0.100.0") > version("0.99.1"));
        assert!(version("0.41.10") > version("0.41.9"));
    }
    #[test]
    fn beta_builds_sort_before_their_release() {
        assert!(version("0.42.0-beta.1") < version("0.42.0-beta.2"));
        assert!(version("0.42.0-beta.9") < version("0.42.0"));
        assert!(version("0.42.0-beta.10") > version("0.42.0-beta.9"));
        assert!(version("0.41.10") < version("0.42.0-beta.1"));
        assert!(version("0.42.0-beta.3").unwrap().is_beta());
        assert!(!version("0.42.0").unwrap().is_beta());
    }
    #[test]
    fn checking_offers_newer_builds_only() {
        let beta = build("0.42.0-beta.2", Channel::Beta).unwrap();
        assert!(beta.offered("0.41.10", false));
        assert!(beta.offered("0.42.0-beta.1", false));
        assert!(!beta.offered("0.42.0-beta.2", false));
        assert!(!beta.offered("0.42.0", false));
    }
    #[test]
    fn switching_offers_the_other_build_even_when_older() {
        // Back to the working build from a beta.
        let stable = build("0.41.10", Channel::Stable).unwrap();
        assert!(!stable.offered("0.42.0-beta.2", false));
        assert!(stable.offered("0.42.0-beta.2", true));
        // Already on it: nothing to switch.
        assert!(!stable.offered("0.41.10", true));
    }
    #[test]
    fn the_stable_feed_never_carries_a_beta() {
        assert!(build("0.42.0-beta.1", Channel::Stable).is_err());
        assert!(build("0.42.0-beta.1", Channel::Beta).is_ok());
        assert!(build("0.42.0", Channel::Beta).is_ok());
    }
    #[test]
    fn invalid() {
        for v in [
            "0.2", "../bad", "1.0.0/other", "1..3", "1.2.3.4", "01.2.3", "0.42.0-beta.0",
            "0.42.0-beta.", "0.42.0-beta.01", "0.42.0-rc.1", "0.42.0-beta.1.2", "0.42.0-beta.1/..",
            "0.42-beta.1", "-beta.1",
        ] {
            assert!(build(v, Channel::Beta).is_err(), "{v}")
        }
        assert!(Release::parse(b"{}", Channel::Stable).is_err());
    }
    #[test]
    fn verify() {
        let r = build("2.0.0", Channel::Stable).unwrap();
        let mut d = vec![0; 1024];
        d[..2].copy_from_slice(b"MZ");
        assert!(r.accepts(&d, &"A".repeat(64)));
        assert!(!r.accepts(&d, &"0".repeat(64)));
        assert!(!r.accepts(&d[1..], &r.sha256));
        assert_eq!(
            r.path(Channel::Stable),
            "/N3rdmade/RustyFences/main/downloads/RustyFences-2.0.0-Setup.exe"
        );
        assert_eq!(
            build("0.42.0-beta.1", Channel::Beta).unwrap().path(Channel::Beta),
            "/N3rdmade/RustyFences/beta/downloads/RustyFences-0.42.0-beta.1-Setup.exe"
        );
    }
}
