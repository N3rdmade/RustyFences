pub const PAGES: [&str; 12] = [
    "Colors & transparency",
    "Icons & layout",
    "Motion",
    "Fence & startup",
    "Themes",
    "Fonts",
    "Dividers",
    "Docking & tabs",
    "Layouts & backups",
    "Layout lock",
    "Experimental",
    "About & updates",
];
pub fn matching(query: &str) -> Vec<i32> {
    let aliases = [
        "color colour opacity tint background eyedropper transparency",
        "label alignment center corners rounded square radius spacing file extensions hide size",
        "animation hover delay speed roll up snap open",
        "folder title rename name login windows startup link portal hidden launcher collapsed bar icon chainlink monitor graph meters tiles bars",
        "theme accent glass black dropdown windows rustyfiles",
        "font online download typeface text",
        "separator divider line",
        "edge gap padding margin vertical side left right edge tabs dock auto fade group spacing",
        "save restore backup profile load recover layout gaming work general shared shortcuts public desktop import personal move",
        "lock locked unlock pin position move drag drop resize",
        "emulator emulators console daisy chain games",
        "version github check for updates rustyfiles location",
    ];
    [3, 9, 4, 0, 1, 5, 6, 7, 2, 8, 10, 11]
        .into_iter()
        .filter(|&i| {
            let v = format!(
                "{} {}",
                PAGES[i as usize].to_lowercase(),
                aliases[i as usize]
            );
            query.split_whitespace().all(|part| v.contains(part))
        })
        .collect()
}

#[test]
fn pages_and_queries() {
    let mut pages = matching("");
    pages.sort();
    assert_eq!(pages, (0..12).collect::<Vec<_>>());
    for key in ["save", "restore", "backup", "load profile"] {
        assert_eq!(matching(key), vec![8]);
    }
    assert_eq!(matching("shared shortcuts"), vec![8]);
    assert_eq!(matching("check for updates"), vec![11]);
    assert_eq!(matching("vertical"), vec![7]);
    assert_eq!(matching("lock"), vec![9]);
    assert_eq!(matching("file extensions"), vec![1]);
    assert!(matching("nonsense").is_empty());
}
