// Runs only inside the temporary, RustyLoot store window. No credentials,
// cookies, tokens or cross-origin data are read. No payments or consent dialogs
// are clicked. Exact product, title, free price and button must match.
(function (request) {
  const clean = s => (s || '').replace(/\s+/g, ' ').trim().toLowerCase();
  const norm = s => clean(s).replace(/[^\p{L}\p{N}]/gu, '');
  const expected = norm(request.title.replace(/^DLC · /,""));
  const target = new URL(request.url);
  const current = new URL(location.href);
  const visible = e => e && e.getClientRects().length > 0 && !e.disabled && e.getAttribute('aria-disabled') !== 'true';
  const buttonLabel = b => clean(b.innerText || b.getAttribute('aria-label') || b.textContent);
  const sameProduct = current.host === target.host &&
    current.pathname.replace(/^\/[a-z]{2}(?:-[a-z]{2})?\//i, '/').replace(/\/$/, '') ===
    target.pathname.replace(/^\/[a-z]{2}(?:-[a-z]{2})?\//i, '/').replace(/\/$/, '');
  const titleMatches = d => expected.length > 2 &&
    (norm(d.title).includes(expected) || Array.from(d.querySelectorAll('h1,h2')).some(x => norm(x.innerText).includes(expected)));
  // Observe only a trusted user action on the matching offer. A click is
  // progress, never evidence of ownership. Do not read fields or form data.
  const manual = request.review || request.observeOnly;
  const canStart = !manual && !request.started && !request.submitted;
  const checkoutPage = request.platform==='Epic' &&
    ['store.epicgames.com','www.epicgames.com','payment-website-pci.ol.epicgames.com'].includes(current.host) &&
    /^\/(?:[a-z]{2}(?:-[a-z]{2})?\/)?(?:checkout|purchase)(?:\/|$)/i.test(current.pathname);
  const steamApp = u=>u.pathname.match(/^\/app\/(\d+)(?:\/|$)/)?.[1];
  const steamPage = request.platform==='Steam' && current.origin===target.origin && steamApp(target) && steamApp(target)===steamApp(current);
  const primePage = request.platform==='Prime Gaming' && current.origin===target.origin &&
    (current.pathname===target.pathname || current.pathname===target.pathname+'/details');
  if (expected && (sameProduct || steamPage || primePage || checkoutPage)) {
    const key='__rustyLootAction';
    if(window[key]?.product!==request.url+'|'+expected){
      if(window[key]?.onClick) document.removeEventListener('click',window[key].onClick,true);
      const watch={product:request.url+'|'+expected, clicked:false};
      watch.onClick=e=>{
        if(!e.isTrusted)return;
        const b=e.target.closest?.('button,a,[role="button"],input[type="submit"]');
        if(!b || !/^(get|claim( game| giveaway| for free)?|collect|get game|add to (my |your )?library|add to account|place order|redeem( code)?)$/.test(buttonLabel(b)))return;
        if(current.pathname==='/claims/home' && norm(b.closest('.item-card__action')?.querySelector('.item-card-details__body__primary')?.textContent)!==expected)return;
        watch.clicked=true;
      };
      document.addEventListener('click',watch.onClick,true);window[key]=watch;
    }
    if(window[key].clicked){window[key].clicked=false;return 'manual';}
  }
  if(request.platform==='IndieGala' && current.origin==='https://freebies.indiegala.com' && sameProduct && titleMatches(document)){
    const lines=(document.body?.innerText||'').split('\n').map(clean);
    if(lines.some(t=>/^(added to your library|already in your library|this game is already in your library|game successfully added to your library)[.!]?$/.test(t)))return 'owned';
    const buttons=[...document.querySelectorAll('button,a')].filter(b=>visible(b)&&/^(add to (my )?library|add to your library)$/.test(buttonLabel(b)));
    if(canStart && buttons.length===1 && !lines.some(t=>/^(buy|purchase|add to cart|subscribe)\b/.test(t))){
      buttons[0].click();return 'started';
    }
  }
  if(request.platform==='Prime Gaming' && /^https:\/\/luna\.amazon\.(?:com|ca|co\.uk|de|fr|it|es|nl|com\.be|pl|se)$/.test(current.origin) && target.origin==='https://luna.amazon.com'){
    const path=current.pathname.replace(/\/$/,'');
    if(path!==target.pathname && path!==target.pathname+'/details')return 'waiting';
    if(document.querySelector('[data-a-target="try-prime-button"]') || !expected)return 'waiting';
    if(path==='/claims/home'){
      const matches=[...document.querySelectorAll('.item-card__action')].filter(card=>
        norm(card.querySelector('.item-card-details__body__primary')?.textContent)===expected);
      if(matches.length!==1)return 'waiting';
      const card=matches[0];
      if([...card.querySelectorAll('p,button')].some(p=>p.getClientRects().length && /^(collected|claimed|game claimed)$/.test(clean(p.textContent))))return 'owned';
      const btn=card.querySelector('button[data-a-target="FGWPOffer"]');
      if(canStart && visible(btn) && /^(get game|claim|claim game|collect)$/.test(buttonLabel(btn))){
        btn.click();return 'started';
      }
      return 'waiting';
    }
    const main=document.querySelector('main') || document.body;
    const lines=(main.innerText||'').split('\n').map(clean);
    const exact=[...document.querySelectorAll('h1,h2')].some(el=>norm(el.innerText)===expected) ||
      lines.some(l=>norm(l)===expected || norm(l)===('successyoureceivedacodetoredeem'+expected));
    if(!exact)return 'waiting';
    if(/-(gog|microsoft|legacy)\/dp\//i.test(target.pathname)){
      if(lines.some(l=>/\b(redeem|your code|game code|copy code)\b/.test(l))){
        const keys=[...main.querySelectorAll('input[readonly]:not([type=hidden])')].filter(visible).map(el=>el.value.trim());
        keys.push(...(main.innerText.match(/\b[A-Z0-9]{5}(?:-[A-Z0-9]{5}){2,4}\b|\b(?=[A-Z0-9]*[A-Z])(?=[A-Z0-9]*[0-9])[A-Z0-9]{12,24}\b/g)||[]));
        const codes=[...new Set(keys.filter(v=>/^(?:[A-Z0-9]{5}(?:-[A-Z0-9]{5}){2,4}|(?=.*\d)(?=.*[A-Z])[A-Z0-9]{12,24})$/.test(v)))];
        if(codes.length===1)return 'key:'+codes[0];
      }
    }else if(lines.some(l=>/^(collected|game claimed|successfully claimed|already claimed|added to your library|game successfully claimed)[.!]?$/.test(l)))return 'owned';
    const btn=document.querySelector('button[data-a-target="buy-box_call-to-action"]');
    if(canStart && visible(btn) && /^(get game|claim game|claim|collect)$/.test(buttonLabel(btn))
      && !lines.some(t=>/^(start (your )?trial|subscribe|try prime|join prime|buy now|place order|link account)/.test(t))){
      btn.click();return 'started';
    }
  }
  if (request.platform === 'Epic') {
    if (sameProduct && /\/(p|bundle)\//.test(current.pathname) && titleMatches(document)) {
      const area = document.querySelector('section[class*="_sidebar_"]');
      const cta = area && area.querySelector('[data-testid="purchase-cta-button"],button[class*="_sidebarBuyButton_"]');
      if (cta && cta.getClientRects().length && /^(in library|owned|in your library)$/.test(buttonLabel(cta))) return 'owned';
      if (visible(cta)) {
        const label = buttonLabel(cta);
        if (label === 'in library' || label === 'owned') return 'owned';
        if (canStart && label === 'get' &&
            Array.from(area.querySelectorAll('span,div')).some(x => visible(x) && x.children.length === 0 && /^(free|\$0\.00)$/i.test((x.innerText || '').trim()))) {
          cta.click(); return 'started';
        }
      }
    }
    const path = /^\/(?:[a-z]{2}(?:-[a-z]{2})?\/)?(?:checkout|purchase)(?:\/|$)/i;
    const checkout = ['store.epicgames.com','www.epicgames.com','payment-website-pci.ol.epicgames.com'].includes(current.host) && path.test(current.pathname);
    const product = sameProduct && /\/(p|bundle)\//.test(current.pathname);
    if (!product && !checkout) return 'waiting';
    const page = clean(document.body?.innerText);
    if ((request.started || request.submitted) && /(?:thank you for your (?:order|purchase)|order (?:complete|confirmed)|successfully added to your library)/.test(page)) return 'recheck';
    if (request.started && page.includes('is epic games launcher installed?') &&
        page.includes('epic games launcher') && (page.includes('get launcher') || page.includes("it's installed"))) {
      return 'recheck';
    }
    if (!manual && request.started && !request.submitted && request.allowFree) {
      const roots = checkout ? [document.body] : [...document.querySelectorAll('[role="dialog"],dialog[open],[aria-modal="true"]')];
      for (const root of roots) {
        if (!visible(root)) continue;
        const body = root.innerText || '';
        const lines = body.split(/\n/).map(clean).filter(Boolean);
        const title = lines.indexOf(clean(request.title));
        if (title < 0 || !expected || lines.lastIndexOf(clean(request.title)) !== title) continue;
        const buttons = [...root.querySelectorAll('button')].filter(visible);
        const free = buttons.filter(b => buttonLabel(b)==='add to library');
        if (free.length!==1 || buttons.some(b=>/^(place order|pay|buy now|purchase|confirm purchase)\b/.test(buttonLabel(b)))) continue;
        const zero = /^(?:usd\s*)?\$0\.00$/;
        const amounts = body.match(/(?:[$€£¥]\s*[\d.,]+|\b[A-Z]{3}\s+[\d.,]+|[\d.,]+\s*(?:USD|EUR|GBP)\b)/g)||[];
        if (!amounts.length || amounts.some(x=>!zero.test(clean(x)))) continue;
        const totals=lines.filter(l=>/^(?:order )?total\b/.test(l));
        const compact = !totals.length && amounts.length===1 && zero.test(lines[title+1]||'') &&
          clean(body).includes('this is free. add it to your library to get started.');
        const standard = totals.length===1 && /^(?:order )?total\s*(?:usd\s*)?\$0\.00$/.test(
          totals[0].endsWith('total') ? totals[0]+' '+lines[lines.indexOf(totals[0])+1] : totals[0]);
        if (!(compact || standard) || !free[0].isConnected || !visible(free[0])) continue;
        free[0].click(); return 'submitted';
      }
    }
  }
  if (request.platform === 'GOG' && current.host === 'www.gog.com' && sameProduct) {
    const sections = Array.from(document.querySelectorAll('[class*="giveaway" i],[data-testid*="giveaway" i]'));
    for (const el of sections) {
      if (!visible(el) || !norm(el.innerText).includes(expected) || el.innerText.length > 1000) continue;
      if (/already claimed|already in your library|successfully claimed/i.test(el.innerText)) return 'owned';
      if (manual || request.started || !/giveaway|free/i.test(el.innerText)) continue;
      const button = Array.from(el.querySelectorAll('button')).find(b=>visible(b)&&/^(claim|claim game|claim giveaway|claim for free)$/.test(buttonLabel(b)));
      if (button) {button.click();return 'started';}
    }
  }
  if (request.platform === 'Steam' && current.origin === 'https://store.steampowered.com' && target.origin === current.origin) {
    // Steam can append a localized slug to the app URL after navigating or signing in.
    const app = u => u.pathname.match(/^\/app\/(\d+)(?:\/|$)/)?.[1];
    if(request.started && /^\/freelicense\//.test(current.pathname) && /(?:successfully added|added to your (?:steam )?library)/i.test(document.body?.innerText||''))return 'recheck';
    if (!app(target) || app(current) !== app(target) || !expected) return 'waiting';
    const banners = document.querySelectorAll('#game_area_already_owned, .game_area_already_owned, .game_area_already_owned_ctn, .already_in_library, .game_area_owned, .game_area_already_owned_content');
    for (const banner of banners) {
      if (!visible(banner) || banner.closest('.user_reviews,.review_box,.game_description_snippet,#game_area_description')) continue;
      const text = clean(banner.innerText);
      const match = text.match(/^(?:in library\s*)?(.+?)\s+is (?:already )?in your steam library\b/);
      if (match && norm(match[1]) === expected) return 'owned';
      if (!match && titleMatches(document) && /\balready in your steam library\b/.test(text)) return 'owned';
      if (titleMatches(document) && /^(?:in library\s*)?(?:this (?:game|product) is (?:already )?)?in your steam library[.!]?$/.test(text)) return 'owned';
    }
    // Only a single Steam free-license form in this game's permanent giveaway
    // panel. Let Steam submit its own form and wait for the ownership banner.
    if (canStart && titleMatches(document)) {
      const candidates = [];
      for (const form of document.querySelectorAll('form[name^="add_to_cart_"]')) {
        const id = /^add_to_cart_(\d+)$/.exec(form.getAttribute('name') || '')?.[1];
        if (!id || clean(form.getAttribute('method')) !== 'post') continue;
        const dest = new URL(form.getAttribute('action') || '', current);
        if (dest.origin !== current.origin || !/^\/freelicense\/(?:addfreelicense\/?)?$/i.test(dest.pathname) ||
            dest.search || dest.hash || dest.username || dest.password) continue;
        if (form.querySelector('input[name="subid"]')?.value !== id) continue;
        const panel = form.closest('.game_area_purchase_game');
        if (!visible(panel) || !/free to keep|keep (?:it|this game|the game) forever/i.test(panel.innerText)) continue;
        if (norm(panel.querySelector('h1,h2')?.innerText?.replace(/^(get|buy|play)\s+/i,'')) !== expected) continue;
        if (clean(panel.querySelector('.discount_pct')?.innerText) !== '-100%' ||
            !/^(free!?|\$0\.00)$/.test(clean(panel.querySelector('.discount_final_price')?.innerText))) continue;
        const controls = Array.from(panel.querySelectorAll('a,button')).filter(b=>visible(b)&&buttonLabel(b)==='add to account');
        if (controls.length===1 && panel.querySelectorAll('form').length===1) candidates.push(form);
      }
      if (candidates.length===1) {
        HTMLFormElement.prototype.submit.call(candidates[0]);
        return 'submitted';
      }
    }
  }
  return 'waiting';
})(/*REQUEST*/)

