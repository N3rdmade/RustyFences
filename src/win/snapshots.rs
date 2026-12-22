// Profiles can include a settings preview. Background saves must use the committed style.
use super::*;
use features::Preferences;

impl State {
    pub(super) fn snapshot(&self, preview: bool) -> Panel {
        let mut p = if preview { &self.p } else { self.saved_style.as_ref().unwrap_or(&self.p) }.clone();
        p.extra.view = self.widget.view(self.scroll);
        for (tab, widget) in p.panel.pages.iter_mut().zip(&self.inactive) {
            tab.extra.view = widget.view(tab.extra.view.scroll);
        }
        p
    }
}

unsafe fn current() -> Preferences {
    Preferences {
        startup: startup::enabled(),
        automatic_updates: !config().with_file_name("disable-auto-updates").exists(),
        channel: updates::saved_channel().name().into(),
        icons: fs::read(config().with_file_name("icon-folder.json")).ok()
            .and_then(|data| serde_json::from_slice(&data).ok()),
        rustyfiles: fs::read_to_string(config().with_file_name("rustyfiles-path.txt")).ok()
            .map(|path| PathBuf::from(path.trim())),
    }
}
pub(super) unsafe fn capture(excluded: &[HWND], preview: bool) -> std::io::Result<Vec<u8>> {
    let mut panels = WINDOWS.with(|v| v.borrow().iter()
        .filter(|(k, _)| !excluded.contains(k))
        .map(|(_, s)| s.snapshot(preview)).collect::<Vec<_>>());
    if let Some(first) = panels.first_mut() {
        let mut prefs = current();
        if preview {
            if let Some(start) = preferences::preview_startup() { prefs.startup = start; }
        }
        first.extra.preferences = Some(prefs);
    }
    Ok(serde_json::to_vec_pretty(&panels)?)
}

fn path_label(path: &Option<PathBuf>) -> String {
    path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Default".into())
}

// Only explicit restores can change local preferences. Loading layout.json on startup
// must never override a channel chosen while the installer or updater was running.
pub(super) unsafe fn offer(saved: Preferences) {
    let old = current();
    if old == saved { return; }
    let mut changes = String::new();
    let enabled = |b| if b { "On" } else { "Off" };
    if old.startup != saved.startup {
        changes.push_str(&format!("\nStart with Windows — {}", enabled(saved.startup)));
    }
    if old.automatic_updates != saved.automatic_updates {
        changes.push_str(&format!("\nAutomatic updates — {}", enabled(saved.automatic_updates)));
    }
    if old.channel != saved.channel {
        changes.push_str(&format!("\nUpdate channel — {}", saved.channel));
    }
    if old.icons != saved.icons {
        changes.push_str(&format!("\nIcon folder — {}", path_label(&saved.icons)));
    }
    if old.rustyfiles != saved.rustyfiles {
        changes.push_str(&format!("\nRustyFiles — {}", path_label(&saved.rustyfiles)));
    }
    if !tools::confirm(nil(), &format!("Layout restored. Also apply these saved preferences?\n{changes}\n\nChoose No to keep this PC's preferences.")) {
        return;
    }
    if old.icons != saved.icons && saved.icons.as_ref().is_none_or(|p| p.is_absolute() && p.is_dir()) {
        if let Some(dir) = &saved.icons { gallery::remember(dir); }
        else { let _ = fs::remove_file(config().with_file_name("icon-folder.json")); }
    }
    if old.rustyfiles != saved.rustyfiles {
        let file = config().with_file_name("rustyfiles-path.txt");
        match &saved.rustyfiles {
            Some(path) if rusty::valid(path) => {
                let _ = features::snapshot_text(&file, path.to_string_lossy().as_bytes());
            }
            None => { let _ = fs::remove_file(file); }
            _ => {}
        }
    }
    if old.startup != saved.startup { startup::toggle(nil()); }
    if old.automatic_updates != saved.automatic_updates { updates::toggle(); }
    if old.channel != saved.channel {
        use crate::release::Channel;
        match saved.channel.as_str() {
            "stable" => updates::set_channel(Channel::Stable, false),
            "beta" => updates::set_channel(Channel::Beta, false),
            "testing" => updates::set_channel(Channel::Testing, false),
            _ => {}
        }
    }
    if current() != saved {
        alert(nil(), "Some preferences could not be applied. Check your folders, startup and update settings. Your previous setup is under Restore backup → Before last restore.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use features::View;

    fn setup() -> Vec<Panel> {
        let mut loot = Panel::default();
        loot.title = "RustyLoot".into();
        loot.extra.kind = crate::loot::KIND;
        loot.extra.loot_hidden_from_all = vec!["Steam".into(), "GOG".into()];
        loot.extra.loot_disabled = vec!["IndieGala".into()];
        loot.extra.loot_prime = true;
        loot.extra.loot_prime_skip = vec!["Legacy Games".into()];
        loot.extra.loot_interval = 5;
        loot.extra.loot_daily_minute = 722;
        loot.extra.loot_skip_ai = true;
        loot.extra.loot_skip_mature = true;
        loot.extra.loot_skip_dlc = true;
        loot.extra.loot_minimum = 80;
        loot.extra.loot_tags = "driving".into();
        loot.extra.loot_card_width = 215;
        loot.extra.loot_notify = true;
        loot.extra.loot_automatic = true;
        loot.extra.loot_redeem = true;
        loot.extra.loot_grid_art = true;
        loot.extra.view = View { tab: 3, store: 5, offset: 6, turn: 12, ..View::default() };
        let mut folder = Panel::default();
        folder.title = "Games".into();
        folder.pins.push("Test.lnk".into());
        folder.order = folder.pins.clone();
        folder.extra.labels.push(("Test.lnk".into(), "Test".into()));
        folder.extra.view.scroll = 144;
        folder.extra.peek = true;
        folder.extra.disable_draw = true;
        folder.panel.title_font = "Segoe UI".into();
        folder.panel.bars.push(layout::Divider::new(false, 425, 600));
        folder.x = -840;
        folder.y = 210;
        folder.w = 425;
        folder.h = 600;
        folder.home_key = "two displays".into();
        folder.settle("two displays");
        folder.hover = false;
        folder.rolled = false;
        folder.combine(loot);
        folder.switch(1);
        folder.extra.preferences = Some(Preferences {
            startup: true, automatic_updates: false, channel: "beta".into(),
            icons: Some("D:/Art".into()), rustyfiles: Some("D:/RustyFiles.exe".into())
        });
        let mut monitor = Panel::default();
        monitor.hover = false;
        monitor.extra.kind = 1;
        monitor.extra.graph = 8;
        monitor.extra.graph_order = vec!["GPU".into(), "CPU".into()];
        monitor.extra.view.monitor = 2;
        let mut chain = Panel::default();
        chain.extra.chain = true;
        chain.extra.daisy = true;
        chain.extra.radial_gap = -7;
        chain.extra.locked = true;
        chain.opt.delay = 420;
        vec![folder, monitor, chain]
    }

    #[test]
    fn profile_automatic_screen_and_undo_restore_the_same_setup() {
        let root = std::env::temp_dir().join(format!("rf-full-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("backups");
        let original = setup();
        let data = serde_json::to_vec_pretty(&original).unwrap();
        for name in ["Gaming", "before-screen-change", "before-restore"] {
            features::snapshot(&dir, name, &data).unwrap();
            let file = dir.join(format!("{name}.json"));
            assert!(features::snapshot(&dir, name, b"[]").is_err());
            let mut loaded = artwork::unpack(&fs::read(file).unwrap(), &root.join("Icons")).unwrap();
            for p in &mut loaded { p.normalize(); }
            assert_eq!(loaded, original);
            for p in &loaded {
                assert_eq!(widgets::Widget::from_panel(p).view(p.extra.view.scroll), p.extra.view);
            }
            assert_eq!(features::take_preferences(&mut loaded), original[0].extra.preferences);
            assert_eq!(loaded[0].height(false), 600);
            assert_eq!(loaded[1].height(false), HEADER);
            assert!(!loaded[1].hover && loaded[2].hover && loaded[2].rolled);
            loaded[0].switch(0);
            assert_eq!(loaded[0].extra.view.scroll, 144);
            assert!(loaded[0].extra.peek && loaded[0].extra.disable_draw);
            loaded[0].switch(1);
            assert_eq!(loaded[0].extra.view, original[0].extra.view);
            assert!(loaded[0].extra.preferences.is_none());
        }
        let mut bom = vec![0xef,0xbb,0xbf];
        bom.extend_from_slice(&data);
        features::backup(&dir, &bom, b"new").unwrap();
        assert_eq!(features::recover(&dir).unwrap().1, original);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn old_profiles_default_to_all_and_leave_preferences_alone() {
        let mut v = serde_json::to_value(setup()).unwrap();
        for p in v.as_array_mut().unwrap() {
            let e = p["extra"].as_object_mut().unwrap();
            for field in ["view","preferences","loot_hidden_from_all"] { e.remove(field); }
        }
        let mut panels = features::parse_layout(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(features::take_preferences(&mut panels).is_none());
        assert_eq!(widgets::Widget::from_panel(&panels[0]).view(0), View::default());
        assert!(panels[0].extra.loot_hidden_from_all.is_empty());
        assert!(panels[0].extra.loot_prime);
        assert!(!panels[0].rolled);
    }

    #[test]
    fn invalid_store_and_tab_cannot_index_the_navigation_arrays() {
        let mut p = Panel::default();
        for (tab, store) in [(5, 1), (2, 6), (usize::MAX, usize::MAX)] {
            p.extra.view = View { tab, store, offset: 9, ..View::default() };
            assert_eq!(widgets::Widget::from_panel(&p).view(0), View::default());
        }
    }
}
