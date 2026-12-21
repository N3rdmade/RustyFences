using System;
using System.Drawing;
using System.IO;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace RustyLoot {
    sealed partial class ClaimForm {
        readonly ProgressBar progress=new ProgressBar{Dock=DockStyle.Fill,Height=7,Margin=new Padding(0,4,0,0)};
        readonly Label queue=new Label{Dock=DockStyle.Fill,ForeColor=Color.FromArgb(145,218,208),AutoEllipsis=true};
        int claimed,owned,skipped,keys,recorded;
        bool observeOnly;
        DateTime nextSession;
        void UpdateQueue(bool complete=false){
            if(request.games.Length==0)return;
            progress.Value=complete?request.games.Length:index;
            queue.Text=$"{progress.Value}/{request.games.Length} done   •   {claimed} claimed   •   {owned} already owned   •   {keys} keys   •   {recorded} recorded   •   {skipped} skipped / failed";
        }
        string lastStatus;
        void RememberSession(string platform,string state){
            if(lastStatus==platform+state || !Program.Homes.ContainsKey(platform) || platform.EndsWith(" codes"))return;
            try{
                Automation.Write("session-"+platform+".json", new {state,at=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
                lastStatus=platform+state;
            }catch(IOException){}catch(UnauthorizedAccessException){}
        }
        // Inspect only visible sign-in/sign-out controls. Never persist account details.
        async Task CheckSession(){
            if(loading||busy||web.CoreWebView2==null||DateTime.UtcNow<nextSession||pending!=null)return;
            var name=game?.platform??request.login;
            if(name==null||!Program.Homes.ContainsKey(name)||name.EndsWith(" codes"))return;
            Uri url;
            if(!Uri.TryCreate(web.CoreWebView2.Source,UriKind.Absolute,out url)||url.Host!=new Uri(Program.Homes[name]).Host)return;
            nextSession=DateTime.UtcNow.AddSeconds(4);
            int nav=navigation;
            busy=true;
            try{
                string result=await web.CoreWebView2.ExecuteScriptAsync(@"(()=>{
                    const area=document.querySelector('header,#global_header,nav,[role=banner]');
                    if(!area)return '';
                    const labels=[...area.querySelectorAll('a,button')].filter(e=>e.getClientRects().length)
                        .map(e=>(e.innerText||e.getAttribute('aria-label')||'').trim().toLowerCase());
                    if(labels.some(t=>/^(sign out|log out|logout|my account|account settings)$/.test(t)) ||
                       area.querySelector('#account_pulldown')?.getClientRects().length)return 'Signed in';
                    return labels.some(t=>/^(sign in|log in|login)$/.test(t))?'Sign in':'';
                })()");
                if(IsDisposed||nav!=navigation||loading)return;
                var value=Program.Json.Deserialize<string>(result);
                if(value=="Signed in"||value=="Sign in")RememberSession(name,value);
            }catch(Exception){}finally{busy=false;}
        }
    }
}
