// One pin per shortcut. The launcher is just a local grouping, never a change to its target.
use super::*;
use std::path::Path;

#[derive(Default,Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Library {
    pub rows: u8,
    // Missing in older layouts, which always included the All tab.
    pub hide_all_tab: bool,
    pub tabs: Vec<String>,
    pub selected: String,
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub hidden: std::collections::BTreeSet<String>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub launchers: std::collections::BTreeMap<String,PathBuf>,
    pub groups: Vec<(PathBuf,String)>,
}
impl Library {
    // Older saves have no row preference.
    pub fn row_count(&self) -> usize { self.rows.clamp(1,5) as usize }
    pub fn add(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || name.eq_ignore_ascii_case("All") || name.chars().any(char::is_control)
            || name.chars().count()>40 || self.tabs.len()>=64 ||
            self.tabs.iter().any(|s|s.eq_ignore_ascii_case(name)) { return false; }
        self.tabs.push(name.into());
        if self.hide_all_tab && self.selected.is_empty() {self.reconcile_selection();}
        true
    }
    pub fn visible(&self, name:&str) -> bool {
        !self.hidden.contains(name) && self.tabs.iter().any(|n|n==name)
    }
    pub fn reconcile_selection(&mut self) {
        if !self.selected.is_empty() && !self.visible(&self.selected) {
            self.selected.clear();
        }
        if self.hide_all_tab && self.selected.is_empty() {
            if let Some(name)=self.tabs.iter().find(|n|!self.hidden.contains(*n)){
                self.selected=name.clone();
            }
        }
    }
    pub fn show(&mut self,name:&str,on:bool) -> bool {
        // Restoring a tab removed by older builds is also a visibility action.
        if !self.tabs.iter().any(|n|n==name) {
            return on && self.add(name)
        }
        if on {
            self.hidden.remove(name);
        } else {
            self.hidden.insert(name.to_owned());
        }
        self.reconcile_selection();
        true
    }
    pub fn capacity(&self,w:i32) -> (usize,usize) {
        let first=((w-85)/68).clamp(2,11) as usize;
        (first - usize::from(!self.hide_all_tab), ((w-16)/68).clamp(1,11) as usize)
    }
    pub fn used_rows(&self,w:i32) -> usize {
        if self.row_count()==1 {return 1}
        let (first,rest)=self.capacity(w);
        let visible=self.tabs.iter().filter(|n|!self.hidden.contains(*n)).count();
        (1+visible.saturating_sub(first).div_ceil(rest)).min(self.row_count())
    }
    pub fn remove(&mut self, name:&str) {
        self.hidden.remove(name);
        self.launchers.remove(name);
        self.tabs.retain(|s|s!=name);
        self.groups.retain(|(_,s)|s!=name);
        self.reconcile_selection();
    }
    pub fn group(&self,path:&Path) -> Option<&str> {
        self.groups.iter().find(|(p,_)|p==path).map(|(_,s)|s.as_str())
    }
    pub fn assign(&mut self,path:&Path,name:&str) {
        if !name.is_empty() && !self.tabs.iter().any(|s|s==name) {return}
        self.groups.retain(|(p,_)|p!=path);
        if !name.is_empty(){self.groups.push((path.into(),name.into()));}
    }
    pub fn filter(&self, files:&mut Vec<PathBuf>) {
        if self.hide_all_tab && self.selected.is_empty() {
            // No visible launchers. Keep the pins intact until one is enabled.
            files.clear();
        } else if !self.selected.is_empty() && self.visible(&self.selected){
            let members:std::collections::HashSet<_>=self.groups.iter()
                .filter(|(_,g)|g==&self.selected).map(|(p,_)|p).collect();
            files.retain(|p|members.contains(p));
        }
    }
}
impl Panel {
    pub fn launcher_rows(&self) -> usize {
        // Shorter stacked pages can temporarily fit fewer rows. Retain the preference.
        let room = ((self.h - HEADER - 6 - self.size - 16) / 52).max(1) as usize;
        self.extra.library.as_ref().map_or(0, |l| l.used_rows(self.w).min(room))
    }
    pub fn grid_top(&self) -> i32 {
        let rows = self.launcher_rows() as i32;
        if rows == 0 { HEADER } else { HEADER + 6 + rows * 52 }
    }
    pub fn show_group(&self, files:&mut Vec<PathBuf>) {
        if let Some(lib)=&self.extra.library {lib.filter(files);}
    }
    // Reordering one launcher replaces only its slots in the full ordering.
    pub fn set_visible_order(&mut self, order:Vec<PathBuf>) {
        if self.extra.library.as_ref().is_some_and(|l| !l.selected.is_empty()) {
            let mut all=self.items().0;
            let mut next=order.iter();
            for path in &mut all {
                if order.contains(path) {
                    if let Some(p)=next.next(){*path=p.clone();}
                }
            }
            self.order=all;
        } else {self.order=order;}
    }
}
#[test]
fn game_library_groups_move_without_losing_other_pins_or_order(){
    let mut p=Panel::default();
    let [a,b,c]=["a.url","b.lnk","c.exe"].map(PathBuf::from);
    p.pins=vec![a.clone(),b.clone(),c.clone()];
    let mut l=Library::default();
    for n in ["Steam","Epic Games","Local"]{assert!(l.add(n));}
    assert!(!l.add(" steam ") && !l.add("All"));
    l.assign(&a,"Steam");l.assign(&c,"Steam");l.assign(&b,"Epic Games");
    l.selected="Steam".into();
    p.extra.library=Some(l);
    p.set_visible_order(vec![c.clone(),a.clone()]);
    assert_eq!(p.items().0,vec![c.clone(),b.clone(),a.clone()]);
    let l=p.extra.library.as_mut().unwrap();
    l.assign(&a,"Epic Games");
    l.selected="Epic Games".into();
    let mut q=features::parse_layout(&serde_json::to_vec(&[p.clone()]).unwrap()).unwrap().remove(0);
    assert_eq!(p,q);
    let mut shown=q.items().0;q.show_group(&mut shown);
    assert_eq!(shown,vec![b.clone(),a.clone()]);
    q.personal_shortcut(&b,Path::new("new.lnk"));
    assert_eq!(q.extra.library.as_ref().unwrap().group(Path::new("new.lnk")),Some("Epic Games"));
    q.extra.library.as_mut().unwrap().remove("Epic Games");
    let mut shown=q.items().0;q.show_group(&mut shown);
    assert_eq!(shown.len(),3);
    assert_eq!(q.extra.library.unwrap().group(&a),None);
}

#[test]
fn hiding_a_launcher_preserves_games_and_app_choices_through_restore(){
    let mut p=Panel::default();
    let mut l:Library=serde_json::from_str(r#"{"tabs":["Steam","Xbox"],"selected":"Steam"}"#).unwrap();
    assert!(l.visible("Steam") && l.launchers.is_empty());
    let a=PathBuf::from("my game.url");
    let target=PathBuf::from("D:/Apps/Steam.exe");
    l.launchers.insert("Steam".into(),target.clone());
    l.assign(&a,"Steam");
    assert!(l.show("Steam",false));
    p.extra.library=Some(l);
    let mut restored=features::parse_layout(&serde_json::to_vec(&[p.clone()]).unwrap()).unwrap().remove(0);
    assert_eq!(restored,p);
    let lib=restored.extra.library.as_mut().unwrap();
    assert!(lib.selected.is_empty() && !lib.visible("Steam"));
    assert_eq!(lib.group(&a),Some("Steam"));
    assert_eq!(lib.launchers["Steam"],target);
    let mut files=vec![a.clone(),PathBuf::from("other.exe")];
    lib.filter(&mut files);
    assert_eq!(files.len(),2);
    assert!(lib.show("Steam",true));
    lib.selected="Steam".into();
    lib.filter(&mut files);
    assert_eq!(files,vec![a]);
    lib.remove("Steam");
    assert!(lib.launchers.is_empty());
}

#[test]
fn all_tab_preference_and_assignments_survive_layout_restore(){
    let mut lib:Library=serde_json::from_str(r#"{"tabs":["Epic","Steam","Xbox"]}"#).unwrap();
    assert!(!lib.hide_all_tab);
    let game=PathBuf::from("sample.url");
    lib.assign(&game,"Steam");
    lib.show("Epic",false);
    let before=lib.capacity(320);
    lib.hide_all_tab=true;
    lib.reconcile_selection();
    assert_eq!(lib.selected,"Steam");
    assert_eq!(lib.capacity(320),(before.0+1,before.1));
    let mut p=Panel::default();
    p.extra.library=Some(lib);
    let layout=serde_json::to_vec(&[p,Panel::default()]).unwrap();
    let mut restored=features::parse_layout(&layout).unwrap();
    restored[0].normalize();
    let l=restored[0].extra.library.as_mut().unwrap();
    assert!(l.hide_all_tab && l.selected=="Steam");
    let mut files=vec![game.clone(),PathBuf::from("other.url")];
    l.filter(&mut files);
    assert_eq!(files,vec![game.clone()]);
    l.show("Steam",false);
    assert_eq!(l.selected,"Xbox");
    l.remove("Xbox");
    assert!(l.selected.is_empty());
    l.filter(&mut files);
    assert!(files.is_empty());
    l.show("Steam",true);
    assert_eq!(l.selected,"Steam");
    assert_eq!(l.group(&game),Some("Steam"));
}
