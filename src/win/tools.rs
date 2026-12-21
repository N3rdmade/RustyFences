use super::*;
use crate::flyout::Menu;
use std::cell::Cell;
thread_local! {
 static HIDDEN:Cell<bool>=const{Cell::new(false)};
 static STAMP:Cell<Stamp>=const{Cell::new((None,None))};
 static PENDING:Cell<Option<(u64,Box2)>>=const{Cell::new(None)};
 static DRAW:Cell<bool>=const{Cell::new(true)};
 static ORIGIN:Cell<Option<(HWND,i32,i32)>>=const{Cell::new(None)};
 static PEEK:Cell<bool>=const{Cell::new(false)};
 static LAST:Cell<(bool,u64,i32,i32)>=const{Cell::new((false,0,0,0))};
 static RESTORE:RefCell<Vec<Panel>>=const{RefCell::new(Vec::new())};
 static TIMER:Cell<usize>=const{Cell::new(0)};
}
fn handles() -> Vec<HWND> {
    WINDOWS.with(|v| v.borrow().iter().map(|v| v.0).collect())
}
pub unsafe fn confirm(h: HWND, text: &str) -> bool {
    MessageBoxW(
        h,
        wide(text).as_ptr(),
        wide("RustyFences").as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
    ) == IDYES
}
pub unsafe fn popup(h: HWND, m: Menu) -> i32 {
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    glass::show(h, pt, m)
}
pub unsafe fn switch_tab(h: HWND, back: bool) {
    state(h, |s| {
        s.p.tab_step(back);
        s.scroll = 0;
        s.refresh()
    });
    InvalidateRect(h, null(), 0);
    save()
}
pub unsafe fn input(h: HWND, title: &str, initial: &str, paths: &[PathBuf]) -> Option<String> {
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let a = work(&r);
    let search = !paths.is_empty();
    let height = if search { 330 } else { 94 };
    let win = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        wide("STATIC").as_ptr(),
        wide(title).as_ptr(),
        WS_POPUP | WS_CAPTION | WS_BORDER,
        r.left.min(a.2 - 460).max(a.0),
        r.top.min(a.3 - height).max(a.1),
        460,
        height,
        h,
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    if win.is_null() {
        return None;
    }
    let edit = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide("EDIT").as_ptr(),
        wide(initial).as_ptr(),
        WS_VISIBLE | WS_CHILD | ES_AUTOHSCROLL as u32,
        10,
        12,
        430,
        30,
        win,
        nil(),
        nil(),
        nil(),
    );
    let list = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide("LISTBOX").as_ptr(),
        null(),
        WS_CHILD | WS_VSCROLL | LBS_NOINTEGRALHEIGHT as u32,
        10,
        50,
        430,
        232,
        win,
        nil(),
        nil(),
        nil(),
    );
    for child in [edit, list] {
        SendMessageW(
            child,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
    }
    if search {
        ShowWindow(list, SW_SHOW);
    }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
    SendMessageW(edit, 0xb1, 0, -1);
    let mut last = None;
    let mut matches = vec![];
    let mut msg: MSG = zeroed();
    let result = loop {
        let mut buf = [0; 512];
        let len = GetWindowTextW(edit, buf.as_mut_ptr(), 512);
        let text = String::from_utf16_lossy(&buf[..len as usize]);
        if search && last.as_ref() != Some(&text) {
            last = Some(text.clone());
            matches.clear();
            SendMessageW(list, LB_RESETCONTENT, 0, 0);
            let q = text.to_lowercase();
            for path in paths
                .iter()
                .filter(|p| {
                    p.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&q)
                })
                .take(120)
            {
                let display = format!(
                    "{}     ·     {}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    path.parent().unwrap_or(std::path::Path::new("")).display()
                );
                SendMessageW(list, LB_ADDSTRING, 0, wide(display).as_ptr() as isize);
                matches.push(path);
            }
            SendMessageW(list, LB_SETCURSEL, 0, 0);
        }
        if GetForegroundWindow() != win {
            break None;
        }
        let ok = GetMessageW(&mut msg, nil(), 0, 0);
        if ok <= 0 {
            if ok == 0 {
                PostQuitMessage(msg.wParam as i32);
            }
            break None;
        }
        if msg.message == WM_KEYDOWN {
            let key = msg.wParam as u16;
            if key == VK_ESCAPE {
                break None;
            }
            if key == VK_RETURN {
                if !search {
                    break Some(text);
                }
                if let Some(path) = matches.get(SendMessageW(list, LB_GETCURSEL, 0, 0) as usize) {
                    break Some(path.to_string_lossy().into_owned());
                }
            }
            if search && matches!(key, VK_DOWN | VK_UP) {
                SendMessageW(list, WM_KEYDOWN, msg.wParam, msg.lParam);
                continue;
            }
        }
        if msg.hwnd == list && msg.message == WM_LBUTTONDBLCLK {
            if let Some(path) = matches.get(SendMessageW(list, LB_GETCURSEL, 0, 0) as usize) {
                break Some(path.to_string_lossy().into_owned());
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    };
    DestroyWindow(win);
    result
}
unsafe fn search(h: HWND) {
    let mut paths = WINDOWS.with(|v| {
        v.borrow()
            .iter()
            .flat_map(|(_, s)| s.files.clone())
            .collect::<Vec<_>>()
    });
    for k in handles() {
        let mut p = state(k, |s| s.p.clone());
        for page in &mut p.panel.pages {
            for _ in 0..=page.extra.tabs.len() {
                paths.extend(page.items().0);
                page.tab_step(false);
            }
        }
        for _ in 0..p.extra.tabs.len() {
            p.tab_step(false);
            paths.extend(p.items().0);
        }
    }
    paths.sort_by_cached_key(|v| {
        v.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    paths.dedup();
    if paths.is_empty() {
        alert(h, "No shortcuts or folder items yet.");
        return;
    }
    if let Some(p) = input(
        h,
        "Search fences   •   Enter to open   /   Esc to close",
        "",
        &paths,
    ) {
        launch(h, p.into())
    }
}
/// The fourth saved layout keeps a name of the person's choosing next to it.
fn custom_name(dir: &std::path::Path) -> String {
    fs::read_to_string(dir.join(format!("{}.name", features::CUSTOM_PROFILE)))
        .ok()
        .and_then(|v| features::profile_name(&v))
        .unwrap_or_else(|| features::CUSTOM_PROFILE.to_owned())
}
/// Asks for a name for the fourth saved layout and keeps it. The name now in use is kept if the
/// person cancels or gives one that is not usable.
unsafe fn rename_custom(h: HWND, dir: &std::path::Path) -> Option<String> {
    let name = input(
        h,
        "Name your fourth profile   •   Enter to keep   /   Esc to cancel",
        &custom_name(dir),
        &[],
    )?;
    let Some(name) = features::profile_name(&name) else {
        alert(h, "Type a name for the profile.");
        return None;
    };
    if fs::create_dir_all(dir)
        .and_then(|_| {
            features::write_synced(
                &dir.join(format!("{}.name", features::CUSTOM_PROFILE)),
                name.as_bytes(),
            )
        })
        .is_err()
    {
        alert(h, "Could not save the profile name.");
        return None;
    }
    Some(name)
}
fn age(path: &std::path::Path) -> Option<String> {
    let mins = path.metadata().ok()?.modified().ok()?.elapsed().ok()?.as_secs() / 60;
    Some(match mins {
        0 => "Just now".to_owned(),
        1..=59 => format!("{mins} min ago"),
        60..=1439 => format!("{} h ago", mins / 60),
        _ => format!("{} d ago", mins / 1440),
    })
}
pub unsafe fn profile(h: HWND, op: i32) {
    let backups = op == 112;
    let folder = if backups { "backups" } else { "profiles" };
    let dir = config().with_file_name(folder);
    const RENAME: i32 = 200;
    let (file, label) = loop {
        let mut m = Menu::default();
        // The files, and the names they are shown under.
        let slots: Vec<(String, String)> = if backups {
            (1..=10)
                .map(|i| (format!("backup-{i}"), format!("backup-{i}")))
                .chain([(
                    "before-screen-change".to_owned(),
                    "Before the last screen change".to_owned(),
                )])
                .collect()
        } else {
            let mut all: Vec<_> = features::PROFILES
                .iter()
                .map(|v| (v.to_string(), v.to_string()))
                .collect();
            all.push((features::CUSTOM_PROFILE.to_owned(), custom_name(&dir)));
            all
        };
        let mut shown = 0;
        for (i, (file, label)) in slots.iter().enumerate() {
            let path = dir.join(format!("{file}.json"));
            if op == 110 || path.exists() {
                let title = match age(&path) {
                    Some(age) => format!("{label}   ·   {age}"),
                    None => label.clone(),
                };
                m.add(i as i32 + 100, title, false);
                shown += 1;
            }
        }
        if !backups {
            if shown > 0 {
                m.divider();
            }
            m.add(RENAME, "Rename fourth profile…", false);
        }
        if shown == 0 && backups {
            alert(h, "No saved layouts are available yet.");
            return;
        }
        let n = popup(h, m);
        if n == RENAME {
            rename_custom(h, &dir);
            continue;
        }
        if !(100..100 + slots.len() as i32).contains(&n) {
            return;
        }
        break slots[(n - 100) as usize].clone();
    };
    let path = dir.join(format!("{file}.json"));
    if op == 110 {
        let custom = file == features::CUSTOM_PROFILE;
        let mut label = label;
        if custom && !dir.join(format!("{file}.name")).exists() {
            // The first time, the fourth profile gets its name.
            match rename_custom(h, &dir) {
                Some(name) => label = name,
                None => return,
            }
        }
        if path.exists() && !confirm(h, &format!("Replace the saved profile {label}?")) {
            return;
        }
        let data = WINDOWS.with(|v| {
            serde_json::to_vec_pretty(&v.borrow().iter().map(|(_, s)| &s.p).collect::<Vec<_>>())
                .unwrap()
        });
        let data = artwork::pack(&data, &config().with_file_name("Icons"));
        let tmp = path.with_extension("tmp");
        if fs::create_dir_all(dir)
            .and_then(|_| features::write_synced(&tmp, &data))
            .and_then(|_| fs::rename(tmp, path))
            .is_err()
        {
            alert(h, "Could not save this profile.")
        } else {
            MessageBoxW(
                h,
                wide(format!("Saved the current layout to {label}.")).as_ptr(),
                wide("RustyFences").as_ptr(),
                MB_ICONINFORMATION,
            );
        }
    } else if confirm(
        h,
        "Replace the current layout with this saved layout? The current layout will be backed up.",
    ) {
        if let Some(panels) = fs::read(path)
            .ok()
            .and_then(|b| artwork::unpack(&b, &config().with_file_name("Icons")))
            .filter(|v| !v.is_empty())
        {
            RESTORE.with(|v| *v.borrow_mut() = panels);
            if WINDOWS.with(|v| v.borrow().iter().any(|(k, _)| *k == h)) {
                PostThreadMessageW(GetCurrentThreadId(), WM_APP + 99, 0, 0);
            } else {
                PostMessageW(h, preferences::DONE, 2, 0);
            }
        } else {
            alert(h, "This layout cannot be read.")
        }
    }
}
unsafe fn wallpaper(h: HWND) {
    let script = r"Add-Type -AssemblyName System.Drawing
 $file=(Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper
 $img=[Drawing.Image]::FromFile($file)
 $thumb=[Drawing.Bitmap]::new($img,24,24)
 $best=-1
 for($x=0;$x -lt 24;$x++){for($y=0;$y -lt 24;$y++){
 $c=$thumb.GetPixel($x,$y)
 $rank=$c.GetSaturation()-[Math]::Abs($c.GetBrightness()-0.55)
 if($rank -gt $best){$best=$rank;$rgb=$c.ToArgb() -band 16777215}
 }}
 $rgb";
    let val = widgets::powershell(script)
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|s| s.trim().parse::<u32>().ok());
    if let Some(rgb) = val {
        state(h, |s| {
            let p = &mut s.p;
            p.freeze(sync::current());
            p.panel.glass = false;
            let c = p.opt.snapshot.as_mut().unwrap();
            c.bar = ((rgb & 0xfcfcfc) >> 2) + 0x10141a;
            c.bg = ((rgb & 0xf8f8f8) >> 3) + 0x0b1016;
            c.accent = ((rgb & 0xfefefe) >> 1) + 0x808080;
            c.fg = 0xf6f8ff;
            p.opt.accent_title = true;
            p.opt.name_color = None;
            p.black_body = false;
        })
    } else {
        alert(h, "Could not read the current Windows wallpaper image.")
    }
}
pub unsafe fn command(h: HWND, id: i32, file: Option<PathBuf>) {
    let p = state(h, |s| s.p.clone());
    let e = &p.extra;
    if id == 22 {
        search(h);
        return;
    }
    if id == 25 || id == 26 {
        let Some(path) = file else { return };
        let art = if id == 25 {
            // The picker window: saved icons, or pictures for a game from the internet.
            let Some(x) = icon_picker::choose_icon(h, Some(&path)) else {
                return;
            };
            Some(x)
        } else {
            None
        };
        state(h, |s| {
            s.p.extra.art.retain(|a| a.0 != path);
            if let Some(x) = art {
                s.p.extra.art.push((path, x));
            }
            s.icons.clear()
        });
        return;
    }
    let mut m = Menu::default();
    if id == 24 {
        if p.folder.is_some() {
            m.add(5, "Open linked folder", false);
            m.add(7, "Refresh folder", false);
        }
        if !p.hidden.is_empty() {
            m.add(20, "Show hidden items", false);
        }
        if p.folder.is_some() || !p.hidden.is_empty() {
            m.divider();
        }
        m.add(120, "Add folder tab…", false);
        if !e.tabs.is_empty() {
            for (i, tab) in e.tabs.iter().enumerate() {
                m.add(
                    200 + i as i32,
                    format!(
                        "Switch to {}",
                        tab.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    false,
                );
            }
            m.add(121, "Next tab", false);
            m.add(122, "Close current tab", false);
        }
        m.divider();
        for (i, name) in [
            "All folder items",
            "Apps and shortcuts",
            "Documents",
            "Images",
            "Audio and video",
            "Custom rule…",
        ]
        .iter()
        .enumerate()
        {
            m.add(130 + i as i32, *name, i == 0 && e.rule.is_empty());
        }
    } else {
        m.add(107, "Search fences…", false);
        m.add(114, "Create folder ChainLink…", false);
        m.add(151, "Desktop behavior  ›", false);
        m.divider();
        m.add(152, "Appearance  ›", false);
        m.add(108, "Apply theme to all fences", false);
        m.divider();
        m.add(110, "Save profile…", false);
        m.add(111, "Load profile…", false);
        m.add(112, "Restore backup…", false);
        m.divider();
        m.add(109, "Check for updates…", false);
    }
    let k = match popup(h, m) {
        id @ 151..=152 => {
            let mut sub = Menu::default();
            match id {
                151 => {
                    sub.add(105, "Desktop Peek", PEEK.with(Cell::get));
                    sub.add(106, "Draw fences on desktop", DRAW.with(Cell::get));
                }
                _ => {
                    sub.add(103, "Windows acrylic", e.acrylic);
                    sub.add(104, "Match wallpaper", false);
                }
            }
            popup(h, sub)
        }
        other => other,
    };
    match k {
        5 => {
            if let Some(path) = p.folder {
                launch(h, path)
            }
        }
        7 => state(h, |s| s.refresh()),
        20 => state(h, |s| {
            s.p.hidden.clear();
            s.refresh()
        }),
        114 => {
            if let Some(path) = choose(h) {
                desk_items::chain(path)
            }
        }
        109 => {
            updates::start("check");
            preferences::show_page(h, 11)
        }
        108 => theme_all(&p),
        107 => search(h),
        103 => state(h, |s| s.p.extra.acrylic = !e.acrylic),
        104 => wallpaper(h),
        105 => {
            let enabled = !PEEK.with(Cell::get);
            PEEK.with(|v| v.set(enabled));
            peek_timer();
            for k in handles() {
                state(k, |s| s.p.extra.peek = enabled)
            }
        }
        106 => {
            let draw = !DRAW.with(Cell::get);
            DRAW.with(|v| v.set(draw));
            for k in handles() {
                state(k, |s| {
                    s.p.extra.disable_draw = !draw;
                    for p in &mut s.p.panel.pages {
                        p.extra.disable_draw = !draw;
                    }
                });
            }
            peek_timer();
        }
        110..=112 => profile(h, k),
        120 => {
            if let Some(f) = choose(h) {
                state(h, |s| {
                    s.p.add_tab(f);
                    s.refresh()
                })
            }
        }
        200.. => {
            state(h, |s| {
                for _ in 0..=(k - 200) {
                    s.p.tab_step(false)
                }
                s.scroll = 0;
                s.refresh()
            });
        }
        121 => switch_tab(h, false),
        122 => state(h, |s| {
            s.p.tab_step(false);
            s.p.extra.tabs.pop();
            s.refresh()
        }),
        130..=135 => {
            let rule = if k == 135 {
                let Some(q) = input(
                    h,
                    "Extensions or *name   •   e.g. pdf,docx,*steam   •   Enter to save",
                    &e.rule,
                    &[],
                ) else {
                    return;
                };
                q
            } else {
                [
                    "",
                    "lnk,ink,url,exe,appref-ms",
                    "pdf,doc,docx,txt,xlsx,csv,pptx",
                    "png,jpg,jpeg,gif,webp,bmp",
                    "mp3,flac,mp4,wav,mkv,avi,mov",
                ][(k - 130) as usize]
                    .into()
            };
            let dir = if p.folder.is_none() {
                choose(h)
            } else {
                p.folder
            };
            if dir.is_some() {
                state(h, |s| {
                    s.p.extra.rule = rule;
                    s.p.folder = dir;
                    s.scroll = 0;
                    s.refresh()
                })
            }
        }
        _ => {}
    }
}
pub unsafe fn choose_art(h: HWND) -> Option<PathBuf> {
    choose_file(h, false)
}
pub unsafe fn choose_file(h: HWND, exe: bool) -> Option<PathBuf> {
    if exe {
        rusty::pick(h, "Choose emulator", "*.exe")
    } else {
        icon_picker::choose_icon(h, None)
    }
}
pub unsafe fn move_group(h: HWND, old: Panel) {
    if !old.extra.group || old.extra.locked || GetAsyncKeyState(VK_SHIFT as i32) < 0 {
        return;
    }
    let p = state(h, |s| s.p.clone());
    if p.w != old.w || p.h != old.h {
        return;
    }
    let (dx, dy) = (p.x - old.x, p.y - old.y);
    let bounds = |p: &Panel| Box2(p.x, p.y, p.x + p.w, p.y + p.height(false));
    let mut joined = vec![bounds(&old)];
    let mut pending = handles();
    pending.retain(|&k| k != h && !state(k, |s| s.p.extra.locked));
    let mut i = 0;
    while i < joined.len() {
        let Box2(x, y, u, v) = joined[i];
        i += 1;
        pending.retain(|&k| {
            let r = state(k, |s| bounds(&s.p));
            let Box2(a, b, c, d) = r;
            if (((x - c).abs() <= 2 || (u - a).abs() <= 2) && y < d && v > b)
                || (((y - d).abs() <= 2 || (v - b).abs() <= 2) && x < c && u > a)
            {
                joined.push(r);
                state(k, |s| {
                    s.p.x += dx;
                    s.p.y += dy;
                    s.p.area = None;
                });
                apply(k);
                false
            } else {
                true
            }
        });
    }
}
pub unsafe fn sync_back(h: HWND) {
    if state(h, |s| !s.back.is_null()) {
        backing(h);
    }
}
unsafe fn backing(h: HWND) {
    let (mut back, on, rad) = state(h, |s| {
        (
            s.back,
            if loot_widget::preset(&s.p) {
                s.p.extra.loot_theme == 0 && !s.widget.loot.blur_failed
            } else {
                s.p.extra.acrylic && !s.p.extra.chain && !s.p.extra.clear_body
            },
            s.p.radius,
        )
    });
    if !on || IsWindowVisible(h) == 0 || HIDDEN.with(Cell::get) {
        if !back.is_null() {
            ShowWindow(back, SW_HIDE);
        }
        return;
    }
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    if back.is_null() {
        back = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            nil(),
            nil(),
            GetModuleHandleW(null()),
            nil(),
        );
        let mode = 3u32;
        let dark = state(h, |s| !(s.p.panel.glass && s.p.panel.light)) as u32;
        DwmSetWindowAttribute(back, 20, (&dark as *const u32).cast(), 4);
        let margins = windows_sys::Win32::UI::Controls::MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        if back.is_null()
            || DwmExtendFrameIntoClientArea(back, &margins) < 0
            || DwmSetWindowAttribute(back, 38, (&mode as *const u32).cast(), 4) < 0
        {
            if !back.is_null() {
                DestroyWindow(back);
            }
            if state(h, |s| loot_widget::preset(&s.p)) {
                state(h, |s| s.widget.loot.blur_failed = true);
                InvalidateRect(h, null(), 0);
                return;
            }
            state(h, |s| s.p.extra.acrylic = false);
            if state(h, |s| s.p.panel.glass) {
                InvalidateRect(h, null(), 0);
                return;
            }
            alert(
                h,
                "Windows acrylic is unavailable. Keeping your normal transparency.",
            );
            return;
        }
        state(h, |s| s.back = back)
    }
    let (w, b) = (r.right - r.left, r.bottom - r.top);
    let mut prev = zeroed();
    GetWindowRect(back, &mut prev);
    if state(h, |s| s.back_radius != rad)
        || bx(prev) != bx(r)
        || IsWindowVisible(back) == 0
        || GetWindow(h, GW_HWNDNEXT) != back
    {
        state(h, |s| s.back_radius = rad);
        // Keep the acrylic mask inside the antialiased foreground.
        let mask = if rad == 0 {
            CreateRectRgn(0, 0, w, b)
        } else {
            CreateRoundRectRgn(1, 1, w, b, rad * 2, rad * 2)
        };
        if SetWindowRgn(back, mask, 0) == 0 {
            DeleteObject(mask);
        }
        SetWindowPos(
            back,
            h,
            r.left,
            r.top,
            w,
            b,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}
pub unsafe fn fade(h: HWND) {
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let hot = WindowFromPoint(pt) == h;
    let hide = HIDDEN.with(Cell::get);
    let (done, changed) = state(h, |s| {
        let target = if hide {
            0
        } else if s.p.extra.fade && !s.busy && !hot && s.edit.is_null() {
            137
        } else {
            255
        };
        let last = s.alpha;
        s.alpha = (last as i32 + (target - last as i32).clamp(-30, 30)) as u8;
        (target == s.alpha as i32, last != s.alpha)
    });
    if changed {
        InvalidateRect(h, null(), 0);
    }
    if done {
        KillTimer(h, 8);
        if hide {
            ShowWindow(h, SW_HIDE);
        }
    } else {
        SetTimer(h, 8, 16, None);
    }
}
pub unsafe fn effects(h: HWND) {
    adaptive_tone(h);
    backing(h);
    if IsWindowVisible(h) != 0 {
        fade(h)
    }
}
unsafe fn toggle_peek() {
    if WINDOWS.with(|v| v.borrow().iter().any(|(_, s)| s.busy || !s.edit.is_null())) {
        return;
    }
    let hide = HIDDEN.with(|v| {
        v.set(!v.get());
        v.get()
    });
    for h in handles() {
        if !hide {
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        effects(h);
    }
}
pub(super) unsafe fn class_of(win: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = GetClassNameW(win, buf.as_mut_ptr(), 128);
    String::from_utf16_lossy(&buf[..n as usize])
}
// Observe button transitions only. Leave desktop selection and capture to the shell.
pub(super) unsafe fn surface(pt: POINT) -> HWND {
    let win = WindowFromPoint(pt);
    if win.is_null() {
        return nil();
    }
    let root = GetAncestor(win, GA_ROOT);
    for h in [win, root] {
        if !GetPropW(h, wide("rustyfiles.DesktopCover").as_ptr()).is_null() {
            return h;
        }
    }
    if class_of(win) == "SysListView32"
        && class_of(GetParent(win)) == "SHELLDLL_DefView"
        && matches!(
            class_of(GetParent(GetParent(win))).as_str(),
            "WorkerW" | "Progman"
        )
    {
        return win;
    }
    if !matches!(class_of(root).as_str(), "Progman" | "WorkerW") {
        return nil();
    }
    match class_of(win).as_str() {
        "SysListView32" if class_of(GetParent(win)) == "SHELLDLL_DefView" => win,
        "Progman" | "WorkerW" | "SHELLDLL_DefView" => root,
        _ => nil(),
    }
}
// RustyFiles 1.2.2 cover.rs consults its own icon rectangles for WM_MOUSEACTIVATE.
// Only query the marked window. No activation or synthetic click is performed.
unsafe fn blank_origin(win: HWND) -> bool {
    if GetPropW(win, wide("rustyfiles.DesktopCover").as_ptr()).is_null() {
        return !selected(win);
    }
    let mut reply = 0;
    SendMessageTimeoutW(
        win,
        WM_MOUSEACTIVATE,
        win as usize,
        ((WM_LBUTTONDOWN << 16) | HTCLIENT) as isize,
        SMTO_ABORTIFHUNG | SMTO_BLOCK,
        60,
        &mut reply,
    ) != 0
        && reply == MA_NOACTIVATE as usize
}
pub(super) unsafe fn selected(win: HWND) -> bool {
    if class_of(win) != "SysListView32" {
        return false;
    }
    let mut n = 0;
    SendMessageTimeoutW(
        win,
        windows_sys::Win32::UI::Controls::LVM_GETSELECTEDCOUNT,
        0,
        0,
        SMTO_ABORTIFHUNG,
        50,
        &mut n,
    ) == 0
        || n > 0
}
type Stamp = (Option<std::time::SystemTime>, Option<std::time::SystemTime>);
pub fn layout_file() -> PathBuf {
    let dir = std::env::var_os("RUSTYFILES_CONFIG_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            config()
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("rustyfiles")
        });
    dir.join("desktop-layout.json")
}
unsafe fn desktop_stamp() -> Stamp {
    let modified = |path: PathBuf| fs::metadata(path).ok()?.modified().ok();
    (
        modified(layout_file()),
        desk_items::folder().and_then(modified),
    )
}
unsafe fn poll() {
    let down = GetAsyncKeyState(VK_LBUTTON as i32) < 0;
    let (was, t, x, y) = LAST.with(Cell::get);
    drops::poll(down);
    // RustyFiles writes icon positions 500 ms after a drop. Wait off the UI thread's
    // critical path, and discard a pending rectangle if an icon moved or input resumed.
    if let Some((due, bounds)) = PENDING.with(Cell::get) {
        if down
            || [VK_ESCAPE, VK_RBUTTON, VK_MBUTTON]
                .iter()
                .any(|k| GetAsyncKeyState(*k as i32) < 0)
        {
            PENDING.with(|v| v.set(None));
        } else if GetTickCount64() >= due {
            PENDING.with(|v| v.set(None));
            if DRAW.with(Cell::get) && STAMP.with(Cell::get) == desktop_stamp() {
                desktop::dispatch_box(false, Some(bounds));
            }
        }
    }
    if !down && !was {
        return;
    }
    let skip = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_ESCAPE, VK_RBUTTON]
        .iter()
        .any(|&k| GetAsyncKeyState(k as i32) < 0);
    if skip {
        ORIGIN.with(|v| v.set(None));
    }
    if was == down {
        if down && ORIGIN.with(Cell::get).is_some_and(|(h, _, _)| selected(h)) {
            ORIGIN.with(|v| v.set(None));
        }
        return;
    }
    let mut pt = zeroed();
    if GetCursorPos(&mut pt) == 0 {
        ORIGIN.with(|v| v.set(None));
        return;
    }
    let win = surface(pt);
    if !down {
        LAST.with(|v| v.set((false, t, x, y)));
        if let Some((start, a, b)) = ORIGIN.with(Cell::take) {
            if win == start && drops::destination(pt).is_none() {
                if let Some(bounds) =
                    motion::desktop_box((a, b), (pt.x, pt.y), work(&rect(a, b, a + 1, b + 1)))
                {
                    LAST.with(|v| v.set((false, 0, 0, 0)));
                    if !selected(win) {
                        if class_of(win) == "SysListView32" {
                            desktop::dispatch_box(false, Some(bounds))
                        } else {
                            PENDING.with(|v| v.set(Some((GetTickCount64() + 700, bounds))))
                        }
                    }
                }
            }
        }
        return;
    }
    let now = GetTickCount64();
    let mut blank = !win.is_null() && !skip && blank_origin(win);
    let desktop = !skip && !win.is_null();
    let rusty = desktop && !GetPropW(win, wide("rustyfiles.DesktopCover").as_ptr()).is_null();
    if drops::begin(
        pt,
        rusty,
        desktop && !blank,
        if desktop && !rusty { win } else { nil() },
    ) {
        blank = false;
    }
    if blank
        && PEEK.with(Cell::get)
        && t > 0
        && now - t <= GetDoubleClickTime() as u64
        && (x - pt.x).abs() <= 5
        && (y - pt.y).abs() <= 5
        && !selected(win)
    {
        toggle_peek();
        LAST.with(|v| v.set((true, 0, 0, 0)));
    } else {
        LAST.with(|v| v.set((true, if blank { now } else { 0 }, pt.x, pt.y)));
        if blank && DRAW.with(Cell::get) && !selected(win) {
            STAMP.with(|v| v.set(desktop_stamp()));
            ORIGIN.with(|v| v.set(Some((win, pt.x, pt.y))))
        }
    }
}
unsafe fn peek_timer() {
    PENDING.with(|v| v.set(None));
    TIMER.with(|v| {
        if v.get() != 0 {
            KillTimer(nil(), v.get());
            v.set(0)
        }
        ORIGIN.with(|o| o.set(None));
        LAST.with(|o| o.set((false, 0, 0, 0)));
        v.set(SetTimer(nil(), 0, 16, None))
    });
}
pub unsafe fn reveal() {
    if HIDDEN.with(Cell::get) {
        toggle_peek()
    }
}
pub unsafe fn init() {
    RegisterHotKey(nil(), 63, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'N' as u32);
    DRAW.with(|v| v.set(!WINDOWS.with(|w| w.borrow().iter().any(|(_, s)| s.p.extra.disable_draw))));
    PEEK.with(|v| v.set(WINDOWS.with(|w| w.borrow().iter().any(|(_, s)| s.p.extra.peek))));
    peek_timer();
    RegisterHotKey(nil(), 61, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'F' as u32);
    RegisterHotKey(nil(), 62, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'P' as u32);
}
pub unsafe fn global(m: &MSG) -> bool {
    if m.hwnd.is_null() && m.message == WM_TIMER && m.wParam == TIMER.with(Cell::get) {
        poll();
        return true;
    }
    if m.hwnd.is_null() && m.message == desktop::CREATE {
        desktop::dispatch(false);
        return true;
    }
    if m.message == WM_HOTKEY {
        if m.wParam == 63 {
            desktop::dispatch(true);
        }
        if m.wParam == 62 {
            toggle_peek();
        }
        if m.wParam == 61 {
            if let Some(&h) = handles().first() {
                state(h, |s| s.busy = true);
                search(h);
                state(h, |s| s.busy = false);
            }
        }
        return true;
    }
    if m.hwnd.is_null() && m.message == WM_APP + 99 {
        let panels = RESTORE.with(|v| v.take());
        if !panels.is_empty() {
            let old = handles();
            let draw = !panels.iter().any(|p| p.extra.disable_draw);
            let peek = panels.iter().any(|p| p.extra.peek);
            let expected = panels.len();
            for p in panels {
                create(p)
            }
            if handles().len() == old.len() + expected && persist_except(&old) {
                DRAW.with(|v| v.set(draw));
                PEEK.with(|v| v.set(peek));
                peek_timer();
                for k in old {
                    DestroyWindow(k);
                }
                save();
            } else {
                for k in handles() {
                    if !old.contains(&k) {
                        DestroyWindow(k);
                    }
                }
                alert(
                    nil(),
                    "Unable to load every fence. Kept the original layout.",
                );
            }
        }
        return true;
    }
    false
}
// Sample a few adjacent pixels for tone only. No screenshots or pixel data are stored.
unsafe fn adaptive_tone(h: HWND) {
    if !state(h, |s| s.p.panel.glass && !loot_widget::preset(&s.p)) || IsWindowVisible(h) == 0 {
        return;
    }
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let dc = GetDC(nil());
    if dc.is_null() {
        return;
    }
    let mut samples = Vec::with_capacity(24);
    for i in 1..=3 {
        let x = r.left + (r.right - r.left) * i / 4;
        let y = r.top + (r.bottom - r.top) * i / 4;
        for gap in [5, 32] {
            for (a, b) in [
                (x, r.top - gap),
                (x, r.bottom + gap),
                (r.left - gap, y),
                (r.right + gap, y),
            ] {
                // Other fences are not part of the background.
                let over = WindowFromPoint(POINT { x: a, y: b });
                if WINDOWS.with(|v| v.borrow().iter().any(|(k, s)| *k == over || s.back == over)) {
                    continue;
                }
                let pixel = GetPixel(dc, a, b);
                if pixel == u32::MAX {
                    continue;
                }
                samples.push(
                    ((pixel & 255) * 30 + ((pixel >> 8) & 255) * 59 + ((pixel >> 16) & 255) * 11)
                        / 100,
                );
            }
        }
    }
    ReleaseDC(nil(), dc);
    if samples.is_empty() {
        return;
    }
    let (changed, back, light) = state(h, |s| {
        let old = s.p.panel.light;
        let light = appearance::light_backdrop(&mut samples, old);
        if old != light {
            s.tone_start = GetTickCount64();
        }
        s.p.panel.light = light;
        (old != light, s.back, light)
    });
    if changed {
        SetTimer(h, 9, 16, None);
        if !back.is_null() {
            let dark = (!light) as u32;
            DwmSetWindowAttribute(back, 20, (&dark as *const u32).cast(), 4);
        }
        InvalidateRect(h, null(), 0);
    }
}
pub fn palette(s: &State, now: u64) -> style::Colors {
    if loot_widget::preset(&s.p) {
        return loot_widget::colors(s.p.extra.loot_theme, s.widget.loot.blur_failed);
    }
    let mut c = s.p.colors(sync::current());
    let elapsed = now.saturating_sub(s.tone_start);
    if s.p.panel.glass && s.tone_start > 0 && elapsed < 300 {
        let t = elapsed as f32 / 300.;
        let t = t * t * (3. - 2. * t);
        let blend = |a: u32, b: u32| {
            let ch = |n: u32| {
                ((((a >> n) & 255) as f32 * (1. - t) + ((b >> n) & 255) as f32 * t).round()) as u32
            };
            ch(16) << 16 | ch(8) << 8 | ch(0)
        };
        let light = s.p.panel.light;
        let other = if light { 0x000000 } else { 0xffffff };
        c.fg = blend(if light { 0xf8faff } else { 0x13151b }, c.fg);
        c.bar = blend(other, c.bar);
        if !s.p.black_body {
            c.bg = blend(other, c.bg);
        }
    }
    c
}

pub unsafe fn theme_all(p: &Panel) {
    for target in handles() {
        let mut r = zeroed();
        GetWindowRect(target, &mut r);
        let raw = work(&r);
        state(target, |s| {
            if s.p.extra.edge_gap != p.extra.edge_gap {
                adjust_gap(&mut s.p, raw, p.extra.edge_gap)
            }
            s.p.theme_from(p);
            s.scroll = s.scroll.min(s.p.max_scroll(s.files.len()));
            s.icons.clear();
        });
        apply(target);
    }
}
