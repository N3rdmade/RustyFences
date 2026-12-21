const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const read=file=>fs.readFileSync(__dirname+'/'+file,'utf8');
const site='https://luna.amazon.com', url=site+'/claims/example-gog/dp/ID';
const game={platform:'Prime Gaming',title:'Example',url};
const card=(state,claimed,allowed,external)=>({id:'ID',assets:{title:'Example',externalClaimLink:external},offers:[{
  endTime:'2099-10-02T00:00:00Z',offerSelfConnection:{eligibility:{offerState:state,isClaimed:claimed,canClaim:allowed}}}]});
async function catalog(user,opts={}){
  const items=opts.items||[card('LIVE',false,true,url),card('LIVE',true,true,url),card('LIVE',false,false,url),card('ENDED',false,true,url),card('LIVE',false,true,'https://other.org/new-epic/dp/Z')];
  let clock=0,posted=false;
  class Clock extends Date {static now(){return clock;}}
  const env=vm.createContext({URL,AbortSignal,Date:Clock,location:new URL(opts.home||site+'/claims/home'),window:{},
    document:{querySelector:q=>q.startsWith('input')?{value:'fixture'}:null,querySelectorAll:q=>q==='.item-card__action'?opts.cards||[]:q==='img[alt]'?opts.images||[]:[]},
    fetch:async (endpoint,request)=>{
      const body=JSON.parse(request.body);
      posted=endpoint==='/graphql' && body.operationName==='PrimeFreeGames' && body.variables.pageSize===999 &&
        body.query.includes('pageSize: $pageSize') && body.query.includes('offers { id endTime');
      return {ok:true,json:async()=>({data:{currentUser:user,games:{items}}})};
    }});
  const poll=()=>vm.runInContext(read('luna.js'),env);
  poll();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(posted,true);
  clock=1500;poll();clock=3200;const result=poll();clock=9500;
  return result||poll();
}
const element=innerText=>({innerText,textContent:innerText,disabled:false,getClientRects:()=>[1],getAttribute:()=>null});
let clicks=0;
function run(href,lines,button='Get game',params=game){
 const main={innerText:lines,querySelectorAll:()=>[]};
 const document={title:'Example',body:main,querySelectorAll:()=>[],querySelector:q=>q==='main'?main:q.includes('buy-box')?{...element(button),click:()=>clicks++}:null};
 return vm.runInNewContext(read('claim.js').replace('/*REQUEST*/',JSON.stringify(params)),{URL,location:new URL(href),document});
}
(async()=>{
 const ok=await catalog({isSignedIn:true,isAmazonPrime:true});assert.equal(ok.status,'ok');assert.equal(ok.games.length,1);
 assert.equal(ok.games[0].membership,true);assert.equal(ok.games[0].url,url);
 assert.equal((await catalog({isSignedIn:false})).status,'signed-out');
 assert.equal((await catalog({isSignedIn:true,isAmazonPrime:false,isTwitchPrime:false},{items:[]})).status,'no-prime');
 const account={isSignedIn:true,isAmazonPrime:true};
 const opaque={...card('LIVE',false,null,url),id:'amzn1.game:123.456'};
 const translated=await catalog(account,{home:'https://luna.amazon.ca/claims/home',items:[opaque]});
 assert.equal(translated.games.length,1);
 assert.equal(translated.games[0].id,'prime:amzn1.game:123.456');
 assert.equal((await catalog(account,{items:[card('LIVE',false,false,url)]})).games.length,0);
 assert.equal((await catalog(account,{items:[card('LIVE',true,false,url)]})).games.length,0);
 assert.equal((await catalog(account,{items:[]})).status,'eligibility');
 const fallbackCard={innerText:'Example + Get game',querySelectorAll:()=>[],querySelector:s=>
   s.startsWith('.item')?{textContent:'Example'}:s.startsWith('a[')?{getAttribute:()=>url}:null};
 assert.equal((await catalog(account,{items:[card('LIVE',true,false,url)],cards:[fallbackCard]})).games.length,0);
 const epic=(name,slug)=>({
   innerText:name+'\nClaim game',
   querySelectorAll:()=>[],
   querySelector:q=>q.startsWith('.item')?{textContent:name}:q.startsWith('a[')?{getAttribute:()=>'/claims/'+slug+'-epic/dp/'+slug+'.ID'}:
    q.startsWith('img')?{getAttribute:k=>k==='data-src'?'//cdn.example.cloudfront.net/'+slug+'.jpg':null}:null
 });
 const internal={...card('LIVE',false,true,null),isFGWP:true,id:'internal',assets:{title:'One',cardMedia:{defaultMedia:{src1x:'https://assets.twitchcdn.net/one.jpg'}}}};
 const linked={...card('LIVE',false,false,site+'/claims/two-epic/dp/two.ID'),id:'other'};
 const partial=await catalog(account,{items:[internal,linked],cards:[epic('Two','two'),epic('Three','three'),epic('Three','three')]});
 assert.equal(partial.games.length,3);
 assert.equal(partial.games[0].image,'https://assets.twitchcdn.net/one.jpg');
 assert.equal(partial.games[1].review,true);
 assert.equal(partial.games[1].image,'https://cdn.example.cloudfront.net/two.jpg');
 assert.equal(partial.games[2].url,site+'/claims/three-epic/dp/three.ID');
 const fromPage=await catalog(account,{items:[card('LIVE',false,true,url)],cards:[{...fallbackCard,
   querySelector:q=>q.startsWith('img')?{getAttribute:()=>null,currentSrc:'https://example.cloudfront.net/cover.png'}:fallbackCard.querySelector(q)}]});
 assert.equal(fromPage.games.length,1);assert.equal(fromPage.games[0].image,'https://example.cloudfront.net/cover.png');
 const sharper=await catalog(account,{items:[],cards:[{...fallbackCard,
   querySelector:q=>q.startsWith('img')?{getAttribute:k=>k==='srcset'?'https://example.cloudfront.net/full.jpg 640w, https://example.cloudfront.net/tiny.jpg 256w':null,currentSrc:'https://example.cloudfront.net/tiny.jpg'}:fallbackCard.querySelector(q)}]});
 assert.equal(sharper.games[0].image,'https://example.cloudfront.net/full.jpg');
 const outside={getAttribute:k=>k==='data-src'?'https://m.media-amazon.com/images/I/example.jpg':null,naturalWidth:640};
 const direct={...fallbackCard,innerText:'One + Claim game',
   closest:()=>({querySelectorAll:()=>[outside],querySelector:()=>null}),
   querySelector:q=>q.startsWith('.item')?{textContent:'One'}:q.startsWith('button')?{disabled:false}:null};
 const sibling=await catalog(account,{items:[internal],cards:[direct]});
 assert.equal(sibling.games.length,1);
 assert.equal(sibling.games[0].image,'https://m.media-amazon.com/images/I/example.jpg');
 assert.equal(sibling.games[0].image_fallback,'https://assets.twitchcdn.net/one.jpg');
 assert.equal(sharper.games[0].image_fallback,'https://example.cloudfront.net/tiny.jpg');
 const detached=await catalog(account,{items:[{...internal,assets:{title:'One'}}],images:[
   {getAttribute:k=>k==='alt'?'One':k==='src'?'https://assets.twitchcdn.net/direct.jpg':null}]});
 assert.equal(detached.games[0].image,'https://assets.twitchcdn.net/direct.jpg');
 const alias={...direct,querySelector:q=>q.startsWith('.item')?{textContent:'One™'}:
   q.startsWith('a[')?{getAttribute:()=>'/claims/one-aga/dp/different.ID'}:null};
 const dupe=await catalog(account,{items:[{...internal,assets:{title:'One'}}],cards:[alias]});
 assert.equal(dupe.games.length,1);
 assert.equal(dupe.games[0].id,'prime:internal');
 assert.equal(dupe.games[0].image,'https://m.media-amazon.com/images/I/example.jpg');
 const separate=await catalog(account,{items:[internal],cards:[epic('One','other')]});
 assert.equal(separate.games.length,2);
 const recovered=await catalog(account,{items:[],cards:[fallbackCard]});
 assert.equal(recovered.status,'cards');assert.equal(recovered.games[0].url,url);
 assert.equal((await catalog(account,{items:[],cards:[{...fallbackCard,innerText:'Try Prime to get game'}]})).status,'eligibility');
 assert.equal(run(url,'Example'),'started');
 assert.equal(run(url,'Example','Try Prime'),'waiting');
 assert.equal(run(url,'Other Game'),'waiting');
 assert.equal(run(url,'Example\nLink account'),'waiting');
 assert.equal(run(url,'Example','Get game',{...game,started:true}),'waiting');
 assert.equal(clicks,1);
 const value='ABCDEF1234567890';
 const issued='Example\nYour code\n'+value;
 assert.equal(run(url+'/details',issued),'key:'+value);
 assert.equal(run(url+'/details',issued+'\n1234ABCDEF567890','Copy code'),'waiting');
 assert.equal(run('https://other.org/claims/example-gog/dp/ID/details',issued),'waiting');
 assert.equal(run(url+'/details','Example\nCollected','Collected'),'waiting');
 const redeem=(href,sent)=>vm.runInNewContext(read('redeem.js').replace('/*KEY_REQUEST*/',JSON.stringify({store:'GOG',key:value,sent,title:'Example'})),
   {location:{href},URL,document:{body:{innerText:'Example'},querySelector:()=>element('Success'),querySelectorAll:()=>[]}});
 assert.equal(redeem('https://www.gog.com/en/redeem',false),'wait');
 assert.equal(redeem('https://www.gog.com/en/redeem',true),'done');
 assert.equal(redeem('https://other.org/en/redeem',true),'wait');
 console.log('Prime catalog, eligibility, target checks, key capture and redemption fixtures passed');
})().catch(e=>{console.error(e);process.exitCode=1});
