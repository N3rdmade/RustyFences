// Where each fence lives on each screen set-up (the monitors, their sizes and where they sit).
//
// A fence that is fitted to a new screen forgets where it was on the old one: a smaller screen
// squeezes it in, and fitting it back does not return it to the same place. So every fence keeps
// its own record of where it was on each set-up it has been on, and goes back to that record when
// the set-up comes back. The records are part of the fence, so they are in every backup and every
// saved profile, and a profile restores to the right places on the screen it was made on.
use super::*;
use motion::Box2;

/// Most set-ups remembered for one fence.
const KEEP: usize = 12;

/// Where a fence was on one screen set-up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub key: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub area: Option<Box2>,
}

/// A name for a screen set-up: every monitor's rectangle and work area, left to right. The same
/// monitors in the same places always give the same name.
pub fn key(monitors: &[(Box2, Box2)]) -> String {
    let mut all = monitors.to_vec();
    all.sort_by_key(|(m, _)| (m.0, m.1, m.2, m.3));
    all.iter()
        .take(16)
        .map(|(m, w)| {
            format!(
                "{},{},{},{}/{},{},{},{}",
                m.0, m.1, m.2, m.3, w.0, w.1, w.2, w.3
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

impl Panel {
    /// The fence has come to the screen set-up `key`: from another one, or from a file made on
    /// another one. What it had on the old set-up is kept. Returns whether it has been put where
    /// it was last time on this set-up; when it has not been here, the caller fits it to the screen.
    pub fn arrive(&mut self, key: &str) -> bool {
        if self.home_key == key {
            return false;
        }
        if self.home_key.is_empty() {
            self.home_key = key.to_owned();
            return false;
        }
        // The positions it is leaving were noted the last time it was settled; trust them over
        // anything the system has done to the window since.
        let left = std::mem::replace(&mut self.home_key, key.to_owned());
        if !self.homes.iter().any(|h| h.key == left) {
            self.note(&left);
        }
        match self.homes.iter().find(|h| h.key == key).cloned() {
            Some(home) => {
                (self.x, self.y, self.w, self.h) = (home.x, home.y, home.w, home.h);
                self.area = home.area;
                true
            }
            None => false,
        }
    }
    /// Writes down where the fence is now as its place on screen set-up `key`.
    fn note(&mut self, key: &str) {
        let home = Home {
            key: key.to_owned(),
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            area: self.area,
        };
        self.homes.retain(|h| h.key != key);
        self.homes.insert(0, home);
        self.homes.truncate(KEEP);
    }
    /// Keeps the fence's place up to date. Only for a fence that is where it belongs on the screen
    /// set-up it is on.
    pub fn settle(&mut self, key: &str) {
        if self.home_key == key {
            self.note(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(w: i32, h: i32) -> (Box2, Box2) {
        (Box2(0, 0, w, h), Box2(0, 0, w, h - 40))
    }
    #[test]
    fn set_ups_have_stable_names() {
        let a = key(&[screen(1920, 1080), (Box2(1920, 0, 3840, 1080), Box2(1920, 0, 3840, 1040))]);
        let b = key(&[(Box2(1920, 0, 3840, 1080), Box2(1920, 0, 3840, 1040)), screen(1920, 1080)]);
        assert_eq!(a, b);
        assert_ne!(a, key(&[screen(1920, 1080)]));
        assert_ne!(key(&[screen(1920, 1080)]), key(&[screen(2560, 1440)]));
        assert_eq!(key(&[]), "");
    }
    #[test]
    fn a_fence_goes_back_to_where_it_was() {
        let (big, small) = (key(&[screen(2560, 1440)]), key(&[screen(1920, 1080)]));
        let mut p = Panel::default();
        (p.x, p.y, p.w, p.h) = (2000, 1200, 500, 400);
        p.area = Some(Box2(0, 0, 2560, 1400));
        // Nothing is known on first sight: it is fitted by the caller.
        assert!(!p.arrive(&big));
        p.settle(&big);
        // The screen gets smaller and the fence is squeezed in.
        assert!(!p.arrive(&small));
        (p.x, p.y) = (1400, 680);
        p.area = Some(Box2(0, 0, 1920, 1040));
        p.settle(&small);
        // And back: exactly where it was.
        assert!(p.arrive(&big));
        assert_eq!((p.x, p.y, p.w, p.h), (2000, 1200, 500, 400));
        assert_eq!(p.area, Some(Box2(0, 0, 2560, 1400)));
        assert_eq!(p.home_key, big);
        // The small screen's place was kept too.
        assert!(p.arrive(&small));
        assert_eq!((p.x, p.y, p.w, p.h), (1400, 680, 500, 400));
    }
    #[test]
    fn the_place_it_left_is_kept_even_if_it_was_never_settled() {
        let (a, b) = (key(&[screen(2560, 1440)]), key(&[screen(1920, 1080)]));
        let mut p = Panel::default();
        (p.x, p.y) = (900, 300);
        p.home_key = a.clone();
        assert!(!p.arrive(&b));
        assert_eq!(p.homes.iter().find(|h| h.key == a).map(|h| (h.x, h.y)), Some((900, 300)));
        // A record made while settled is not overwritten by what the system did to the window.
        (p.x, p.y) = (100, 100);
        p.settle(&b);
        (p.x, p.y) = (5, 5);
        assert!(!p.arrive("somewhere else"));
        assert_eq!(p.homes.iter().find(|h| h.key == b).map(|h| (h.x, h.y)), Some((100, 100)));
    }
    #[test]
    fn only_a_settled_fence_is_noted() {
        let k = key(&[screen(1920, 1080)]);
        let mut p = Panel::default();
        p.home_key = "other".into();
        p.settle(&k);
        assert!(p.homes.is_empty());
    }
    #[test]
    fn memory_is_bounded_and_saved_with_the_fence() {
        let mut p = Panel::default();
        for i in 0..40 {
            p.home_key = format!("k{i}");
            p.settle(&format!("k{i}"));
        }
        assert_eq!(p.homes.len(), KEEP);
        assert_eq!(p.homes[0].key, "k39");
        let again: Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(again.homes, p.homes);
        assert_eq!(again.home_key, p.home_key);
        // Layouts from before this existed still load.
        let mut old = serde_json::to_value(Panel::default()).unwrap();
        old.as_object_mut().unwrap().remove("homes");
        old.as_object_mut().unwrap().remove("home_key");
        let loaded: Panel = serde_json::from_value(old).unwrap();
        assert!(loaded.homes.is_empty() && loaded.home_key.is_empty());
    }
}
