// Run in the first-party Luna page. Only normalized offers and status codes
// leave the WebView. The catalog and rendered cards are independent sources.
(() => {
  const region=/^https:\/\/luna\.amazon\.(?:com|ca|co\.uk|de|fr|it|es|nl|com\.be|pl|se)$/;
  if(!region.test(location.origin) || !/^\/claims(?:\/|$)/.test(location.pathname))return null;
  const slot='__rustyLootCatalogV2';
  const base='https://luna.amazon.com/claims';
  const href=location.pathname;
  let state=window[slot];
  if(!state || state.path!==href){
    state=window[slot]={path:href,started:Date.now(),result:null};
    lookup().catch(()=>{state.result={status:'network',games:[]};});
    return null;
  }
  if(!state.result)return null;
  if(['ok','no-prime','http-403','http-429'].includes(state.result.status))return state.result;
  const elapsed=Date.now()-state.started;
  // React may still be mounting the list when navigation completes.
  if(elapsed>=1200){
    const cards=readPage();
    if(cards && (cards.games.length || state.result.status!=='ok')){
      const fingerprint=cards.games.map(g=>g.id).join('|');
      if(state.list!==fingerprint){state.list=fingerprint;state.since=Date.now();}
      if(Date.now()-state.since>=1200)return cards;
    }
  }
  return elapsed>=8500 ? state.result : null;

  function claimLink(value){
    if(!value)return null;
    try{
      const u=new URL(value,location.origin);
      if(u.username || u.password || !(region.test(u.origin)||u.origin==='https://gaming.amazon.com'))return null;
      const p=u.pathname.replace(/^\/claims\//,'/').replace(/\/details\/?$/,'').replace(/\/$/,'');
      return /^\/[a-z0-9_-]+-(gog|epic|aga|legacy|microsoft)\/dp\/[a-z0-9_-]+$/i.test(p)?base+p:null;
    }catch{return null;}
  }
  function make(title,url,id,image,end){
    if(!title || title.length>250 || !url || Number.isFinite(end)&&end<=Date.now())return null;
    const identity=typeof id==='string' && id.length<=250 && !/[\x00-\x1f]/.test(id) && id ||
      (url===base+'/home'?'amazon:'+title.toLowerCase():url.slice(base.length+1));
    return {id:'prime:'+identity,title,platform:'Prime Gaming',url,worth:'',starts:'',
      ends:Number.isFinite(end)?new Date(end).toISOString():'',upcoming:false,membership:true,owned:false,
      image:/^https:\/\/[\w.-]+\.(media-amazon|ssl-images-amazon)\.com\//i.test(image||'')?image:''};
  }
  function readPage(){
    if(!document.querySelectorAll)return null;
    if(document.querySelector('[data-a-target="try-prime-button"],[data-a-target="sign-in-button"],a[href*="/ap/signin"]'))return null;
    const cards=[...document.querySelectorAll('.item-card__action')];
    if(!cards.length)return null;
    const offers=new Map();
    let collected=0;
    for(const card of cards){
      const title=card.querySelector('.item-card-details__body__primary')?.textContent?.trim();
      if(!title)continue;
      if([...card.querySelectorAll('p')].some(p=>/^(collected|claimed|already claimed)$/i.test(p.textContent.trim()))){collected++;continue;}
      const direct=card.querySelector('button[data-a-target="FGWPOffer"]');
      const link=card.querySelector('a[href*="/dp/"]');
      const url=direct?base+'/home':claimLink(link?.getAttribute('href'));
      if(!url || direct?.disabled || /\b(try prime|sign in|join prime|start trial|expired|coming soon)\b/i.test(card.innerText))continue;
      if(!/\b(get game|claim(?: game)?|collect|get code|claim now|claim offer)\b/i.test(card.innerText))continue;
      const img=card.querySelector('img.tw-image,img');
      const cover=img?.getAttribute('data-src')||img?.getAttribute('data-lazy')||img?.src;
      const game=make(title,url,null,cover,NaN);
      if(game)offers.set(game.id,game);
    }
    return offers.size || collected===cards.length ? {status:'cards',games:[...offers.values()].slice(0,200)} : null;
  }
  async function lookup(){
    const finish=(status,games=[])=>{state.result={status,games};};
    const selector='input[name="csrf-key"]';
    let token=document.querySelector(selector)?.value;
    if(!token){
      // Luna sometimes removes the input after rendering.
      const page=await fetch('/claims/home',{credentials:'same-origin',redirect:'error',signal:AbortSignal.timeout(6000)});
      if(page.ok)token=new DOMParser().parseFromString(await page.text(),'text/html').querySelector(selector)?.value;
    }
    if(!token)return finish('page');
    const query=`query PrimeFreeGames($pageSize: Int) {
      currentUser { isSignedIn isAmazonPrime isTwitchPrime }
      games: items(collectionType: FREE_GAMES, pageSize: $pageSize) {
        items {
          id isFGWP isDirectEntitlement
          assets { title externalClaimLink cardMedia { defaultMedia { src1x } } }
          offers { id endTime offerSelfConnection { eligibility { offerState isClaimed canClaim } } }
        }
      }
    }`;
    const response=await fetch('/graphql',{method:'POST',redirect:'error',credentials:'same-origin',
      headers:{'content-type':'application/json','client-id':'CarboniteApp','prime-gaming-language':'en-US','csrf-token':token},
      body:JSON.stringify({operationName:'PrimeFreeGames',variables:{pageSize:999},query}),signal:AbortSignal.timeout(14000)});
    if(!response.ok)return finish(response.status===401?'signed-out':'http-'+response.status);
    const {data}=await response.json();
    const user=data?.currentUser;
    if(user?.isSignedIn===false)return finish('signed-out');
    const items=data?.games?.items;
    if(user?.isSignedIn!==true || !Array.isArray(items))return finish('response');
    const offers=new Map();
    let known=0,unknown=0,eligible=false;
    for(const item of items){
      const title=typeof item?.assets?.title==='string'?item.assets.title.trim():'';
      if(!title || !Array.isArray(item.offers))continue;
      const live=item.offers.filter(o=>o?.offerSelfConnection?.eligibility?.offerState==='LIVE');
      if(!live.length)continue;
      if(live.some(x=>typeof x.offerSelfConnection.eligibility.isClaimed==='boolean'))known++;
      if(live.some(x=>x.offerSelfConnection.eligibility.isClaimed===true))continue;
      const offer=live.find(x=>x.offerSelfConnection.eligibility.isClaimed===false && x.offerSelfConnection.eligibility.canClaim!==false);
      if(!offer)continue;
      if(offer.offerSelfConnection.eligibility.canClaim===true)eligible=true;
      const link=item.assets.externalClaimLink;
      const url=link?claimLink(link):(item.isFGWP||item.isDirectEntitlement?base+'/home':null);
      if(!url){unknown++;continue;}
      const game=make(title,url,item.id,item.assets.cardMedia?.defaultMedia?.src1x,Date.parse(offer.endTime));
      if(game)offers.set(game.id,game);
    }
    if(!eligible && user.isAmazonPrime===false && user.isTwitchPrime===false)return finish('no-prime');
    if(!known)return finish('eligibility');
    if(!offers.size && unknown)return finish('links');
    finish('ok',[...offers.values()].slice(0,200));
  }
})()
