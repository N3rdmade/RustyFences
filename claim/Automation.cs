using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace RustyLoot {
    public sealed class PrimeBatch {
        public string status {get;set;}
        public Game[] games {get;set;}
        public long @checked {get;set;}
    }
    static class Automation {
        internal static void Write(string name,object value){
            string path=Path.Combine(Program.Data,name),tmp=path+".tmp";
            File.WriteAllText(tmp,Program.Json.Serialize(value));
            if(File.Exists(path))File.Replace(tmp,path,null);else File.Move(tmp,path);
        }
        internal static bool Prepare(ClaimRequest req){
            if(!req.quiet || req.sync)return true;
            string file=Path.Combine(Program.Data,"automation.json");
            var past=File.Exists(file)?Program.Json.Deserialize<List<string>>(File.ReadAllText(file)):new List<string>();
            var seen=new HashSet<string>(past);
            var claims=new List<Game>();var fresh=new List<string>();
            foreach(var g in req.games){
                string key=g.id+"|"+g.ends;
                if(req.notify && seen.Add("notice:"+key)){fresh.Add(g.title);past.Add("notice:"+key);}
                if(req.automatic && !g.review && seen.Add("try:"+key)){claims.Add(g);past.Add("try:"+key);}
            }
            if(fresh.Count==0 && claims.Count==0)return false;
            Write("automation.json",past.Skip(Math.Max(0,past.Count-4000)).ToArray());
            if(fresh.Count>0){
                try{
                    using(var icon=new NotifyIcon{Icon=SystemIcons.Information,Text="RustyLoot",Visible=true}){
                        string names=String.Join(", ",fresh.Take(3));
                        if(names.Length>170)names=names.Substring(0,167)+"…";
                        icon.ShowBalloonTip(4500,"RustyLoot • "+fresh.Count+" new offer"+(fresh.Count==1?"":"s"),
                            names+(fresh.Count>3?" and more":""),ToolTipIcon.Info);
                        using(var timer=new Timer{Interval=5000}){
                            var loop=new ApplicationContext();timer.Tick+=(s,e)=>loop.ExitThread();
                            timer.Start();Application.Run(loop);loop.Dispose();
                        }
                    }
                }catch{/* Notifications are optional on desktops without Explorer. */}
            }
            req.games=claims.ToArray();
            return req.games.Length!=0;
        }
    }

    sealed partial class ClaimForm {
        protected override bool ShowWithoutActivation {get{return request!=null && request.quiet;}}
        string syncResult;
        int navigation;
        DateTime syncDeadline=DateTime.UtcNow.AddSeconds(30);
        DateTime initDeadline=DateTime.UtcNow.AddSeconds(35);
        PendingCode pending;
        string site;
        bool sent,confirmedKey;
        static string Resource(string name){
            using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("RustyLoot."+name))
            using(var reader=new StreamReader(stream))return reader.ReadToEnd();
        }
        static readonly string CatalogScript=Resource("luna.js");
        static readonly string RedemptionScript=Resource("redeem.js");
        void FinishSync(string result,Game[] games){
            if(IsDisposed)return;
            syncResult=result;
            try {
                bool success=result=="ok" || result=="cards";
                var batch=new PrimeBatch{status=result,@checked=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),games=games};
                if(!success && result!="signed-out" && result!="no-prime"){
                    // Preserve a recent successful list, never refresh the timestamp on failure.
                    var path=Path.Combine(Program.Data,"prime.json");
                    try{
                        var prior=Program.Json.Deserialize<PrimeBatch>(File.ReadAllText(path));
                        if(prior!=null && prior.games!=null && prior.games.Length>0){
                            batch.games=prior.games;batch.@checked=prior.@checked;
                        }
                    }catch{}
                }
                Automation.Write("prime.json",batch);
                status.Text=success?(result=="cards"?"Luna page":"Prime catalog")+" • "+games.Length+" available. You can close this window.":
                    result=="signed-out"?"Sign in to Amazon, then click Sync now.":
                    result=="no-prime"?"Prime membership is required.":"Prime sync ("+result+"). Wait for game cards to appear, then click Sync now.";
            }catch{status.Text="Could not save the Prime catalog.";}
            if(request.quiet)Close();
        }
        async Task Sync(){
            if(busy || IsDisposed)return;
            if(request.quiet && DateTime.UtcNow>=syncDeadline){FinishSync("timeout",new Game[0]);return;}
            if(syncResult!=null || loading || web.CoreWebView2==null)return;
            Uri uri;
            if(!Uri.TryCreate(web.CoreWebView2.Source,UriKind.Absolute,out uri) || !Program.Luna(uri) ||
                !(uri.AbsolutePath=="/claims" || uri.AbsolutePath.StartsWith("/claims/"))) {
                if(request.quiet && uri!=null && uri.AbsolutePath.Contains("signin"))
                    FinishSync("signed-out",new Game[0]);
                return;
            }
            busy=true;
            int current=navigation;
            try{
                var raw=await web.CoreWebView2.ExecuteScriptAsync(CatalogScript);
                if(IsDisposed || current!=navigation || loading || raw=="null")return;
                var batch=Program.Json.Deserialize<PrimeBatch>(raw);
                if(batch==null || batch.games==null)return;
                var offers=batch.games.Where(g=>Program.Valid(g) && g.platform=="Prime Gaming").Take(200).ToArray();
                var code=batch.status??"response";
                if(!Regex.IsMatch(code,@"^(ok|cards|signed-out|no-prime|network|page|response|eligibility|links|http-[0-9]{3})$"))
                    code="response";
                if(batch.games.Length>0 && offers.Length==0)code="links";
                FinishSync(code,offers);
            }catch{if(!IsDisposed && current==navigation)FinishSync("decode",new Game[0]);}finally{busy=false;}
        }
        async Task CaptureKey(string key,int current){
            var url=new Uri(game.url);
            string store=url.AbsolutePath.Contains("-gog/dp/")?"GOG":url.AbsolutePath.Contains("-microsoft/dp/")?"Microsoft":
                url.AbsolutePath.Contains("-legacy/dp/")?"Legacy Games":null;
            if(store==null || !Regex.IsMatch(key,@"^[A-Z0-9-]{12,32}$"))return;
            var saved=new PendingCode{Title=game.title,Store=store,Code=key,OfferId=game.id};
            if(!Codes.UpdateVault(saved,false)){
                status.Text="Could not save the key. Copy it directly from the store before continuing.";
                if(request.quiet)Fail();return;
            }
            pending=saved;
            if(!request.redeem){Record(false,true);return;}
            site=Program.Homes[store+" codes"];
            if(store=="Legacy Games"){
                string link=await web.CoreWebView2.ExecuteScriptAsync(
                    "location.origin==='https://luna.amazon.com' ? [...document.links].map(a=>a.href).find(h=>/^https:\\/\\/legacygames[.]com\\/[a-z0-9-]+\\/?$/i.test(h))||'' : ''");
                if(IsDisposed||index!=current)return;
                var target=Program.Json.Deserialize<string>(link);
                if(String.IsNullOrEmpty(target)||!Regex.IsMatch(target,@"^https://legacygames\.com/[a-zA-Z0-9-]+/?$")){Record(false,true);return;}
                site=target;
            }
            status.Text="Key saved. Checking redemption on "+store+"…";
            deadline=DateTime.UtcNow.AddSeconds(request.quiet?25:100);
            retryAt=DateTime.MaxValue;
            Navigate();
        }
        async Task Redeem(int current,Uri uri){
            if(pending==null || uri.Scheme!="https" || !uri.IsDefaultPort || uri.UserInfo!="")return;
            bool allowed=pending.Store=="GOG" && uri.Host=="www.gog.com" && Regex.IsMatch(uri.AbsolutePath,@"^/(?:[a-z]{2}/)?redeem(/|$)") ||
                pending.Store=="Microsoft" && uri.Host=="account.microsoft.com" && uri.AbsolutePath.StartsWith("/billing/redeem",StringComparison.OrdinalIgnoreCase) ||
                pending.Store=="Legacy Games" && uri.AbsoluteUri.TrimEnd('/')==site.TrimEnd('/');
            if(!allowed)return;
            var args=new{store=pending.Store,key=pending.Code,title=pending.Title,sent,confirmed=confirmedKey};
            string raw=await web.CoreWebView2.ExecuteScriptAsync(RedemptionScript.Replace("/*KEY_REQUEST*/",Program.Json.Serialize(args)));
            if(IsDisposed||index!=current||pending==null)return;
            switch(Program.Json.Deserialize<string>(raw)){
                case "sent":sent=true;break;
                case "confirmed":confirmedKey=true;break;
                case "done":
                    var saved=pending;
                    if(Record(true))Codes.UpdateVault(saved,true);
                    break;
            }
        }
    }
}
