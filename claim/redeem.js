// Only a Prime key already saved to the encrypted pending list. No automatic
// account linking, registration, terms acceptance or checkout.
(function(r){
  const url=new URL(location.href);
  const gog=r.store==='GOG' && url.origin==='https://www.gog.com' && /^\/(?:[a-z]{2}\/)?redeem(?:\/|$)/.test(url.pathname);
  const ms=r.store==='Microsoft' && url.origin==='https://account.microsoft.com' && /^\/billing\/redeem(?:\/|$)/i.test(url.pathname);
  const legacy=r.store==='Legacy Games' && url.origin==='https://legacygames.com' && /^\/[a-z0-9-]+\/?$/i.test(url.pathname);
  if(!(gog||ms||legacy))return 'wait';
  const visible=e=>e && e.getClientRects().length && !e.disabled && e.getAttribute('aria-disabled')!=='true';
  const clean=s=>(s||'').trim().replace(/\s+/g,' ').toLowerCase();
  const label=b=>clean(b.innerText || b.value);
  const text=clean(document.body.innerText);
  const success=document.querySelector('.success-message,[data-testid="redeem-success"]');
  if(r.sent && ((gog && visible(success)) || /successfully redeemed|has been added to your (?:library|account)|you now own/.test(text) && text.includes(clean(r.title))))return 'done';
  if(/payment method|place order|purchase now|confirm purchase|agree to (the|our)|start trial/.test(text) ||
    [...document.querySelectorAll('input[type=checkbox]:not(:checked),input[type=password]')].some(visible))return 'wait';
  const inputs=[...document.querySelectorAll('input[type=text],input:not([type]),textarea')].filter(e=>visible(e)&&!e.readOnly&&
     /code|redeem|key|XXXXX/i.test([e.name,e.id,e.placeholder,e.getAttribute('aria-label')].join(' ')));
  const buttons=[...document.querySelectorAll('button,input[type=submit],a[role=button]')].filter(visible);
  if(!r.sent && inputs.length===1){
    const field=inputs[0];
    if(field.value && field.value!==r.key)return 'wait';
    if(!field.value){
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field),'value').set.call(field,r.key);
      for(const type of ['input','change'])field.dispatchEvent(new Event(type,{bubbles:true}));
      return 'wait';
    }
    const submit=buttons.filter(b=>/^(continue|redeem|redeem code|next|redeem your code)$/.test(label(b)) && (!field.form||field.form.contains(b)));
    if(submit.length===1){submit[0].click();return 'sent';}
  }
  if(r.sent && !r.confirmed && text.includes(clean(r.title))){
    const finish=buttons.filter(b=>/^(confirm|redeem|redeem code|redeem game|add to library)$/.test(label(b)));
    if(finish.length===1){finish[0].click();return 'confirmed';}
  }
  return 'wait';
})(/*KEY_REQUEST*/)
