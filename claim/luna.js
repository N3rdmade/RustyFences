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
    state=window[slot]={path:href,started:Date.now(),result:null,blocked:new Set(),extra:new Map()};
    lookup().catch(()=>{state.result={status:'network',games:[]};});
    return null;
  }
  if(!state.result)return null;
  if(['no-prime','signed-out','http-403','http-429'].includes(state.result.status))return state.result;
  // A successful catalog may list only the direct entitlements. Reconcile
  // visible claim cards too, preserving the catalog's authoritative exclusions.
  const elapsed=Date.now()-state.started;
  if(elapsed<1200)return null;
  const cards=readPage();
  if(cards){
    const merged=new Map(state.result.games.map(g=>[identity(g),g]));
    for(const g of cards.games){
      const id=identity(g);
      if(state.blocked.has(id) || state.blocked.has('title:'+g.title.toLowerCase()))continue;
      const prior=merged.get(id);
      if(prior){
        if(g.image)prior.image=g.image;
      }else{
        const meta=state.extra.get(id);
        if(meta){g.id=meta.id;g.ends=meta.ends;g.image=g.image||meta.image;}
        g.review=!!meta?.review || !knownStore(g.url);
        merged.set(id,g);
      }
    }
    const games=[...merged.values()].slice(0,200);
    const fingerprint=games.map(g=>g.id+'|'+g.image).join(';');
    if(state.list!==fingerprint){state.list=fingerprint;state.since=Date.now();}
    if(elapsed>=3000 && Date.now()-state.since>=1200)return {status:'cards',games};
  }
  return elapsed>=6500 ? state.result : null;

  function identity(g){
    return g.url.endsWith('/home')?'direct:'+g.title.toLowerCase():g.url.split('/dp/').pop().toLowerCase();
  }
  function knownStore(url){
    return url.endsWith('/home') || /-(gog|epic|aga|legacy|microsoft)\/dp\//i.test(url);
  }
  function cover(value){
    if(typeof value!=='string'||!value.trim())return '';
    try{
      const u=new URL(value.trim().replace(/&amp;/g,'&'),location.origin);
      if(u.protocol!=='https:'||u.port||u.username||u.password||u.href.length>2048 ||
        !/(^|\.)(media-amazon\.com|ssl-images-amazon\.com|amazon\.com|amazon-luna\.com|cloudfront\.net|twitchcdn\.net|twitch\.tv|twitch\.com|amazonaws\.com|images-amazon\.com)$/i.test(u.hostname))return '';
      if(/placeholder|transparent\.gif|\/icon\/128\.png/i.test(u.pathname))return '';
      u.hash='';
      return u.href;
    }catch{return '';}
  }
  function cardImage(card){
    const imgs=[...(card.querySelectorAll('img')||[])];
    const single=card.querySelector('img.tw-image,img');
    if(!imgs.length && single)imgs.push(single);
    imgs.sort((a,b)=>(b.naturalWidth||0)-(a.naturalWidth||0));
    for(const img of imgs){
      // A small embedded sync window can select a blurry thumbnail.
      const variants=(img.getAttribute('srcset')||img.getAttribute('data-srcset')||'')
        .split(',').map(x=>x.trim().split(/\s+/)).filter(([url])=>url)
        .sort((a,b)=>(parseFloat(b[1])||1)-(parseFloat(a[1])||1));
      for(const src of [...variants.map(([url])=>url),img.getAttribute('data-src'),
        img.getAttribute('data-lazy'),img.currentSrc,img.src]){
        const path=cover(src);if(path)return path;
      }
    }
    const bg=card.querySelector('[style*="background-image"]')?.style?.backgroundImage;
    return cover(bg?.match(/url\(["']?([^"')]+)/)?.[1]);
  }
  function claimLink(value){
    if(!value)return null;
    try{
      const u=new URL(value,location.origin);
      if(u.username || u.password || !(region.test(u.origin)||u.origin==='https://gaming.amazon.com'))return null;
      const p=u.pathname.replace(/^\/claims\//,'/').replace(/\/details\/?$/,'').replace(/\/$/,'');
      return /^\/[a-z0-9_-]+\/dp\/[a-z0-9_.:-]+$/i.test(p)?base+p:null;
    }catch{return null;}
  }
  function make(title,url,id,image,end){
    if(!title || title.length>250 || !url || Number.isFinite(end)&&end<=Date.now())return null;
    const identity=typeof id==='string' && id.length<=250 && !/[\x00-\x1f]/.test(id) && id ||
      (url===base+'/home'?'amazon:'+title.toLowerCase():url.slice(base.length+1));
    return {id:'prime:'+identity,title,platform:'Prime Gaming',url,worth:'',starts:'',
      ends:Number.isFinite(end)?new Date(end).toISOString():'',upcoming:false,membership:true,owned:false,
      image:cover(image),review:!knownStore(url)};
  }
  function readPage(){
    if(!document.querySelectorAll)return null;
    if(document.querySelector('[data-a-target="try-prime-button"],[data-a-target="sign-in-button"],a[href*="/ap/signin"]'))return null;
    const cards=[...document.querySelectorAll('.item-card__action')];
    for(const link of document.querySelectorAll('a[href*="/dp/"]')){
      const card=link.closest?.('article,li,[data-a-target*="card" i],.item-card');
      if(card && !cards.some(v=>v===card || card.contains(v)))cards.push(card);
    }
    if(!cards.length)return null;
    const offers=new Map();
    let collected=0;
    for(const card of cards){
      const title=card.querySelector('.item-card-details__body__primary')?.textContent?.trim() ||
        card.querySelector('h2,h3,h4,[data-a-target*="title" i]')?.textContent?.trim();
      if(!title)continue;
      if([...card.querySelectorAll('p')].some(p=>/^(collected|claimed|already claimed)$/i.test(p.textContent.trim()))){collected++;continue;}
      const direct=card.querySelector('button[data-a-target="FGWPOffer"]');
      const link=card.querySelector('a[href*="/dp/"]');
      const url=claimLink(link?.getAttribute('href')) || (direct?base+'/home':null);
      if(!url || direct?.disabled || /\b(try prime|sign in|join prime|start trial|expired|coming soon)\b/i.test(card.innerText))continue;
      if(!/\b(get game|claim(?: game)?|collect|get code|claim now|claim offer)\b/i.test(card.innerText))continue;
      const game=make(title,url,null,cardImage(card),NaN);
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
      const link=item.assets.externalClaimLink;
      const url=link?claimLink(link):(item.isFGWP||item.isDirectEntitlement?base+'/home':null);
      const reject=()=>state.blocked.add(url?identity({url,title}):'title:'+title.toLowerCase());
      if(!live.length){
        if(item.offers.some(o=>['ENDED','EXPIRED'].includes(o?.offerSelfConnection?.eligibility?.offerState)))reject();
        continue;
      }
      if(live.some(x=>typeof x.offerSelfConnection.eligibility.isClaimed==='boolean'))known++;
      if(live.some(x=>x.offerSelfConnection.eligibility.isClaimed===true)){reject();continue;}
      const unclaimed=live.filter(x=>x.offerSelfConnection.eligibility.isClaimed===false);
      const offer=unclaimed.find(x=>x.offerSelfConnection.eligibility.canClaim!==false)||unclaimed[0];
      if(!offer)continue;
      const can=offer.offerSelfConnection.eligibility.canClaim;
      if(can===true)eligible=true;
      if(!url){unknown++;continue;}
      const game=make(title,url,item.id,item.assets.cardMedia?.defaultMedia?.src1x,Date.parse(offer.endTime));
      if(!game){reject();continue;}
      if(can===false){
        game.review=true;
        state.extra.set(identity(game),game);
        // A visible Claim Game button can still lead to an account-link step.
        continue;
      }
      offers.set(identity(game),game);
    }
    if(!eligible && user.isAmazonPrime===false && user.isTwitchPrime===false)return finish('no-prime');
    if(!known)return finish('eligibility');
    if(!offers.size && unknown)return finish('links');
    finish('ok',[...offers.values()].slice(0,200));
  }
})()
