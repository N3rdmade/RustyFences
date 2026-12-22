using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Forms;

namespace RustyLoot {
    public sealed class PendingCode {
        public string Store {get;set;}
        public string Title {get;set;}
        public string Code {get;set;}
        public string OfferId {get;set;}
        public bool Redeemed {get;set;}
        public override string ToString() { return Store+"   •   "+Title+(Redeemed?"   •   Redeemed":""); }
    }

    // No keys in the request, URL, logs, history, or roaming settings.
    sealed class Codes : Form {
        static readonly Dictionary<string,string> Sites=new Dictionary<string,string>{
            {"Steam","https://store.steampowered.com/account/registerkey"},
            {"GOG","https://www.gog.com/en/redeem"},
            {"Microsoft","https://redeem.microsoft.com/"},
            {"Epic","https://store.epicgames.com/en-US/redeem"},
            {"Legacy Games","https://legacygames.com/"},
            {"IndieGala","https://www.indiegala.com/"}
        };
        static readonly string path=Path.Combine(Path.GetDirectoryName(Program.Profile),"pending-codes.dat");
        readonly ListBox list=new ListBox{Dock=DockStyle.Fill,IntegralHeight=false};
        readonly TextBox title=new TextBox{Width=180,MaxLength=180};
        readonly TextBox key=new TextBox{Width=200,MaxLength=200,UseSystemPasswordChar=true};
        readonly ComboBox store=new ComboBox{Width=135,DropDownStyle=ComboBoxStyle.DropDownList};
        readonly Label status=new Label{Dock=DockStyle.Bottom,Height=38};
        PendingCode Selected {get{return list.SelectedItem as PendingCode;}}
        public Codes(){
            Text="RustyLoot • Manual codes";StartPosition=FormStartPosition.CenterScreen;
            Font=new Font("Segoe UI",10);ClientSize=new Size(720,390);MinimumSize=new Size(720,360);
            BackColor=Color.FromArgb(29,31,36);ForeColor=Color.White;Padding=new Padding(15);
            list.BackColor=Color.FromArgb(42,45,52);list.ForeColor=Color.White;list.BorderStyle=BorderStyle.FixedSingle;
            store.Items.AddRange(Sites.Keys.ToArray());store.SelectedIndex=0;
            var inputs=new FlowLayoutPanel{Dock=DockStyle.Top,Height=50};
            inputs.Controls.AddRange(new Control[]{store,title,key,ButtonFor("Save code",Add)});
            var intro=new Label{Dock=DockStyle.Top,Height=38,Text="Choose a store, enter the game title and paste its code. Saved codes are encrypted for this Windows user."};
            var actions=new FlowLayoutPanel{Dock=DockStyle.Bottom,Height=52,Padding=new Padding(0,6,0,0)};
            actions.Controls.AddRange(new Control[]{
                ButtonFor("Copy code",CopyCode),ButtonFor("Open store",OpenStore),
                ButtonFor("Remove…",Remove),ButtonFor("Close",Close)});
            Controls.Add(list);Controls.Add(inputs);Controls.Add(intro);Controls.Add(actions);Controls.Add(status);
            status.Text="Select a saved code to copy it. Removing a code also removes its copy from Claimed Keys.";
            try {
                if(File.Exists(path)){
                    var entries=ReadVault();
                    WriteIndex(entries);
                    foreach(var item in entries)list.Items.Add(item);
                }
            }catch{
                inputs.Enabled=false;actions.Enabled=false;
                status.Text="Unable to unlock saved codes. Open this window with the original Windows account.";
            }
        }
        Button ButtonFor(string label,Action action){
            var b=new Button{Text=label,AutoSize=true,FlatStyle=FlatStyle.Flat,BackColor=Color.FromArgb(54,62,70),ForeColor=Color.White};
            b.Click+=(s,e)=>action();return b;
        }
        static List<PendingCode> ReadVault(){
            if(!File.Exists(path))return new List<PendingCode>();
            var bytes=ProtectedData.Unprotect(File.ReadAllBytes(path),null,DataProtectionScope.CurrentUser);
            try{return Program.Json.Deserialize<List<PendingCode>>(Encoding.UTF8.GetString(bytes));}
            finally{Array.Clear(bytes,0,bytes.Length);}
        }
        static void WriteIndex(List<PendingCode> entries){
            // Never serialize the code or use a fragment of it as an identifier.
            Automation.Write("pending-index.json",entries.Select(x=>new{
                store=x.Store,title=x.Title,offerId=x.OfferId,redeemed=x.Redeemed
            }).ToArray());
        }
        internal static void RefreshIndex(){
            try{WriteIndex(ReadVault());}catch{/* Retain the old index if this Windows account cannot open the vault. */}
        }
        internal static PendingCode Match(IEnumerable<PendingCode> entries,Entry row){
            if(row==null || !row.saved || String.IsNullOrEmpty(row.store) || String.IsNullOrEmpty(row.title))return null;
            var matches=entries.Where(x=>x.Store==row.store && (!String.IsNullOrEmpty(x.OfferId)
                ?x.OfferId==row.offerId:x.Title==row.title)).Take(2).ToArray();
            return matches.Length==1?matches[0]:null;
        }
        internal static string CopyFor(Entry row){
            PendingCode match;
            try{match=Match(ReadVault(),row);}catch{return "Could not open the encrypted vault for this Windows account.";}
            if(match==null || String.IsNullOrWhiteSpace(match.Code))
                return "No unique saved code matches this game. Check Manage codes.";
            try{Clipboard.SetText(match.Code);return "Copied the "+match.Store+" code for "+match.Title+". Clipboard history may retain a copy.";}
            catch{return "Clipboard unavailable. Try copying again.";}
        }
        internal static bool UpdateVault(PendingCode item,bool redeemed){
            try{
                var entries=ReadVault();
                var old=entries.FirstOrDefault(x=>x.Store==item.Store && x.Code==item.Code);
                if(old==null){
                    if(redeemed)return false;
                    entries.Add(item);
                }else{
                    if(String.IsNullOrEmpty(old.OfferId))old.OfferId=item.OfferId;
                    if(redeemed)old.Redeemed=true;
                }
                return WriteEntries(entries);
            }catch{return false;}
        }
        bool SaveEntries(List<PendingCode> entries){
            if(WriteEntries(entries))return true;
            status.Text="Unable to save changes. Your existing codes are unchanged.";return false;
        }
        static bool WriteEntries(List<PendingCode> entries){
            string tmp=path+".tmp";
            try{
                Directory.CreateDirectory(Path.GetDirectoryName(path));
                var data=Encoding.UTF8.GetBytes(Program.Json.Serialize(entries));
                try{File.WriteAllBytes(tmp,ProtectedData.Protect(data,null,DataProtectionScope.CurrentUser));}
                finally{Array.Clear(data,0,data.Length);}
                if(File.Exists(path))File.Replace(tmp,path,null);else File.Move(tmp,path);
                try{WriteIndex(entries);}catch{}
                return true;
            }catch{return false;}
            finally{try{File.Delete(tmp);}catch{}}
        }
        void Add(){
            var item=new PendingCode{Store=(string)store.SelectedItem,Title=title.Text.Trim(),Code=key.Text.Trim()};
            if(item.Title.Length==0 || item.Code.Length==0){status.Text="Enter both the game title and its code.";return;}
            var entries=list.Items.Cast<PendingCode>().ToList();
            if(entries.Any(x=>x.Code==item.Code)){status.Text="That code is already saved.";return;}
            entries.Add(item);
            if(!SaveEntries(entries))return;
            list.SelectedIndex=list.Items.Add(item);key.Clear();title.Clear();status.Text="Code saved. Store redemption is still required.";
        }
        void CopyCode(){
            if(Selected==null){status.Text="Select a saved code first.";return;}
            try{Clipboard.SetText(Selected.Code);status.Text="Copied to the Windows clipboard. Clipboard history or sync may retain a copy.";}
            catch{status.Text="Could not access the clipboard. Try again.";}
        }
        void OpenStore(){
            string site=Selected==null?(string)store.SelectedItem:Selected.Store;
            using(var f=new ClaimForm(new ClaimRequest{games=new Game[0],login=site+" codes"}))f.ShowDialog(this);
        }
        internal static void RegisterStores(){
            foreach(var pair in Sites)Program.Homes[pair.Key+" codes"]=pair.Value;
        }
        void Remove(){
            if(Selected==null)return;
            if(MessageBox.Show(this,"Remove this saved code? This cannot be undone.","RustyLoot",MessageBoxButtons.YesNo,
                MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            var entries=list.Items.Cast<PendingCode>().ToList();int i=list.SelectedIndex;entries.RemoveAt(i);
            if(SaveEntries(entries)){list.Items.RemoveAt(i);status.Text="Removed from saved codes.";}
        }
    }
}
