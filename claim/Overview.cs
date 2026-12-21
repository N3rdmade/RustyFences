using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

namespace RustyLoot {
    public sealed class Entry {
        public string title {get;set;}
        public string store {get;set;}
        public string note {get;set;}
        public string date {get;set;}
        public int cents {get;set;}
        public string group {get;set;}
    }

    // The fence supplies a compact snapshot. No WebView or store requests on open.
    sealed class Overview : Form {
        readonly ListView list=new ListView{Dock=DockStyle.Fill,FullRowSelect=true,MultiSelect=false,
            View=View.Details,BackColor=Color.FromArgb(26,33,45),ForeColor=Color.White,BorderStyle=BorderStyle.None};
        readonly Label note=new Label{Dock=DockStyle.Bottom,Height=42,TextAlign=ContentAlignment.MiddleLeft};
        readonly FlowLayoutPanel metrics=new FlowLayoutPanel{Dock=DockStyle.Top,Height=101,WrapContents=false};
        readonly List<Button> buttons=new List<Button>();
        readonly Entry[] rows;
        int selected;
        public Overview(ClaimRequest req){
            Text="RustyLoot  •  Overview";StartPosition=FormStartPosition.CenterScreen;
            Font=new Font("Segoe UI",10);BackColor=Color.FromArgb(16,21,30);ForeColor=Color.White;
            ClientSize=new Size(865,468);MinimumSize=new Size(885,370);Padding=new Padding(14);
            rows=req.entries??new Entry[0];
            var value=Filter(1).Sum(r=>(long)r.cents);
            string[] labels={"Collected","Known value","This month","Pending keys","Ends in 24h","Accounts"};
            for(int i=0;i<labels.Length;i++){
                int id=i;
                string number=i==1?"$"+(value/100m).ToString("N2"):Filter(i).Count().ToString();
                var b=new Button{Width=132,Height=83,Text=number+Environment.NewLine+labels[i],FlatStyle=FlatStyle.Flat,ForeColor=Color.White};
                b.FlatAppearance.BorderSize=0;b.Click+=(s,e)=>ShowGroup(id);
                buttons.Add(b);metrics.Controls.Add(b);
            }
            list.Columns.Add("Game",316);list.Columns.Add("Store",124);
            list.Columns.Add("Status",195);list.Columns.Add("When",164);
            list.ItemActivate+=(s,e)=>{
                if(list.SelectedItems.Count==0)return;
                var row=(Entry)list.SelectedItems[0].Tag;
                if(selected==5 && Program.Homes.ContainsKey(row.title)){
                    using(var f=new ClaimForm(new ClaimRequest{games=new Game[0],login=row.title}))f.ShowDialog(this);
                    note.Text="Reopen Overview for the latest sign-in and feed checks.";
                }else if(selected==3){using(var f=new Codes())f.ShowDialog(this);}
            };
            Controls.Add(list);Controls.Add(metrics);Controls.Add(note);
            ShowGroup(req.login=="Accounts"?5:0);
        }
        IEnumerable<Entry> Filter(int id){
            return rows.Where(r=>id==5?r.group=="account":id==4?r.group=="ending":id==3?r.group=="key":
                r.group=="claim" && (id==0 || (id==1 && r.cents>0) ||
                (id==2 && r.date!=null && r.date.StartsWith(DateTime.UtcNow.ToString("yyyy-MM")))));
        }
        void ShowGroup(int id){
            selected=id;
            for(int j=0;j<buttons.Count;j++){
                buttons[j].BackColor=j==id?Color.FromArgb(45,108,95):Color.FromArgb(35,46,61);
            }
            list.BeginUpdate();list.Items.Clear();
            list.Columns[0].Text=id==5?"Store":"Game";
            list.Columns[1].Text=id==5?"Feed":"Store";
            list.Columns[2].Text=id==5?"Last session signal":"Status";
            list.Columns[3].Text=id==5?"Last feed sync":"When";
            foreach(var r in Filter(id)){
                var item=new ListViewItem(new[]{r.title,r.store,r.note,r.date}){Tag=r};
                list.Items.Add(item);
            }
            list.EndUpdate();
            note.Text=id==5?"Double-click a store to sign in. Feed checks and last observed sign-in are separate. Times shown in UTC.":
                id==3?"Double-click a pending key to manage your encrypted codes.":
                id==4?"Active offers with a known end time in the next 24 hours. Times shown in UTC.":
                "Retained claim history in UTC. Estimated USD retail value excludes unknown prices, prior ownership and issued keys.";
        }
    }
}
