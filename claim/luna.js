// Runs only on the Amazon claims page. Keep the site's anti-forgery header in
// this page. Only normalised offers and a coarse account status leave the page.
(() => {
  if (location.origin !== 'https://luna.amazon.com' || !location.pathname.startsWith('/claims/')) return null;
  const key='__rustyLootCatalogV1';
  if (window[key]) return window[key].state;
  const progress=window[key]={state:null};
  const finish=(status,games=[])=>{progress.state={status,games};};
  async function load(){
    const token=document.querySelector('input[name="csrf-key"]')?.value;
    if(!token) throw Error();
    const query='query LootOffers { currentUser { isAmazonPrime isSignedIn isTwitchPrime } catalog: items(pageSize: 500, collectionType: FREE_GAMES) { items { id isFGWP isDirectEntitlement offers { endTime offerSelfConnection { eligibility { canClaim isClaimed offerState } } } assets { cardMedia { defaultMedia { src1x } } externalClaimLink title } } } }';
    const response=await fetch('/graphql',{method:'POST',redirect:'error',credentials:'same-origin',
      headers:{'content-type':'application/json','client-id':'CarboniteApp','prime-gaming-language':'en-US','csrf-token':token},
      body:JSON.stringify({query,operationName:'LootOffers'}),signal:AbortSignal.timeout(14000)});
    if(!response.ok) throw Error();
    const {data}=await response.json();
    const user=data?.currentUser;
    if(user?.isSignedIn===false)return finish('signed-out');
    if(user?.isSignedIn!==true || !Array.isArray(data.catalog?.items))throw Error();
    if(user.isAmazonPrime!==true && user.isTwitchPrime!==true)return finish('no-prime');
    const games=[];
    let known=0;
    for(const item of data.catalog.items){
      const title=item?.assets?.title?.trim();
      if(!title || title.length>250 || !/^[\w-]{1,160}$/.test(item.id||''))continue;
      const live=(item.offers||[]).filter(x=>x?.offerSelfConnection?.eligibility?.offerState==='LIVE');
      if(live.some(x=>typeof x.offerSelfConnection.eligibility.isClaimed==='boolean'))known++;
      const offer=live.find(x=>x.offerSelfConnection.eligibility.isClaimed===false && x.offerSelfConnection.eligibility.canClaim===true);
      if(!offer || live.some(x=>x.offerSelfConnection.eligibility.isClaimed===true))continue;
      const end=Date.parse(offer.endTime);
      if(Number.isFinite(end)&&end<=Date.now())continue;
      let url=location.origin+'/claims/home';
      if(item.assets.externalClaimLink){
        let link;
        try{link=new URL(item.assets.externalClaimLink,location.origin)}catch{continue}
        if(!['https://gaming.amazon.com','https://luna.amazon.com'].includes(link.origin))continue;
        const path=link.pathname.replace(/^\/claims\//,'/').replace(/\/$/,'');
        if(!/^\/[a-z0-9_-]+-(gog|epic|aga|legacy|microsoft)\/dp\/[a-z0-9_-]+$/i.test(path))continue;
        url=location.origin+'/claims'+path;
      }else if(!item.isFGWP && !item.isDirectEntitlement)continue;
      const image=item.assets.cardMedia?.defaultMedia?.src1x||'';
      games.push({id:'prime:'+item.id,title,platform:'Prime Gaming',url,worth:'',starts:'',
        ends:Number.isFinite(end)?new Date(end).toISOString():'',upcoming:false,membership:true,
        image:/^https:\/\/[\w.-]+\.(media-amazon|ssl-images-amazon)\.com\//i.test(image)?image:'',owned:false});
    }
    if(!known && data.catalog.items.length)throw Error();
    finish('ok',games.slice(0,200));
  }
  load().catch(()=>finish('error'));
  return null;
})()
