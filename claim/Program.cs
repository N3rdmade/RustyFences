using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace RustyLoot {
    public class Game {
        public string id {get;set;} public string title {get;set;} public string platform {get;set;}
        public string url {get;set;} public string worth {get;set;} public string starts {get;set;} public string ends {get;set;}
        public bool dlc {get;set;} public string image {get;set;} public string image_fallback {get;set;} public bool upcoming {get;set;} public bool membership {get;set;} public bool review {get;set;} public bool owned {get;set;}
    }
    public class ClaimRequest { public Game[] games {get;set;} public string login {get;set;}
        public Game preview {get;set;}
        public Entry[] entries {get;set;}
        public bool quiet {get;set;} public bool automatic {get;set;} public bool notify {get;set;}
        public bool redeem {get;set;} public bool sync {get;set;}
    }
    static class Program {
        internal static string Data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "RustyFences", "RustyLoot");
        internal static string Profile = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "RustyFences", "RustyLootProfile");
        internal static JavaScriptSerializer Json = new JavaScriptSerializer { MaxJsonLength = 2*1024*1024 };
        internal static Dictionary<string,string> Homes = new Dictionary<string,string> {
            {"Epic","https://store.epicgames.com/en-US/"}, {"Steam","https://store.steampowered.com/"}, {"GOG","https://www.gog.com/en/"},
            {"IndieGala","https://freebies.indiegala.com/"},{"Prime Gaming","https://luna.amazon.com/claims/home"} };
        internal static bool Luna(Uri u){
            return u!=null && u.Scheme=="https" && u.IsDefaultPort && u.UserInfo=="" &&
                System.Text.RegularExpressions.Regex.IsMatch(u.Host,@"^luna\.amazon\.(com|ca|co\.uk|de|fr|it|es|nl|com\.be|pl|se)$");
        }
        internal static bool Valid(Game g) {
            Uri u;
            if (g == null || g.upcoming || (g.membership != (g.platform=="Prime Gaming")) || g.owned || String.IsNullOrWhiteSpace(g.title) ||
                g.title.Length > 512 || String.IsNullOrEmpty(g.id) || !Uri.TryCreate(g.url,UriKind.Absolute,out u) ||
                u.Scheme != "https" || !u.IsDefaultPort || u.UserInfo.Length != 0) return false;
            if (!String.IsNullOrEmpty(g.ends)) {
                DateTimeOffset end;
                if (!DateTimeOffset.TryParse(g.ends,out end) || end <= DateTimeOffset.UtcNow) return false;
            }
            return (g.platform=="Prime Gaming" && g.id.StartsWith("prime:") && u.Host=="luna.amazon.com" &&
                    u.Query=="" && u.Fragment=="" && System.Text.RegularExpressions.Regex.IsMatch(u.AbsolutePath,@"^/claims/(home|[A-Za-z0-9_-]+/dp/[A-Za-z0-9_.:-]+)$")) ||
                   (g.platform == "Epic" && u.Host == "store.epicgames.com" &&
                    (u.AbsolutePath.StartsWith("/en-US/p/") || u.AbsolutePath.StartsWith("/en-US/bundle/") || u.AbsolutePath == "/en-US/free-games")) ||
                   (g.platform == "Steam" && u.Host == "store.steampowered.com" && System.Text.RegularExpressions.Regex.IsMatch(u.AbsolutePath, @"^/app/\d+/?$")) ||
                   (g.platform == "IndieGala" && u.Host=="freebies.indiegala.com" && u.Query=="" && u.Fragment=="" &&
                    System.Text.RegularExpressions.Regex.IsMatch(u.AbsolutePath, @"^/[A-Za-z0-9_-]{1,180}/?$") && g.id=="indiegala:"+u.AbsolutePath.Trim('/')) ||
                   (g.platform == "GOG" && u.Host == "www.gog.com" && u.AbsolutePath == "/en/");
        }
        internal static bool Https(string url) { Uri u; return Uri.TryCreate(url,UriKind.Absolute,out u) && u.Scheme=="https" && u.UserInfo.Length==0 && u.IsDefaultPort; }
        [STAThread] static void Main(string[] args) {
            Application.EnableVisualStyles(); Application.SetCompatibleTextRenderingDefault(false);
            bool silent=true;
            try {
                if (args.Length!=1) return;
                string path=Path.GetFullPath(args[0]), root=Path.GetFullPath(Path.Combine(Data,"requests"))+Path.DirectorySeparatorChar;
                if (!path.StartsWith(root,StringComparison.OrdinalIgnoreCase)|| Path.GetExtension(path)!=".json" || new FileInfo(path).Length>2*1024*1024) return;
                ClaimRequest req=Json.Deserialize<ClaimRequest>(File.ReadAllText(path)); File.Delete(path);
                if(req==null) return;
                silent=req.quiet;
                bool first;
                using(var mutex=new Mutex(true,@"Local\RustyLootClaimWindow",out first)){
                    if(!first){if(silent)return;MessageBox.Show("A RustyLoot claim window is already open.","RustyLoot");return;}
                    req.games=(req.games??new Game[0]).Where(Valid).GroupBy(g=>new {g.platform,g.id,g.url}).Select(group=>group.First()).ToArray();
                    Codes.RegisterStores();
                    if(!silent && req.login=="Preview" && req.preview!=null){
                        var g=req.preview;g.upcoming=false;g.ends=null;g.owned=false;
                        if(Valid(g))Application.Run(new Preview(g));
                        else MessageBox.Show("No supported store preview is available for this offer.","RustyLoot");
                        return;
                    }
                    if(!silent && (req.login=="Overview" || req.login=="Accounts" || req.login=="History" || req.login=="Keys")){
                        if(req.login=="Keys")Codes.RefreshIndex();
                        Application.Run(new Overview(req));return;
                    }
                    if(!Automation.Prepare(req))return;
                    if(req.games.Length==0 && req.login=="Codes"){Application.Run(new Codes());return;}
                    if(req.games.Length==0 && (req.login==null || !Homes.ContainsKey(req.login))) {
                        if(silent)return;
                        MessageBox.Show("This offer is no longer available. Refresh RustyLoot and try again.","RustyLoot");return;}
                    Application.Run(new ClaimForm(req));
                }
            } catch(Exception ex) { if(!silent)MessageBox.Show("Could not open RustyLoot: "+ex.Message,"RustyLoot"); }
        }
    }
    sealed partial class ClaimForm : Form {
        readonly ClaimRequest request; readonly WebView2 web=new WebView2();
        readonly Label heading=new Label(), status=new Label(), address=new Label();
        readonly Button next=new Button(), record=new Button(), external=new Button(), verify=new Button();
        readonly System.Windows.Forms.Timer timer=new System.Windows.Forms.Timer();
        readonly List<CoreWebView2Frame> frames=new List<CoreWebView2Frame>();
        bool allowFree=false, rechecked=false;
        DateTime deadline, retryAt;
        bool recording=false;
        readonly string script; int index=0; bool started=false,submitted=false,busy=false,loading=true;
        Game game {get {return index<request.games.Length?request.games[index]:null;}}
        ulong activeNavigation;
        string page {get {return site??(game!=null?game.url:Program.Homes[request.login]);}}
        public ClaimForm(ClaimRequest req) {
            request=req;
            if(req.quiet){Opacity=0;ShowInTaskbar=false;FormBorderStyle=FormBorderStyle.FixedToolWindow;}
            using(Stream st=Assembly.GetExecutingAssembly().GetManifestResourceStream("RustyLoot.claim.js"))
            using(var rd=new StreamReader(st))script=rd.ReadToEnd();
            Text="RustyLoot • Claim window"; Width=900; Height=760; MinimumSize=new Size(600,460);
            StartPosition=FormStartPosition.CenterScreen; BackColor=Color.FromArgb(16,20,29); ForeColor=Color.White;
            Font=new Font("Segoe UI",10);
            var top=new TableLayoutPanel {Dock=DockStyle.Top,Height=req.games.Length>0?151:110,ColumnCount=1,RowCount=5,Padding=new Padding(12)};
            heading.Dock=DockStyle.Fill; heading.Font=new Font("Segoe UI Semibold",14); heading.ForeColor=Color.FromArgb(119,227,171);
            status.Dock=DockStyle.Fill; status.ForeColor=Color.FromArgb(220,227,238); address.Dock=DockStyle.Fill;address.ForeColor=Color.FromArgb(160,178,205);
            top.Controls.Add(heading,0,0);top.Controls.Add(status,0,1);top.Controls.Add(address,0,2);
            if(req.games.Length>0){
                progress.Maximum=req.games.Length;
                top.Controls.Add(queue,0,3);top.Controls.Add(progress,0,4);
            }
            var bar=new FlowLayoutPanel {Dock=DockStyle.Bottom,Height=55,AutoSize=true,Padding=new Padding(8),BackColor=Color.FromArgb(28,35,48),WrapContents=true};
            SetupButton(record,"Record claimed",()=>Record(false)); SetupButton(next,game==null?"Close":"Skip",()=>Fail());
            SetupButton(verify,"Check ownership",()=>{observeOnly=true;Navigate();}); SetupButton(external,"Open normal browser",()=>OpenBrowser());
            foreach(var b in new[]{record,verify,external,next})bar.Controls.Add(b);
            record.Visible=verify.Visible=game!=null;
            if(req.login=="Prime Gaming"){
                var syncNow=new Button();
                SetupButton(syncNow,"Sync now",()=>{
                    if(web.CoreWebView2==null)return;
                    syncResult=null;
                    status.Text="Refreshing your Prime Gaming offers…";
                    if(web.CoreWebView2.Source==page)web.CoreWebView2.Reload();else Navigate();
                });
                bar.Controls.Add(syncNow);
                var codes=new Button();
                SetupButton(codes,"Manual codes",()=>{using(var f=new Codes())f.ShowDialog(this);});
                bar.Controls.Add(codes);
            }
            web.Dock=DockStyle.Fill; Controls.Add(web);Controls.Add(bar);Controls.Add(top);
            timer.Interval=500;timer.Tick+=async(s,e)=>await Poll();
            FormClosed+=(s,e)=>{timer.Stop();web.Dispose();};
            Shown+=async(s,e)=>{
                if(req.quiet){
                    var watchdog=new System.Windows.Forms.Timer{Interval=1000};
                    watchdog.Tick+=(o,t)=>{if(!IsDisposed && DateTime.UtcNow>initDeadline)Close();};
                    FormClosed+=(o,t)=>watchdog.Dispose();watchdog.Start();
                }
                await Init();
            }; RefreshHeading();
        }
        void SetupButton(Button b,string text,Action a){b.AutoSize=true;b.Height=30;b.Text=text;b.FlatStyle=FlatStyle.Flat;b.ForeColor=Color.White;
            b.BackColor=Color.FromArgb(45,57,72);b.Click+=(s,e)=>a();}
        void RefreshHeading(){
            verify.Visible=game!=null; UpdateQueue();
            if(game==null && (request.login=="Prime Gaming" || request.login.EndsWith(" codes"))){
                heading.Text=request.login;
                status.Text=request.login=="Prime Gaming"?"Sign into Amazon to sync eligible games to your fence. Close this window after sync.":"Sign in and redeem your code on the store page. Remove the saved code after confirmation.";
                return;
            }
            heading.Text=game!=null?game.title+"  ·  "+game.platform+"  ("+(index+1)+"/"+request.games.Length+")":"Manage "+request.login+" account";
            status.Text=game!=null && game.review?"Check eligibility and link the required account here. Record only after confirming ownership.":game!=null && game.membership?"Sign in or link your account if required. Prime keys are saved in Manual codes.":game!=null && game.platform=="Steam"?"Looking for a matching free license. If needed, select Add to Account. RustyLoot checks ownership.":
                game!=null && game.platform=="IndieGala"?"Checking IndieGala. If needed, claim manually and verify ownership before recording.":game!=null?"Sign in if needed. Automatic steps require a verified free offer.":"Sign in normally here, then close this window. Your browser profile is kept locally.";
        }
        async Task Init(){
            try{
                var env=await CoreWebView2Environment.CreateAsync(null,Program.Profile);
                await web.EnsureCoreWebView2Async(env);
                var core=web.CoreWebView2;
                core.Settings.AreDevToolsEnabled=false;core.Settings.IsWebMessageEnabled=false;core.Settings.AreHostObjectsAllowed=false;
                core.NavigationStarting+=(s,e)=>{if(!Program.Https(e.Uri)) e.Cancel=true; else {activeNavigation=e.NavigationId;loading=true;syncResult=null;navigation++; Uri u=new Uri(e.Uri);address.Text=u.GetLeftPart(UriPartial.Authority);}};
                core.NavigationCompleted+=(s,e)=>{if(e.NavigationId!=activeNavigation)return;loading=false; if(!e.IsSuccess)status.Text="Page did not load. Try the normal browser or check ownership again.";};
                core.NewWindowRequested+=(s,e)=>{e.Handled=true;if(Program.Https(e.Uri))core.Navigate(e.Uri);};
                core.PermissionRequested+=(s,e)=>e.State=CoreWebView2PermissionState.Deny;
                core.DownloadStarting+=(s,e)=>e.Cancel=true;
                core.FrameCreated+=(s,e)=>{
                    var frame=e.Frame;
                    frames.Add(frame);
                    frame.Destroyed+=(sender,args)=>frames.Remove(frame);
                };
                if(request.quiet)core.Settings.AreDefaultScriptDialogsEnabled=false;
                if(!request.quiet && request.games.Any(g=>g.platform=="Epic" && !g.review)){
                    allowFree=MessageBox.Show(this,"Automatically select Add to library for the following verified $0.00 Epic games?\n\n"+
                        String.Join("\n",request.games.Where(g=>g.platform=="Epic").Select(g=>g.title))+
                        "\n\nEpic says this certifies you are over 18, authorized to use the payment method and agree to the applicable End User License Agreement. Select No to review and click each one yourself.",
                        "RustyLoot • Epic free checkout",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.Yes;
                }
                ResetDeadline(); Navigate(); timer.Start();
            }catch(Exception){if(request.quiet){if(request.sync)FinishSync("error",new Game[0]);else Close();return;}status.Text="WebView2 could not start. Use Open normal browser, or install Microsoft Edge WebView2 Runtime."; address.Text="https://developer.microsoft.com/microsoft-edge/webview2/";}
        }
        void Navigate(){if(web.CoreWebView2!=null){loading=true;web.CoreWebView2.Navigate(page);}}
        void OpenBrowser(){
            try{Process.Start(new ProcessStartInfo(page){UseShellExecute=true});status.Text="Complete the claim in your browser. Return here and record it after confirming ownership.";}
            catch(Exception){status.Text="Could not open the system browser.";}
        }
        void ResetDeadline(){
            deadline=DateTime.UtcNow.AddSeconds(request.quiet?22:game!=null && game.platform=="Steam"?120:90);
            initDeadline=deadline.AddSeconds(55);
            retryAt=DateTime.MaxValue;
        }
        void Flag(bool failed){
            var path=Path.Combine(Program.Data,"failed.json");
            var ids=File.Exists(path)?Program.Json.Deserialize<List<string>>(File.ReadAllText(path)):new List<string>();
            ids.RemoveAll(id=>id==game.id);
            if(failed)ids.Add(game.id);
            File.WriteAllText(path,Program.Json.Serialize(ids));
        }
        void Fail(){
            if(game==null){Close();return;}
            if(pending!=null){Record(false,true);return;}
            try{Flag(true);}catch{if(!request.quiet)MessageBox.Show("Unable to save retry status. This offer will stay available.","RustyLoot");}
            skipped++;Advance();
        }
        async Task Poll(){
            if(IsDisposed||recording||busy)return;
            if(game==null){if(request.login=="Prime Gaming")await Sync();else await CheckSession();return;}

            if(!Program.Valid(game) || (request.quiet && DateTime.UtcNow>=deadline)){Fail();return;}
            if(!request.quiet && DateTime.UtcNow>=deadline){
                deadline=DateTime.MaxValue;
                status.Text="Waiting for you. Finish here to advance automatically, check ownership, or skip.";
            }
            if(!busy && !loading && DateTime.UtcNow>=retryAt){
                retryAt=DateTime.MaxValue;rechecked=true;Navigate();return;
            }
            if(!request.quiet){int old=index;await CheckSession();if(IsDisposed||recording||index!=old)return;}
            if(game==null||busy||loading||web.CoreWebView2==null||IsDisposed||!Program.Valid(game))return;
            Uri u; if(!Uri.TryCreate(web.CoreWebView2.Source,UriKind.Absolute,out u))return;
            if(pending!=null){
                busy=true;
                try{await Redeem(index,u);}catch{}finally{busy=false;}
                return;
            }
            if(request.quiet && (u.AbsolutePath.Contains("/login") || u.AbsolutePath.Contains("/signin"))){Fail();return;}
            if(
                !(Program.Luna(u)||u.Host=="freebies.indiegala.com"||u.Host=="store.epicgames.com"||u.Host=="www.epicgames.com"||u.Host=="payment-website-pci.ol.epicgames.com"||u.Host=="www.gog.com"||u.Host=="store.steampowered.com"))return;
            busy=true;int current=index,nav=navigation;
            try{
                string arg=Program.Json.Serialize(new{title=game.title,url=game.url,platform=game.platform,started,submitted,allowFree,review=game.review,observeOnly});
                string raw=await web.CoreWebView2.ExecuteScriptAsync(script.Replace("/*REQUEST*/",arg));
                if(IsDisposed||current!=index||recording||nav!=navigation||loading)return;
                string result=Program.Json.Deserialize<string>(raw);
                if(result!=null && result.StartsWith("key:") && game.membership && Program.Luna(u)){
                    await CaptureKey(result.Substring(4),current);return;
                }
                if(result=="waiting" && game.platform=="Epic" && u.Host=="store.epicgames.com" &&
                    u.AbsolutePath.TrimEnd('/')==new Uri(game.url).AbsolutePath.TrimEnd('/')){
                    foreach(var frame in frames.ToArray()){
                        if(current!=index || IsDisposed || loading)return;
                        try {
                            string response=await frame.ExecuteScriptAsync(script.Replace("/*REQUEST*/",arg));
                            if(current!=index||IsDisposed||recording||nav!=navigation||loading)return;
                            string state=Program.Json.Deserialize<string>(response);
                            if(state=="submitted"||state=="recheck"||state=="manual"){result=state;break;}
                        } catch(Exception){continue;}
                    }
                }
                if(result=="manual"){
                    started=true;observeOnly=true;retryAt=DateTime.MaxValue;rechecked=false;
                    status.Text="Manual action detected. Waiting for store confirmation…";return;
                }
                if(result=="recheck" && !rechecked){
                    rechecked=true;observeOnly=true;submitted=true;retryAt=DateTime.MaxValue;deadline=DateTime.UtcNow.AddSeconds(25);
                    status.Text="Checking your library before continuing…";
                    Navigate();return;
                }
                if(result=="started"){started=true;status.Text="Claim started. Complete any sign-in, verification or checkout required by the store.";}
                else if(result=="submitted"){submitted=true;deadline=DateTime.UtcNow.AddSeconds(45);retryAt=request.quiet?DateTime.UtcNow.AddSeconds(20):DateTime.MaxValue;status.Text="Zero-total offer submitted. Waiting for confirmed ownership.";}
                else if(result=="owned"){Record(true,false,!started && !submitted && !observeOnly);}
            }catch(Exception){}finally{busy=false;}
        }
        bool Record(bool confirmed,bool keyOnly=false,bool already=false){
            if(game==null)return false;
            recording=true;timer.Stop();
            if(!keyOnly && !confirmed && MessageBox.Show("Have you verified that this exact game is permanently in your library and was free?\n\nThis will be labelled Recorded, not automatically verified.","Record claim",MessageBoxButtons.YesNo,MessageBoxIcon.Question)!=DialogResult.Yes){recording=false;timer.Start();return false;}
            try{
                string dir=Path.Combine(Program.Data,"history");Directory.CreateDirectory(dir);
                string path=Path.Combine(dir,Guid.NewGuid().ToString("N")+".json");
                File.WriteAllText(path+".tmp",Program.Json.Serialize(new{offer=game,already_owned=already,code_saved=keyOnly,recorded_at=DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ"),confirmed}));
                File.Move(path+".tmp",path);
                try{Flag(false);}catch{}
                recording=false;timer.Start();
                if(keyOnly)keys++;else if(already)owned++;else if(confirmed)claimed++;else recorded++;
                if(confirmed || keyOnly)RememberSession(game.platform,"Verified");
                Advance();return true;
            }catch(Exception ex){
                recording=false;timer.Start();if(!request.quiet)MessageBox.Show("History write failed. The offer will remain available. "+ex.Message,"RustyLoot");
                pending=null;Fail();return false;
            }
        }
        void Advance(){
            if(game==null||index+1>=request.games.Length){
                timer.Stop();recording=true;UpdateQueue(true);
                if(!request.quiet && request.games.Length>1)MessageBox.Show(this,queue.Text,"RustyLoot • Queue complete",MessageBoxButtons.OK,MessageBoxIcon.Information);
                Close();return;
            }
            observeOnly=false;
            pending=null;sent=false;confirmedKey=false;site=null;index++;frames.Clear();started=false;submitted=false;rechecked=false;ResetDeadline();RefreshHeading();Navigate();
        }
    }
}

