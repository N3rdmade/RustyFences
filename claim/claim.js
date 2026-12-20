// Runs only inside the temporary, user-initiated store window. No credentials,
// cookies, tokens or cross-origin data are read. No payments or consent dialogs
// are clicked. Exact product, title, free price and button must match.
(function (request) {
  const clean = s => (s || '').replace(/\s+/g, ' ').trim().toLowerCase();
  const norm = s => clean(s).replace(/[^\p{L}\p{N}]/gu, '');
  const expected = norm(request.title);
  const target = new URL(request.url);
  const current = new URL(location.href);
  const visible = e => e && e.getClientRects().length > 0 && !e.disabled && e.getAttribute('aria-disabled') !== 'true';
  const buttonLabel = b => clean(b.innerText || b.getAttribute('aria-label') || b.textContent);
  const sameProduct = current.host === target.host &&
    current.pathname.replace(/^\/[a-z]{2}(?:-[a-z]{2})?\//i, '/').replace(/\/$/, '') ===
    target.pathname.replace(/^\/[a-z]{2}(?:-[a-z]{2})?\//i, '/').replace(/\/$/, '');
  const titleMatches = d => expected.length > 2 &&
    (norm(d.title).includes(expected) || Array.from(d.querySelectorAll('h1,h2')).some(x => norm(x.innerText).includes(expected)));
  if (request.platform === 'Epic') {
    if (sameProduct && /\/(p|bundle)\//.test(current.pathname) && titleMatches(document)) {
      const area = document.querySelector('section[class*="_sidebar_"]');
      const cta = area && area.querySelector('[data-testid="purchase-cta-button"],button[class*="_sidebarBuyButton_"]');
      if (visible(cta)) {
        const label = buttonLabel(cta);
        if (label === 'in library' || label === 'owned') return 'owned';
        if (!request.started && label === 'get' &&
            Array.from(area.querySelectorAll('span,div')).some(x => visible(x) && x.children.length === 0 && /^(free|\$0\.00)$/i.test((x.innerText || '').trim()))) {
          cta.click(); return 'started';
        }
      }
    }
    // Checkout is a separate surface. Only its own total row, exact requested title,
    // and free-only button can authorize a single automatic action. Otherwise stop.
    if (request.started && !request.submitted) {
      const docs = [document];
      for (const frame of document.querySelectorAll('iframe')) {
        try { if (frame.contentDocument) docs.push(frame.contentDocument); } catch (_) {}
      }
      for (const d of docs) {
        let u; try {u = new URL(d.location.href);} catch (_) {continue;}
        if (!['store.epicgames.com','www.epicgames.com','payment-website-pci.ol.epicgames.com'].includes(u.host) ||
            !/^\/(?:[a-z]{2}(?:-[a-z]{2})?\/)?(?:checkout|purchase)(?:\/|$)/i.test(u.pathname)) continue;
        if (!expected || !norm(d.body && d.body.innerText).includes(expected)) continue;
        const buttons = Array.from(d.querySelectorAll('button')).filter(visible);
        if (buttons.some(b => /^(place order|pay|buy now|purchase|confirm purchase)$/.test(buttonLabel(b)))) continue;
        const free = buttons.filter(b => buttonLabel(b) === 'add to library');
        if (free.length !== 1) continue;
        const totals = Array.from(d.querySelectorAll('span,div,dt,strong')).filter(x => visible(x) && x.children.length === 0 && /^(order total|total)$/i.test((x.innerText||'').trim()));
        if (totals.length !== 1) continue;
        const totalRow = clean(totals[0].parentElement.innerText);
        if (!/^(order total|total)\s*(?:usd\s*)?\$0\.00$/.test(totalRow)) continue;
        free[0].click();return 'submitted';
      }
    }
  }
  if (request.platform === 'GOG' && current.host === 'www.gog.com' && sameProduct) {
    const sections = Array.from(document.querySelectorAll('[class*="giveaway" i],[data-testid*="giveaway" i]'));
    for (const el of sections) {
      if (!visible(el) || !norm(el.innerText).includes(expected) || el.innerText.length > 1000) continue;
      if (/already claimed|already in your library|successfully claimed/i.test(el.innerText)) return 'owned';
      if (request.started || !/giveaway|free/i.test(el.innerText)) continue;
      const button = Array.from(el.querySelectorAll('button')).find(b=>visible(b)&&/^(claim|claim game|claim giveaway|claim for free)$/.test(buttonLabel(b)));
      if (button) {button.click();return 'started';}
    }
  }
  if (request.platform === 'Steam' && sameProduct && titleMatches(document)) {
    // Steam is manual. Only an explicit owned acknowledgement on the product is recorded.
    if (document.querySelector('#game_area_already_owned') && /in your steam library/i.test(document.querySelector('#game_area_already_owned').innerText)) return 'owned';
  }
  return 'waiting';
})(/*REQUEST*/)
