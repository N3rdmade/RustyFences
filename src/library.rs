// One pin per shortcut. The launcher is just a local grouping, never a change to its target.
use super::*;
use std::path::Path;

#[derive(Default,Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Library {
    pub rows: u8,
    pub tabs: Vec<String>,
    pub selected: String,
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
        true
    }
    pub fn remove(&mut self, name:&str) {
        self.tabs.retain(|s|s!=name);
        self.groups.retain(|(_,s)|s!=name);
        if self.selected==name { self.selected.clear(); }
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
        if !self.selected.is_empty() && self.tabs.contains(&self.selected){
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
        self.extra.library.as_ref().map_or(0, |l| l.row_count().min(room))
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
