'use strict';
// Every text from the server or a document goes in with textContent, never as markup.

const TEXT = {
  sk: {
    back: 'Späť na výsledky', download_file: 'Stiahnuť súbor', open_doc: 'Otvoriť súbor', full_text: 'Celý text', preview_tab: 'Náhľad', find_here: 'Hľadajte v tomto dokumente', opening: 'Otváram dokument…', simple_look: 'Zjednodušený náhľad. Presne tak, ako vyzerá, ho ukáže stiahnutý súbor.',
    analytics: 'Prehľad',
    stats_counting: 'Počítam…',
    this_is_it: 'Toto je ono',
    not_here: 'Nie je to tu',
    noted: 'Zapísané. Ďalším stlačením to zrušíte.',
    stats_local: 'Čísla o vašej knižnici a hľadaní. Ostávajú v tomto počítači.',
    stats_erase: 'Vymazať všetky štatistiky',
    stats_sure: 'Vymazať všetky štatistiky? Vymažú sa počty hľadaní a tokenov aj vaše označenia. Dokumenty ostanú.',
    stats_found: 'Nájde správny dokument?',
    stats_marks_hint: 'RustyRag to sám nevie. Tieto čísla vychádzajú len z vašich vlastných označení: pod správnym výsledkom stlačte „Toto je ono“, alebo pod výsledkami „Nie je to tu“.',
    stats_no_marks: 'Zatiaľ nie je nič označené.',
    stats_right_first: 'správny ako prvý',
    stats_first_five: 'správny medzi prvými piatimi',
    stats_marked: 'Označené hľadania: {}',
    stats_first: 'Prvý',
    stats_second: 'Druhý až piaty',
    stats_lower: 'Nižšie',
    stats_missing: 'Nenájdený',
    stats_missed: 'Kedy sa nenašiel',
    stats_no_searches: 'Zatiaľ žiadne hľadanie. Počíta sa, keď dopíšete.',
    stats_in_all: 'hľadaní spolu',
    stats_median: 'obvyklý čas (medián)',
    stats_usual: 'obvykle',
    stats_slowest: 'Najpomalšie: {}. Znova prečítané a zoradené: {} % hľadaní.',
    stats_per_day: 'Hľadania po dňoch za posledné dva týždne',
    stats_latest: 'Ako dlho trvali posledné hľadania',
    stats_older: 'staršie',
    stats_newest: 'najnovšie',
    stats_first_by: 'Čo našlo prvý výsledok',
    stats_only_words: 'iba presné slová',
    stats_only_meaning: 'iba význam',
    stats_both: 'oboje spolu',
    stats_first_models: 'Modely, ktoré našli prvý výsledok',
    stats_library: 'Vaša knižnica',
    stats_documents: 'dokumentov',
    stats_passages: 'úryvkov',
    stats_database: 'databáza na disku',
    stats_models: 'modely na disku',
    stats_types: 'Dokumenty podľa druhu súboru',
    stats_other: 'iné',
    stats_embeddings: 'Embeddingy (čísla, ktoré nesú význam) pre každý model',
    stats_unknown: 'zatiaľ neznáme',
    stats_prepared: 'pripravených úryvkov',
    stats_tokens: 'Tokeny',
    stats_tokens_hint: 'Tokeny sú malé kúsky textu, ktoré model číta. Každý model si ich počíta sám.',
    stats_counted: 'Uložený text je zatiaľ spočítaný pre {} z {} úryvkov. Počíta ho model na vyhľadávanie.',
    stats_split_by: 'Uložený text je rozdelený tak, ako ho číta {}.',
    stats_nothing_found: 'Zatiaľ sa nič nenašlo.',
    stats_empty: 'Zatiaľ tu nie je čo ukázať',
    stats_empty_hint: 'Pridajte dokumenty a niečo v nich vyhľadajte. Potom tu uvidíte čísla a grafy.',
    stats_add: 'Pridať dokumenty',
    stats_stored: 'Uložené v knižnici',
    stats_indexed: 'Prečítané pri príprave dokumentov',
    stats_questions: 'Hľadania: vaše otázky',
    stats_sorting: 'Hľadania: zoraďovanie nálezov',
    stats_read: 'Odpovede: prečítané',
    stats_written: 'Odpovede: napísané',
    stats_through: 'Cez hľadania spolu: {}. Napísaných odpovedí: {}.',
    local: 'Všetko ostáva v tomto počítači.', search: 'Hľadať', documents: 'Dokumenty', models: 'Modely', settings: 'Nastavenia',
    ask_here: 'Sem napíšte, čo hľadáte: slovo alebo celú vetu', search_by: 'Hľadať podľa:', everything: 'všetko', show: 'Zobraziť:', found_count: 'Nájdené:', closest: 'Najbližšie, čo som našiel', doubt: 'Nenašiel som nič, čo by naozaj sedelo na', did_you_mean: 'Mysleli ste niečo z tohto?', try_other: 'Skúste menej slov alebo iné slová, prípadne skontrolujte, či je dokument v knižnici.', words: 'presných slov', searching: 'Hľadám…',
    nothing: 'Nič sa nenašlo. Skúste iné slová.', partial: 'Niektoré modely ešte pripravujú dokumenty, výsledky nemusia byť úplné: ',
    best_title: 'Toto som našiel vo vašich dokumentoch', show_in_text: 'Ukázať v texte', not_in_documents: 'Odpoveď som vo vašich dokumentoch nenašiel. Pozrite si najbližšie úseky nižšie alebo sa opýtajte inak.', answer: 'Odpoveď', ask: 'Napísať odpoveď', stop: 'Zastaviť', page: 'strana', found: 'našlo',
    drop_here: 'Sem pretiahnite súbory', kinds: 'PDF, Word, Excel, CSV a textové súbory', choose: 'Vybrať súbory',
    uploading: 'Nahrávam', uploaded: 'Nahraté', too_big: 'Súbor je príliš veľký.', bad_kind: 'Tento druh súboru sa nedá čítať.', failed: 'Nepodarilo sa.',
    empty: 'Zatiaľ tu nie sú žiadne dokumenty.', remove: 'Odstrániť', retry: 'Skúsiť znova', sure: 'Naozaj odstrániť?',
    waiting: 'Čaká', reading: 'Číta sa', preparing: 'Pripravuje sa', ready: 'Pripravený',
    no_text: 'Neobsahuje text (sken alebo obrázok).', missing: 'Súbor chýba.', unreadable: 'Nedá sa otvoriť (heslo alebo poškodený súbor).',
    models_hint: 'Modely sa stiahnu raz a potom fungujú bez internetu.', download: 'Stiahnuť', cancel: 'Zrušiť', installed: 'Stiahnutý',
    recommended: 'Odporúčaný', search_kind: 'vyhľadávanie', rerank_kind: 'poradie', 'Starting the model': 'Spúšťam model', 'Turning your question into numbers (embedding)': 'Prevádzam otázku na čísla (embedding)', 'Searching the library': 'Hľadám v databáze', 'Reading the best finds again': 'Ešte raz čítam najlepšie nálezy', queue_title: 'Pripravené súbory:', meaning_title: 'Pripravuje sa hľadanie podľa významu:', meaning_words: 'Hľadanie podľa slov už funguje v prečítaných súboroch.', queue_now: 'Teraz:', queue_next: 'Potom:', answer_kind: 'odpovede', read_kind: 'čítanie',
    searching_part: 'Hľadanie', way: 'Spôsob hľadania', quick: 'Rýchly', balanced: 'Vyvážený', thorough: 'Dôkladný', own: 'Vlastný', candidates: 'Koľko úryvkov sa prečíta znova pre lepšie poradie', search_time: 'Najdlhší čas jedného hľadania', faster: '← Rýchlejšie hľadanie', accurate: 'Presnejšie hľadanie →', more_time: 'Viac času na čítanie →', shorter: '← Kratší zoznam', more_finds: 'Viac nálezov →', answers: 'Odpovede', passages: 'Z koľkých úryvkov sa píše odpoveď', around: 'Koľko viet sa číta okolo nájdenej', faster_answer: '← Rýchlejšia odpoveď', complete: 'Úplnejšia odpoveď →', context: 'Viac súvislostí →', theme: 'Vzhľad', system: 'Podľa systému', light: 'Svetlý', dark: 'Tmavý', results: 'Počet výsledkov',
    answer_model: 'Model na odpovede', read_how: 'Ako čítať PDF a fotografie', read_model: 'Modelom na čítanie (OXR)', read_file: 'Len text vnútri súboru', read_note: 'Po zmene sa PDF a fotografie prečítajú znova. Model treba mať stiahnutý.', none: 'žiadny', search_models: 'Modely na vyhľadávanie', lost: 'Spojenie so serverom sa prerušilo.',
  },
  en: {
    analytics: 'Analytics',
    stats_counting: 'Counting…',
    this_is_it: 'This is it',
    not_here: 'It is not here',
    noted: 'Noted. Press again to take it back.',
    stats_local: 'Numbers about your library and your searches. They stay on this computer.',
    stats_erase: 'Erase all statistics',
    stats_sure: 'Erase all statistics? The counts of searches and tokens and your marks are erased. Your documents stay.',
    stats_found: 'Does it find the right document?',
    stats_marks_hint: 'RustyRag cannot know this by itself. These numbers come only from your own marks: press “This is it” under the right result, or “It is not here” below the results.',
    stats_no_marks: 'Nothing is marked yet.',
    stats_right_first: 'right one first',
    stats_first_five: 'right one in the first five',
    stats_marked: 'Searches you marked: {}',
    stats_first: 'First',
    stats_second: 'Second to fifth',
    stats_lower: 'Lower',
    stats_missing: 'Not found',
    stats_missed: 'Where it was not found',
    stats_no_searches: 'No searches yet. A search counts once you stop typing.',
    stats_in_all: 'searches in all',
    stats_median: 'usual time (median)',
    stats_usual: 'usually',
    stats_slowest: 'Slowest: {}. Read again and sorted: {} % of searches.',
    stats_per_day: 'Searches on each day, the last two weeks',
    stats_latest: 'How long the latest searches took',
    stats_older: 'older',
    stats_newest: 'newest',
    stats_first_by: 'What found the first result',
    stats_only_words: 'only exact words',
    stats_only_meaning: 'only meaning',
    stats_both: 'both together',
    stats_first_models: 'Models that had found the first result',
    stats_library: 'Your library',
    stats_documents: 'documents',
    stats_passages: 'passages',
    stats_database: 'database on disk',
    stats_models: 'models on disk',
    stats_types: 'Documents by kind of file',
    stats_other: 'other',
    stats_embeddings: 'Embeddings (the numbers that hold the meaning) for each model',
    stats_unknown: 'not known yet',
    stats_prepared: 'passages prepared',
    stats_tokens: 'Tokens',
    stats_tokens_hint: 'Tokens are the small pieces of text a model reads. Each model counts them itself.',
    stats_counted: 'Stored text is counted for {} of {} passages so far. A search model does the counting.',
    stats_split_by: 'Stored text is split as {} reads it.',
    stats_nothing_found: 'Nothing was found yet.',
    stats_empty: 'Nothing to show yet',
    stats_empty_hint: 'Add some documents and search them. The numbers and charts appear here.',
    stats_add: 'Add documents',
    stats_stored: 'Stored in the library',
    stats_indexed: 'Read while preparing documents',
    stats_questions: 'Searches: your questions',
    stats_sorting: 'Searches: sorting the finds',
    stats_read: 'Answers: read',
    stats_written: 'Answers: written',
    stats_through: 'Through searches in all: {}. Written answers: {}.',
    local: 'Everything stays on this computer.', search: 'Search', documents: 'Documents', models: 'Models', settings: 'Settings',
    back: 'Back to the results', download_file: 'Download the file', open_doc: 'Open file', full_text: 'Full text', preview_tab: 'Preview', find_here: 'Search in this document', opening: 'Opening the document…', simple_look: 'A simplified look. The downloaded file shows exactly how it looks.',
    ask_here: 'Type here what you want to find: a word or a whole sentence', search_by: 'Search by:', everything: 'everything', show: 'Show:', found_count: 'Found:', closest: 'The closest I found', doubt: 'I found nothing that really answers', did_you_mean: 'Did you mean one of these?', try_other: 'Try fewer or different words, or check that the document is in your library.', words: 'exact words', searching: 'Searching…',
    nothing: 'Nothing found. Try other words.', partial: 'Some models are still preparing documents, results may be incomplete: ',
    best_title: 'This is what your documents say', show_in_text: 'Show in the passage', not_in_documents: 'I did not find the answer in your documents. Look at the closest passages below, or ask in other words.', answer: 'Answer', ask: 'Write an answer', stop: 'Stop', page: 'page', found: 'found by',
    drop_here: 'Drop files here', kinds: 'PDF, Word, Excel, CSV and text files', choose: 'Choose files',
    uploading: 'Uploading', uploaded: 'Uploaded', too_big: 'The file is too big.', bad_kind: 'This kind of file cannot be read.', failed: 'That did not work.',
    empty: 'There are no documents yet.', remove: 'Remove', retry: 'Try again', sure: 'Really remove?',
    waiting: 'Waiting', reading: 'Reading', preparing: 'Preparing', ready: 'Ready',
    no_text: 'No text inside (a scan or picture).', missing: 'The file is missing.', unreadable: 'Cannot be opened (password or damaged).',
    models_hint: 'Models are downloaded once and then work without internet.', download: 'Download', cancel: 'Cancel', installed: 'Downloaded',
    recommended: 'Recommended', search_kind: 'search', rerank_kind: 'order', 'Starting the model': 'Starting the model', 'Turning your question into numbers (embedding)': 'Turning your question into numbers (embedding)', 'Searching the library': 'Searching the library', 'Reading the best finds again': 'Reading the best finds again', queue_title: 'Files ready:', meaning_title: 'Preparing search by meaning:', meaning_words: 'Search by words already works for files that have been read.', queue_now: 'Now:', queue_next: 'Next:', answer_kind: 'answers', read_kind: 'reading',
    searching_part: 'Searching', way: 'Way of searching', quick: 'Quick', balanced: 'Balanced', thorough: 'Thorough', own: 'My own', candidates: 'Passages read again for a better order', search_time: 'Longest time for one search', faster: '← Faster search', accurate: 'More accurate search →', more_time: 'More time to read →', shorter: '← Shorter list', more_finds: 'More finds →', answers: 'Written answers', passages: 'Passages the answer is written from', around: 'Sentences read around the found one', faster_answer: '← Faster answer', complete: 'More complete answer →', context: 'More context →', theme: 'Appearance', system: 'As the system', light: 'Light', dark: 'Dark', results: 'Number of results',
    answer_model: 'Model for answers', read_how: 'How to read PDF files and photos', read_model: 'With the reading model (OXR)', read_file: 'Only the text inside the file', read_note: 'After a change your PDF files and photos are read again. The model has to be downloaded.', none: 'none', search_models: 'Models for search', lost: 'The connection to the server was lost.',
  },
};
// sentences of the engine; lang/sk.txt of the window adds to these
let slovak = {
  'These files are already in the library.': 'Tieto súbory už v knižnici sú.',
  'Some files were skipped: this kind of file cannot be read.': 'Niektoré súbory boli preskočené: tento druh sa nedá čítať.',
  'No files to add were found.': 'Nenašli sa žiadne súbory na pridanie.',
  'The search failed.': 'Vyhľadávanie zlyhalo.',
  'Settings could not be saved.': 'Nastavenia sa nepodarilo uložiť.',
  'The model is writing an answer. Try again in a moment.': 'Model práve píše odpoveď. Skúste o chvíľu.',
};

const $ = (id) => document.getElementById(id);
let view = null;
let lang = 'sk';
let off = new Set(); // what is unticked in the filter
const drawn = {};

const t = (key) => TEXT[lang][key];
const server = (text) => (lang === 'sk' && slovak[text]) || text;

function el(tag, text, cls) {
  const e = document.createElement(tag);
  if (text !== undefined && text !== null) e.textContent = text;
  if (cls) e.className = cls;
  return e;
}

function button(text, onClick, cls) {
  const b = el('button', text, cls);
  b.type = 'button';
  b.addEventListener('click', onClick);
  return b;
}

function checkbox(text, checked, onChange) {
  const label = el('label');
  const box = el('input');
  box.type = 'checkbox';
  box.checked = checked;
  box.addEventListener('change', () => onChange(box.checked));
  label.append(box, el('span', text));
  return label;
}

async function post(path, body) {
  try {
    await fetch(path, { method: 'POST', headers: { 'X-RustyRag': '1', 'Content-Type': 'application/json' }, body: JSON.stringify(body || {}) });
  } catch (e) { /* the next look at the server says so */ }
  setTimeout(refresh, 80);
}

/** Draw again only when the data changed, so clicks and focus are not lost. */
function changed(part, data) {
  const now = JSON.stringify([lang, data]);
  if (drawn[part] === now) return false;
  drawn[part] = now;
  return true;
}

function translate() {
  document.documentElement.lang = lang;
  for (const e of document.querySelectorAll('[data-t]')) e.textContent = t(e.dataset.t);
  for (const e of document.querySelectorAll('[data-placeholder]')) e.placeholder = t(e.dataset.placeholder);
  $('language').textContent = lang === 'sk' ? 'English' : 'Slovenčina';
}

function theme() {
  const chosen = view.settings.theme;
  const dark = chosen === 2 || (chosen === 0 && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}

const usable = () => view.models.filter((m) => m.kind === 'Search' && m.installed && view.settings.search_models.includes(m.id));
const modelName = (id) => (id === 'words' ? t('words') : (view.models.find((m) => m.id === id) || { name: id }).name);
const size = (bytes) => (bytes < 1048576 ? Math.max(1, Math.round(bytes / 1024)) + ' kB' : (bytes / 1048576).toFixed(1) + ' MB');

// the line under the search box; strangers on a public page cannot change the settings
function drawTools() {
  const s = view.settings;
  $('tools').hidden = !!view.public;
  const hits = view.search;
  $('found-count').textContent = hits.query && !hits.searching && !hits.weak ? t('found_count') + ' ' + hits.hits.length : '';
  if (!changed('tools', [s.results, s.candidates, s.search_ms, s.answer_passages, s.answer_around])) return;
  const count = $('quick-results');
  if (![...count.options].some((o) => o.value === String(s.results))) count.append(el('option', String(s.results)));
  count.value = String(s.results);
  const preset = PRESETS.findIndex((p) => Object.keys(p).every((key) => p[key] === s[key]));
  $('quick-preset').value = preset < 0 ? '' : String(preset);
}

async function quick(change) {
  await post('/api/settings', change);
  if ($('query').value.trim()) search(false);
}

function drawFilters() {
  const list = usable().map((m) => [m.id, m.name]).concat([['words', t('words')]]);
  if (changed('filters', list)) {
    $('filters').replaceChildren(...list.map(([id, name]) => checkbox(name, !off.has(id), (on) => {
      // the last one stays on: a search needs something to go by
      if (!on && list.filter(([other]) => !off.has(other)).length === 1) { drawn.filters = ''; drawFilters(); return; }
      if (on) off.delete(id); else off.add(id);
      filterTitle(list);
      if ($('query').value.trim()) search(false);
    })));
  }
  filterTitle(list);
}

function filterTitle(list) {
  const on = list.filter(([id]) => !off.has(id)).length;
  $('filter-title').textContent = t('search_by') + ' ' + (on === list.length ? t('everything') : on + ' / ' + list.length);
}

function drawMeaning() {
  let done = 0, total = 0;
  for (const m of view.models) if (m.kind === 'Search' && !m.error) { done += m.indexed[0]; total += m.indexed[1]; }
  $('meaning').hidden = !view.busy || done >= total;
  if ($('meaning').hidden) return;
  $('meaning-title').textContent = t('meaning_title') + ' ' + Math.floor(done * 100 / total) + ' %';
  $('meaning-bar').value = done / total;
}

function drawQueue() {
  const q = view.queue;
  $('queue').hidden = !q;
  if (!q) return;
  $('queue-title').textContent = t('queue_title') + ' ' + q.done + ' / ' + q.total;
  $('queue-bar').value = q.fraction;
  $('queue-now').textContent = q.current ? t('queue_now') + ' ' + q.current : '';
  $('queue-next').textContent = q.next.length ? t('queue_next') + ' ' + q.next.join(', ') : '';
}

function drawSearch() {
  const s = view.search;
  let status = '';
  if (s.searching) status = s.step ? t(s.step.label) + (s.step.detail ? ': ' + s.step.detail : '') : t('searching');
  else if (s.query && s.hits.length === 0 && !s.weak) status = t('nothing');
  else if (s.partial.length) status = t('partial') + s.partial.map(modelName).join(', ');
  $('status').textContent = status;
  $('step').hidden = !(s.searching && s.step);
  if (s.step) $('step').value = s.step.fraction;

  const writer = view.models.some((m) => m.id === view.settings.answer_model && m.installed);
  const a = s.answer;
  $('answer').hidden = !(a || (writer && s.hits.length && !s.weak));
  $('answer-text').textContent = a ? (a.declined ? t('not_in_documents') : a.text + (a.done ? '' : ' …')) : '';
  $('answer-error').textContent = a && a.error ? t('failed') + ' ' + a.error : '';
  $('ask').hidden = !!a && !a.done;
  $('stop').hidden = !a || a.done;

  // the person's marks: which result was right, or that none was
  const marked = s.marked;
  const mark = (chunk) => post('/api/mark', { number: s.number, chunk });
  $('missing').hidden = !s.number || s.searching;
  const gone = !!marked && marked.chunk === null;
  $('not-here').classList.toggle('primary', gone);
  $('not-here').onclick = () => mark(null);
  $('not-here-noted').hidden = !gone;

  drawDoubt(s);
  if (!changed('hits', [s.number, s.marked, s.hits, s.hits.map((h) => h.found_by.map(modelName))])) return;
  drawBest(s);
  $('hits').replaceChildren(...(s.weak && s.hits.length ? [el('h2', t('closest'))] : []), ...s.hits.map((h, i) => {
    const card = el('article', null, 'card');
    const head = el('div', null, 'row');
    const where = [h.page ? t('page') + ' ' + h.page : null, h.label].filter(Boolean).join(', ');
    head.append(el('strong', '[' + (i + 1) + '] ' + h.doc_name, 'grow'), el('span', where, 'muted'));
    const by = el('div', null, 'row');
    by.append(el('span', t('found'), 'muted'), ...h.found_by.map((id) => el('span', modelName(id), 'badge')));
    const right = !!marked && marked.chunk === h.chunk_id;
    const say = el('div', null, 'row');
    say.append(button(t('open_doc'), () => openDocument(h)));
    say.append(button(t('this_is_it'), () => mark(h.chunk_id), right ? 'primary' : null));
    if (right) say.append(el('span', t('noted'), 'muted'));
    card.append(head, passage(h), by, say);
    return card;
  }));
}

// the passage with the sentence closest to the question marked; text only, never markup
function passage(h) {
  const p = el('p', null, 'text');
  const at = h.focus ? h.text.indexOf(h.focus) : -1;
  if (at < 0) { p.textContent = h.text; return p; }
  p.append(h.text.slice(0, at), el('mark', h.focus), h.text.slice(at + h.focus.length));
  return p;
}

// nothing seems to answer: say so, and offer what may have been meant
function drawDoubt(s) {
  const weak = !!s.weak && !s.searching;
  $('doubt').hidden = !weak;
  if (!weak || !changed('doubt', [s.number, s.query, s.meant, s.topics])) return;
  const offers = [s.meant, ...s.topics].filter(Boolean);
  const row = el('div', null, 'row');
  row.append(...offers.map((text) => button(text, () => { $('query').value = text; search(false); })));
  $('doubt').replaceChildren(el('h2', t('doubt') + ' „' + s.query + '“'), el('p', t(offers.length ? 'did_you_mean' : 'try_other'), 'muted'), row);
}

// scroll there, and once the page stands still light the passage for a moment
function showPassage(card) {
  card.classList.remove('flash');
  card.scrollIntoView({ behavior: 'smooth' });
  let last = null;
  let still = 0;
  const from = Date.now();
  // timers, not animation frames: those all but stop in a window that is not being painted
  const look = () => {
    const top = card.getBoundingClientRect().top;
    still = last !== null && Math.abs(top - last) < 0.5 ? still + 1 : 0;
    last = top;
    if (still < 3 && Date.now() - from < 2000) return setTimeout(look, 60);
    card.classList.add('flash');
  };
  setTimeout(look, 150);
}

// the three closest sentences, the documents' own words, as the answer itself
function drawBest(s) {
  const seen = new Set();
  const best = (s.weak ? [] : s.hits).map((h, i) => [h, i]).filter(([h]) => h.focus && !seen.has(h.focus) && seen.add(h.focus)).slice(0, 3);
  const cards = best.map(([h, i], place) => {
    const card = el('div', null, place ? 'card best' : 'card best first');
    const notch = el('div', null, 'notch');
    // the whole card is the button; the one in the corner is for the keyboard and bubbles up
    notch.append(button(t('show_in_text'), () => {}));
    card.addEventListener('click', () => { if (!String(getSelection())) showPassage($('hits').querySelectorAll('article')[i]); });
    const from = el('p', h.doc_name + (h.page ? ' · ' + t('page') + ' ' + h.page : ''), 'from muted');
    card.append(notch, from, el('p', h.focus, 'sentence'));
    return card;
  });
  $('best').replaceChildren(...(cards.length ? [el('h2', t('best_title')), ...cards] : []));
}

function statusOf(s) {
  if (s === 'Waiting') return [t('waiting'), 'muted'];
  if (s === 'Reading') return [t('reading'), 'muted'];
  if (s === 'Ready') return [t('ready'), 'ok'];
  if (s.Indexing) return [t('preparing') + ' ' + s.Indexing.done + '/' + s.Indexing.total, 'muted'];
  const why = s.Failed;
  return [why === 'NoText' ? t('no_text') : why === 'Missing' ? t('missing') : why === 'Unsupported' ? t('bad_kind') : t('unreadable'), 'bad'];
}

function drawDocuments() {
  $('count').textContent = view.documents.length || '';
  if (!changed('documents', view.documents)) return;
  if (!view.documents.length) {
    $('list').replaceChildren(el('p', t('empty'), 'muted'));
    return;
  }
  $('list').replaceChildren(...view.documents.map((d) => {
    const row = el('div', null, 'card row');
    const [text, cls] = statusOf(d.status);
    row.append(el('strong', d.name, 'grow'), el('span', size(d.size), 'muted'), el('span', text, cls));
    if (d.status.Failed) row.append(button(t('retry'), () => post('/api/retry', { id: d.id })));
    row.append(button(t('remove'), () => { if (confirm(t('sure') + '\n' + d.name)) post('/api/remove', { id: d.id }); }));
    return row;
  }));
}

function drawModels() {
  if (changed('catalog', view.models)) {
    $('catalog').replaceChildren(...view.models.map((m) => {
      const card = el('div', null, 'card');
      const row = el('div', null, 'row');
      const name = el('div', null, 'grow');
      name.append(el('strong', m.name), el('div', server(m.about), 'muted'));
      row.append(name, el('span', t(m.kind === 'Search' ? 'search_kind' : m.kind === 'Rerank' ? 'rerank_kind' : m.kind === 'Read' ? 'read_kind' : 'answer_kind'), 'badge'), el('span', m.size_mb + ' MB', 'muted'));
      if (m.recommended) row.append(el('span', t('recommended'), 'badge'));
      if (m.downloading) {
        const bar = el('progress');
        if (m.downloading[1]) { bar.max = m.downloading[1]; bar.value = m.downloading[0]; }
        row.append(bar, button(t('cancel'), () => post('/api/model/cancel', { id: m.id })));
      } else if (m.installed) {
        row.append(el('span', t('installed'), 'ok'), button(t('remove'), () => { if (confirm(t('sure') + '\n' + m.name)) post('/api/model/remove', { id: m.id }); }));
      } else {
        row.append(button(t('download'), () => post('/api/model/download', { id: m.id }), 'primary'));
      }
      card.append(row);
      if (m.error) card.append(el('p', t('failed') + ' ' + m.error, 'bad'));
      return card;
    }));
  }
  const s = view.settings;
  const installed = (kind) => view.models.filter((m) => m.kind === kind && m.installed);
  if (!changed('settings', [s, installed('Search'), installed('Answer'), installed('Rerank')])) return;
  $('theme').value = String(s.theme);
  for (const key of SLIDERS) {
    $(key).value = String(s[key]);
    showSlider(key);
  }
  const preset = PRESETS.findIndex((p) => Object.keys(p).every((key) => p[key] === s[key]));
  $('preset').value = preset < 0 ? '' : String(preset);
  // like the window: a slider that would change nothing is not shown
  const sorting = s.rerank && installed('Rerank').length > 0;
  for (const key of ['candidates', 'search_ms']) $(key).parentElement.hidden = !sorting;
  for (const key of ['answer_passages', 'answer_around']) $(key).closest('.card').hidden = !installed('Answer').length;
  const none = el('option', t('none'));
  none.value = '';
  $('answer-model').replaceChildren(none, ...installed('Answer').map((m) => { const o = el('option', m.name); o.value = m.id; return o; }));
  $('answer-model').value = s.answer_model || '';
  $('read-how').value = s.read_with_model ? 'model' : 'file';
  $('search-models').replaceChildren(...installed('Search').map((m) => checkbox(m.name, s.search_models.includes(m.id), (on) => {
    const rest = view.settings.search_models.filter((id) => id !== m.id);
    post('/api/settings', { search_models: on ? rest.concat([m.id]) : rest });
  })));
}

const SLIDERS = ['candidates', 'search_ms', 'results', 'answer_passages', 'answer_around'];
// the same ready-made choices as in the window (PRESETS in the core)
const PRESETS = [
  { candidates: 40, search_ms: 1500, answer_passages: 3, answer_around: 1 },
  { candidates: 80, search_ms: 2300, answer_passages: 5, answer_around: 2 },
  { candidates: 160, search_ms: 6000, answer_passages: 6, answer_around: 3 },
];

function showSlider(key) {
  const v = Number($(key).value);
  $(key + '-value').textContent = key === 'search_ms' ? (v / 1000).toFixed(1) + ' s' : String(v);
}

function draw() {
  if (view.settings.language !== lang && TEXT[view.settings.language]) {
    lang = view.settings.language;
    translate();
  }
  theme();
  $('notice').hidden = !view.notice;
  $('notice-text').textContent = view.notice ? server(view.notice) : '';
  drawFilters();
  drawSearch();
  drawDocuments();
  drawModels();
  drawStats();
  // document.js may not have run yet when the first answer comes
  if (typeof doc !== 'undefined' && changed('document', [doc.id, view.public])) drawDocument();
}

let timer;
let asking = false;
async function refresh() {
  clearTimeout(timer);
  if (asking) return;
  asking = true;
  let fast = false;
  try {
    const reply = await fetch('/api/view');
    if (!reply.ok) throw new Error(reply.status);
    view = await reply.json();
    draw();
    drawQueue();
    drawMeaning();
    drawTools();
    fast = view.busy || view.search.searching || (view.search.answer && !view.search.answer.done);
  } catch (e) {
    $('notice').hidden = false;
    $('notice-text').textContent = t('lost');
  }
  asking = false;
  timer = setTimeout(refresh, fast ? 400 : 1500);
}

async function upload(files) {
  for (const file of files) {
    const line = el('p', t('uploading') + ' ' + file.name + '…', 'muted');
    $('uploads').append(line);
    let problem = null;
    if (view && file.size > view.max_upload) {
      problem = t('too_big');
    } else {
      try {
        const reply = await fetch('/api/upload?name=' + encodeURIComponent(file.name), { method: 'POST', headers: { 'X-RustyRag': '1' }, body: file });
        if (!reply.ok) problem = reply.status === 413 ? t('too_big') : reply.status === 415 ? t('bad_kind') : t('failed');
      } catch (e) {
        problem = t('failed');
      }
    }
    line.textContent = (problem || t('uploaded')) + ' ' + file.name;
    line.className = problem ? 'bad' : 'ok';
    setTimeout(() => line.remove(), problem ? 15000 : 4000);
    refresh();
  }
}

function show(page) {
  for (const s of document.querySelectorAll('section')) s.hidden = s.id !== page;
  for (const b of document.querySelectorAll('nav [data-page]')) b.classList.toggle('on', b.dataset.page === (page === 'document' ? 'search' : page));
  lookAtStats();
}

for (const b of document.querySelectorAll('nav [data-page]')) b.addEventListener('click', () => show(b.dataset.page));
$('language').addEventListener('click', () => post('/api/settings', { language: lang === 'sk' ? 'en' : 'sk' }));
$('notice-close').addEventListener('click', () => post('/api/notice'));
function search(typing) {
  clearTimeout(pause);
  if (!typing) clearTimeout(finish);
  if (!view) return;
  const models = usable().map((m) => m.id).filter((id) => !off.has(id));
  post('/api/search', { query: $('query').value, models, words: !off.has('words'), typing });
}
$('form').addEventListener('submit', (e) => { e.preventDefault(); search(false); });
// look while typing, but only once the typing pauses
let pause = 0;
let finish = 0;
$('query').addEventListener('input', () => {
  clearTimeout(pause);
  clearTimeout(finish);
  const length = $('query').value.trim().length;
  if (length >= 3 || length === 0) pause = setTimeout(() => search(true), 400);
  // no button to press: a longer pause counts as Enter (set after search(), which clears it)
  if (length >= 3) finish = setTimeout(() => search(false), 1500);
});
$('ask').addEventListener('click', () => post('/api/ask'));
$('quick-results').addEventListener('change', () => quick({ results: Number($('quick-results').value) }));
$('quick-preset').addEventListener('change', () => { if ($('quick-preset').value !== '') quick(PRESETS[Number($('quick-preset').value)]); });
$('to-settings').addEventListener('click', () => show('settings'));
// the list of ways to search closes when something else is clicked
document.addEventListener('click', (e) => { if (!$('filter-box').contains(e.target)) $('filter-box').open = false; });
$('stats-erase').addEventListener('click', async () => {
  if (!confirm(t('stats_sure'))) return;
  await post('/api/stats/forget');
  setTimeout(lookAtStats, 200);
});
$('stop').addEventListener('click', () => post('/api/stop'));
$('choose').addEventListener('click', () => $('files').click());
$('files').addEventListener('change', () => { upload([...$('files').files]); $('files').value = ''; });
// a file dropped anywhere is taken in, and never opens in place of the page
for (const type of ['dragover', 'dragleave', 'drop']) {
  document.addEventListener(type, (e) => {
    e.preventDefault();
    $('drop').classList.toggle('over', type === 'dragover');
    if (type === 'drop' && e.dataTransfer.files.length) {
      show('documents');
      upload([...e.dataTransfer.files]);
    }
  });
}
$('theme').addEventListener('change', () => post('/api/settings', { theme: Number($('theme').value) }));
for (const key of SLIDERS) {
  $(key).addEventListener('input', () => showSlider(key));
  $(key).addEventListener('change', () => post('/api/settings', { [key]: Number($(key).value) }));
}
$('preset').addEventListener('change', () => { if ($('preset').value !== '') post('/api/settings', PRESETS[Number($('preset').value)]); });
$('read-how').addEventListener('change', () => post('/api/settings', { read_with_model: $('read-how').value === 'model' }));
$('answer-model').addEventListener('change', () => post('/api/settings', { answer_model: $('answer-model').value || null }));

translate();
show('search');
fetch('/api/lang').then((r) => r.json()).then((more) => { slovak = Object.assign(slovak, more); }).catch(() => {}).finally(refresh);
