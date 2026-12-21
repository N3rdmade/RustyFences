// Offline store fixtures. Run from the repository root with node tests/loot-claim.cjs.
const assert=require('node:assert/strict'),vm=require('node:vm');
const js=require('node:fs').readFileSync('claim/claim.js','utf8').replace('/*REQUEST*/','req');
function fixture(platform,url){
  const req={platform,url,title:"Sample Game"};
  const document={title:req.title,body:{innerText:''},querySelectorAll:()=>[],querySelector:()=>null,
    addEventListener(type,cb){this.click=cb;},removeEventListener(){}};
  const context=vm.createContext({req,URL,document,location:{href:url},window:{}});
  const run=()=>vm.runInContext(js,context);
  return {run,req,document,context};
}
const button=(text)=>({innerText:text,getClientRects:()=>[1],getAttribute:()=>null,closest:()=>null});
{
 const {run,req,document}=fixture("Epic","https://store.epicgames.com/en-US/p/sample");
 const cta=button("Get");document.querySelector=()=>({querySelector:()=>cta,querySelectorAll:()=>[]});
 assert.equal(run(),"waiting");
 document.click({isTrusted:true,target:{closest:()=>button("Add to library")}});
 assert.equal(run(),"manual");
 req.started=true;req.observeOnly=true;
 assert.equal(run(),"waiting");
 document.body.innerText='Thank you for your purchase';
 assert.equal(run(),"recheck");
 cta.innerText="In Library";cta.disabled=true;assert.equal(run(),"owned");
}
{
 const {run,req,document}=fixture("IndieGala","https://freebies.indiegala.com/sample/");
 document.querySelectorAll=()=>[button("Add to library")];req.review=true;
 assert.equal(run(),"waiting");
 document.body.innerText="Game successfully added to your library!";
 assert.equal(run(),"owned");
}
{
 const {run,req,document,context}=fixture("Steam","https://store.steampowered.com/app/120/");
 req.started=true;document.querySelectorAll=()=>[button("Sample Game is in your Steam library")];
 assert.equal(run(),"owned");
 context.location.href="https://store.steampowered.com/app/121/";assert.equal(run(),"waiting");
 context.location.href="https://store.steampowered.com/freelicense/addfreelicense/";
 document.body.innerText="Successfully added";assert.equal(run(),"recheck");
}
{
 const {run,req,document}=fixture("Prime Gaming","https://luna.amazon.com/claims/sample-aga/dp/123");
 req.review=true;document.body.innerText="Other Game\nCollected";assert.equal(run(),"waiting");
 document.body.innerText="Sample Game\nCollected";assert.equal(run(),"owned");
}
{
 const {run,document}=fixture("GOG","https://www.gog.com/en/");
 document.querySelectorAll=()=>[button("Sample Game already claimed")];assert.equal(run(),"owned");
}
console.log("All five store fixtures passed.");
