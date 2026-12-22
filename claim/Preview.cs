using System;
using System.Drawing;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace RustyLoot {
    // No claim polling in this window. The storefront supplies its own media player.
    sealed class Preview : Form {
        readonly WebView2 web=new WebView2{Dock=DockStyle.Fill};
        readonly Label label=new Label{Dock=DockStyle.Top,Height=42,TextAlign=ContentAlignment.MiddleLeft};
        public Preview(Game offer){
            Text="RustyLoot  •  "+offer.title;ClientSize=new Size(960,660);
            StartPosition=FormStartPosition.CenterScreen;BackColor=Color.FromArgb(16,21,30);ForeColor=Color.White;
            Font=new Font("Segoe UI",10);label.Text="   Opening "+offer.platform+"…";
            Controls.Add(web);Controls.Add(label);
            Shown+=async(s,e)=>{
                try{
                    var env=await CoreWebView2Environment.CreateAsync(null,Program.Profile);
                    await web.EnsureCoreWebView2Async(env);
                    var core=web.CoreWebView2;
                    var origin=new Uri(offer.url).Host;
                    core.Settings.IsWebMessageEnabled=false;core.Settings.AreHostObjectsAllowed=false;
                    core.PermissionRequested+=(sender,a)=>a.State=CoreWebView2PermissionState.Deny;
                    core.DownloadStarting+=(sender,a)=>a.Cancel=true;
                    core.NewWindowRequested+=(sender,a)=>a.Handled=true;
                    core.NavigationStarting+=(sender,a)=>{a.Cancel=!Program.Https(a.Uri)||new Uri(a.Uri).Host!=origin;};
                    core.NavigationCompleted+=async(sender,a)=>{
                        try{
                            if(!a.IsSuccess){label.Text="   The store preview is unavailable.";return;}
                            label.Text="   "+origin+"  •  Choose a trailer in the store gallery if available.";
                            await core.ExecuteScriptAsync(@"(()=>{
                              const show=()=>{const v=document.querySelector('main video,.highlight_player_item video,video');
                                if(!v||!v.getClientRects().length)return false;
                                v.scrollIntoView({block:'center'});v.muted=true;v.controls=true;
                                v.play().catch(()=>{});return true;};
                              if(!show())setTimeout(show,1800);
                            })()");
                        }catch(Exception){}
                    };
                    core.Navigate(offer.url);
                }catch(Exception){label.Text="   WebView2 could not load the preview.";}
            };
        }
    }
}
