/* Handbook in the reader's language, and a ranked search over every public Markdown article. */
const assets = new URL('.', document.currentScript.src);
const docsRoot = new URL('../../', assets);
const bar = document.querySelector('.docs-bar');
const input = document.getElementById('docs-search');
const picker = document.getElementById('docs-language');
// Only the first page shows results; the search field of an article leads there.
const count = document.getElementById('docs-count');
const directory = document.getElementById('docs-directory');
const results = document.getElementById('docs-results');
const LANGUAGE = 'veyndo-lang'; // the website keeps the reader's choice under the same name
let copy, navigation, index, epoch = 0, stored;
try { stored = localStorage.getItem(LANGUAGE); } catch {}
const address = new URLSearchParams(location.search);
let locale = (address.get('locale') || stored || navigator.language).slice(0, 2);
if (!['en', 'de', 'fr', 'es'].includes(locale)) locale = 'en';
const text = (key, number) => (copy?.[locale]?.[key] || copy?.en?.[key] || key).replace('{count}', number ?? '');
const normalize = value => value.toLocaleLowerCase().normalize('NFD').replace(/\p{Diacritic}/gu, '');
// Most articles are English. Everyday words of the other languages find them too, also half typed.
const aliases = {
  abo: 'subscription', abonnement: 'subscription', alquil: 'rental', angebot: 'offer', anmeld: 'sign in', auftrag: 'order',
  beleg: 'document', benutzer: 'user', bestellung: 'order', buchung: 'booking', cita: 'booking', cliente: 'customer', client: 'customer',
  commande: 'order', datenschutz: 'privacy', einrichten: 'set up', einstellung: 'settings', entwickler: 'developer', envio: 'shipping',
  facture: 'invoice', factura: 'invoice', gutschein: 'voucher', impuesto: 'tax', installieren: 'install', kasse: 'checkout',
  katalog: 'catalog', kunde: 'customer', lager: 'inventory', lieferung: 'delivery', livraison: 'delivery', lizenz: 'licen', location: 'rental',
  marktplatz: 'marketplace', miete: 'rental', mitarbeiter: 'team', mitgliedschaft: 'membership', oferta: 'offer', offre: 'offer', pago: 'payment',
  paiement: 'payment', pedido: 'order', preis: 'price', produkt: 'product', prufung: 'test', rabatt: 'discount', rechnung: 'invoice', recht: 'permission',
  schnittstelle: 'api', sicherheit: 'security', sprache: 'language', steuer: 'tax', stornierung: 'cancel', suche: 'search', termin: 'booking',
  ubersetz: 'translat', verbrauch: 'usage', verleih: 'rental', vermiet: 'rental', versand: 'shipping', vertrag: 'agreement', vorlage: 'template',
  webseite: 'website', wissen: 'knowledge', zahlung: 'payment', zugang: 'access',
};
const variants = word => {
  if (locale === 'en' || word.length < 3) return [word];
  const found = Object.keys(aliases).find(key => word.startsWith(key) || (word.length > 3 && key.startsWith(word)));
  return found ? [word, aliases[found]] : [word];
};
const older = /\/(history|evidence|plans|assets|execution-evidence)\//;

function translate() {
  document.querySelectorAll('[data-docs-copy]').forEach(el => { el.textContent = text(el.dataset.docsCopy, el.dataset.count); el.lang = locale; });
  document.querySelectorAll('[data-href-de]').forEach(el => {
    el.dataset.href ??= el.getAttribute('href');
    el.setAttribute('href', locale === 'de' ? el.dataset.hrefDe : el.dataset.href);
  });
  document.querySelectorAll('[data-docs-label]').forEach(el => { el.setAttribute('aria-label', text(el.dataset.docsLabel)); });
  navigation.groups.forEach(group => {
    document.querySelectorAll(`[data-group-title="${group.id}"]`).forEach(el => { el.textContent = group.title[locale]; el.lang = locale; });
    document.querySelectorAll(`[data-group-description="${group.id}"]`).forEach(el => { el.textContent = group.description[locale]; el.lang = locale; });
  });
  picker.value = locale;
  input.placeholder = text('placeholder');
  // An article keeps the language it is written in, for readers and assistive technology.
  if (directory) { document.documentElement.lang = locale; document.title = text('pageTitle'); }
  document.body.classList.add('docs-ready');
}
function rank(rows, query) {
  const words = query.split(/\s+/).map(variants);
  // Guides come before module notes, the first chapter before the rest, proofs and measurements after them.
  const guides = new Map(navigation?.groups.flatMap(group => group.sources.map(source => [source, { start: 10, trust: 2 }[group.id] ?? 8])));
  const holds = (value, word) => word.some(variant => value.includes(variant));
  // How much an article is about a word: its share of the text counts, so a long page that mentions it once stays behind.
  const usual = rows.reduce((sum, row) => sum + row.all.length, 0) / rows.length;
  const weight = (row, word) => {
    const times = Math.max(...word.map(variant => row.all.split(variant).length - 1));
    return 14 * times / (times + 2 * (0.4 + 0.6 * row.all.length / usual));
  };
  return rows.filter(row => words.every(word => holds(row.all, word))).map(row => ({ row,
    score: words.reduce((sum, word) => sum + (holds(row.head, word) ? 14 : 0) + (holds(row.path, word) ? 4 : 0) + weight(row, word), 0)
      + (guides.get(row.source) ?? 0) - (older.test(row.source) ? 20 : 0) })).sort((a, b) => b.score - a.score);
}
async function search() {
  const turn = ++epoch, query = normalize(input.value.trim());
  results.replaceChildren();
  directory.hidden = Boolean(query);
  document.body.classList.toggle('docs-searching', Boolean(query));
  const url = new URL(location.href);
  if (query) url.searchParams.set('q', input.value.trim()); else url.searchParams.delete('q');
  history.replaceState(null, '', url);
  if (!query) { count.textContent = ''; return; }
  count.textContent = text('loading');
  try {
    index ??= fetch(new URL('search.json', docsRoot)).then(r => { if (!r.ok) throw new Error('Search unavailable'); return r.json(); })
      .then(rows => rows.map(row => { const head = normalize(row.title), path = normalize(row.source); return { ...row, head, path, all: `${head} ${path} ${normalize(row.text)}` }; }));
    const rows = await index;
    if (turn !== epoch) return;
    const matches = rank(rows, query);
    count.textContent = matches.length ? text('matches', matches.length) : text('none');
    if (!matches.length) return;
    const list = document.createElement('ul'); list.className = 'docs-search-results';
    for (const { row } of matches.slice(0, 40)) {
      const item = document.createElement('li'), link = document.createElement('a'), note = document.createElement('small'), excerpt = document.createElement('p');
      link.href = new URL(row.url.replace(/^docs\//, ''), docsRoot).href; link.textContent = row.title; link.lang = row.language; excerpt.lang = row.language;
      note.textContent = row.source; excerpt.textContent = row.description + (row.description.length >= 180 ? '…' : '');
      item.append(link, excerpt, note); list.append(item);
    }
    results.append(list);
  } catch {
    if (turn !== epoch) return;
    index = undefined; directory.hidden = false; count.textContent = text('failed');
  }
}
Promise.all(['docs-copy.json', 'docs-navigation.json'].map(name => fetch(new URL(name, assets)).then(r => {
  if (!r.ok) throw new Error('Navigation unavailable'); return r.json();
}))).then(([words, groups]) => {
  copy = words; navigation = groups; translate();
  picker.addEventListener('change', () => {
    locale = picker.value; translate();
    try { localStorage.setItem(LANGUAGE, locale); } catch {}
    const url = new URL(location.href); url.searchParams.set('locale', locale); history.replaceState(null, '', url);
    if (directory && input.value.trim()) void search();
  });
}).catch(() => { document.body.classList.add('docs-ready'); /* All English content and chapter links work without JavaScript. */ })
  .then(() => {
    if (!directory) return;
    input.value = address.get('q') || input.value;
    if (input.value.trim()) void search();
    input.addEventListener('input', search);
  });
// The website answers form submissions with a refusal, so the way to the results is an ordinary address.
bar.addEventListener('submit', event => {
  event.preventDefault();
  if (directory) void search();
  else if (input.value.trim()) location.href = `${bar.action}?q=${encodeURIComponent(input.value.trim())}`;
});
if (matchMedia('(max-width: 980px)').matches) document.querySelector('.docs-menu')?.removeAttribute('open');
// A long chapter list opens at the article that is being read, without moving the page itself.
const current = document.querySelector('.docs-nav-group a[aria-current=page]');
for (const box of document.querySelectorAll('.docs-menu, .docs-sidebar')) {
  if (current && box.contains(current)) box.scrollTop += current.getBoundingClientRect().top - box.getBoundingClientRect().top - box.clientHeight / 3;
}
// Only diagram pages load the self-hosted renderer. Navigation/search remain independent.
if (document.querySelector('pre > code.language-mermaid')) {
  import(new URL('docs-diagrams.js', assets).href)
    .then(module => module.renderDiagrams(assets))
    .then(() => { if (copy && navigation) translate(); })
    .catch(() => { /* Original readable diagram sources remain available. */ });
}
// API reference pages load Try-it panels and example tabs; examples stay readable without script.
if (document.querySelector('.docs-try, .docs-try-config, .docs-examples')) {
  import(new URL('docs-try.js', assets).href)
    .then(module => module.renderTry(assets, docsRoot, (key, fallback) => copy?.[locale]?.[key] || copy?.en?.[key] || fallback))
    .then(() => { if (copy && navigation) translate(); })
    .catch(() => { /* Static examples and requests remain available. */ });
}
