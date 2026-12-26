'use strict';
// Every text from the server or a document goes in with textContent, never as markup.

const TEXT = {
  sk: {
    local: 'Všetko ostáva v tomto počítači.', search: 'Hľadať', documents: 'Dokumenty', models: 'Modely', settings: 'Nastavenia',
    ask_here: 'Čo hľadáte? Napríklad: výpovedná lehota', search_by: 'Hľadať podľa:', words: 'presných slov', searching: 'Hľadám…',
    nothing: 'Nič sa nenašlo. Skúste iné slová.', partial: 'Niektoré modely ešte pripravujú dokumenty, výsledky nemusia byť úplné: ',
    answer: 'Odpoveď', ask: 'Napísať odpoveď', stop: 'Zastaviť', page: 'strana', found: 'našlo',
    drop_here: 'Sem pretiahnite súbory', kinds: 'PDF, Word, Excel, CSV a textové súbory', choose: 'Vybrať súbory',
    uploading: 'Nahrávam', uploaded: 'Nahraté', too_big: 'Súbor je príliš veľký.', bad_kind: 'Tento druh súboru sa nedá čítať.', failed: 'Nepodarilo sa.',
    empty: 'Zatiaľ tu nie sú žiadne dokumenty.', remove: 'Odstrániť', retry: 'Skúsiť znova', sure: 'Naozaj odstrániť?',
    waiting: 'Čaká', reading: 'Číta sa', preparing: 'Pripravuje sa', ready: 'Pripravený',
    no_text: 'Neobsahuje text (sken alebo obrázok).', missing: 'Súbor chýba.', unreadable: 'Nedá sa otvoriť (heslo alebo poškodený súbor).',
    models_hint: 'Modely sa stiahnu raz a potom fungujú bez internetu.', download: 'Stiahnuť', cancel: 'Zrušiť', installed: 'Stiahnutý',
    recommended: 'Odporúčaný', search_kind: 'vyhľadávanie', rerank_kind: 'poradie', 'Starting the model': 'Spúšťam model', 'Turning your question into numbers (embedding)': 'Prevádzam otázku na čísla (embedding)', 'Searching the library': 'Hľadám v databáze', 'Reading the best finds again': 'Ešte raz čítam najlepšie nálezy', queue_title: 'Pripravené súbory:', queue_now: 'Teraz:', queue_next: 'Potom:', answer_kind: 'odpovede',
    theme: 'Vzhľad', system: 'Podľa systému', light: 'Svetlý', dark: 'Tmavý', results: 'Počet výsledkov',
    answer_model: 'Model na odpovede', none: 'žiadny', search_models: 'Modely na vyhľadávanie', lost: 'Spojenie so serverom sa prerušilo.',
  },
  en: {
    local: 'Everything stays on this computer.', search: 'Search', documents: 'Documents', models: 'Models', settings: 'Settings',
    ask_here: 'What are you looking for? For example: notice period', search_by: 'Search by:', words: 'exact words', searching: 'Searching…',
    nothing: 'Nothing found. Try other words.', partial: 'Some models are still preparing documents, results may be incomplete: ',
    answer: 'Answer', ask: 'Write an answer', stop: 'Stop', page: 'page', found: 'found by',
    drop_here: 'Drop files here', kinds: 'PDF, Word, Excel, CSV and text files', choose: 'Choose files',
    uploading: 'Uploading', uploaded: 'Uploaded', too_big: 'The file is too big.', bad_kind: 'This kind of file cannot be read.', failed: 'That did not work.',
    empty: 'There are no documents yet.', remove: 'Remove', retry: 'Try again', sure: 'Really remove?',
    waiting: 'Waiting', reading: 'Reading', preparing: 'Preparing', ready: 'Ready',
    no_text: 'No text inside (a scan or picture).', missing: 'The file is missing.', unreadable: 'Cannot be opened (password or damaged).',
    models_hint: 'Models are downloaded once and then work without internet.', download: 'Download', cancel: 'Cancel', installed: 'Downloaded',
    recommended: 'Recommended', search_kind: 'search', rerank_kind: 'order', 'Starting the model': 'Starting the model', 'Turning your question into numbers (embedding)': 'Turning your question into numbers (embedding)', 'Searching the library': 'Searching the library', 'Reading the best finds again': 'Reading the best finds again', queue_title: 'Files ready:', queue_now: 'Now:', queue_next: 'Next:', answer_kind: 'answers',
    theme: 'Appearance', system: 'As the system', light: 'Light', dark: 'Dark', results: 'Number of results',
    answer_model: 'Model for answers', none: 'none', search_models: 'Models for search', lost: 'The connection to the server was lost.',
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

function drawFilters() {
  const list = usable().map((m) => [m.id, m.name]).concat([['words', t('words')]]);
  if (!changed('filters', list)) return;
  $('filters').replaceChildren(...list.map(([id, name]) => checkbox(name, !off.has(id), (on) => (on ? off.delete(id) : off.add(id)))));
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
  else if (s.query && s.hits.length === 0) status = t('nothing');
  else if (s.partial.length) status = t('partial') + s.partial.map(modelName).join(', ');
  $('status').textContent = status;
  $('step').hidden = !(s.searching && s.step);
  if (s.step) $('step').value = s.step.fraction;

  const writer = view.models.some((m) => m.id === view.settings.answer_model && m.installed);
  const a = s.answer;
  $('answer').hidden = !(a || (writer && s.hits.length));
  $('answer-text').textContent = a ? a.text + (a.done ? '' : ' …') : '';
  $('answer-error').textContent = a && a.error ? t('failed') + ' ' + a.error : '';
  $('ask').hidden = !!a && !a.done;
  $('stop').hidden = !a || a.done;

  if (!changed('hits', [s.hits, s.hits.map((h) => h.found_by.map(modelName))])) return;
  $('hits').replaceChildren(...s.hits.map((h, i) => {
    const card = el('article', null, 'card');
    const head = el('div', null, 'row');
    const where = [h.page ? t('page') + ' ' + h.page : null, h.label].filter(Boolean).join(', ');
    head.append(el('strong', '[' + (i + 1) + '] ' + h.doc_name, 'grow'), el('span', where, 'muted'));
    const by = el('div', null, 'row');
    by.append(el('span', t('found'), 'muted'), ...h.found_by.map((id) => el('span', modelName(id), 'badge')));
    card.append(head, el('p', h.text, 'text'), by);
    return card;
  }));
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
      row.append(name, el('span', t(m.kind === 'Search' ? 'search_kind' : m.kind === 'Rerank' ? 'rerank_kind' : 'answer_kind'), 'badge'), el('span', m.size_mb + ' MB', 'muted'));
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
  if (!changed('settings', [s, installed('Search'), installed('Answer')])) return;
  $('theme').value = String(s.theme);
  if (![...$('results').options].some((o) => o.value === String(s.results))) $('results').append(el('option', String(s.results)));
  $('results').value = String(s.results);
  const none = el('option', t('none'));
  none.value = '';
  $('answer-model').replaceChildren(none, ...installed('Answer').map((m) => { const o = el('option', m.name); o.value = m.id; return o; }));
  $('answer-model').value = s.answer_model || '';
  $('search-models').replaceChildren(...installed('Search').map((m) => checkbox(m.name, s.search_models.includes(m.id), (on) => {
    const rest = view.settings.search_models.filter((id) => id !== m.id);
    post('/api/settings', { search_models: on ? rest.concat([m.id]) : rest });
  })));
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
  for (const b of document.querySelectorAll('nav [data-page]')) b.classList.toggle('on', b.dataset.page === page);
}

for (const b of document.querySelectorAll('nav [data-page]')) b.addEventListener('click', () => show(b.dataset.page));
$('language').addEventListener('click', () => post('/api/settings', { language: lang === 'sk' ? 'en' : 'sk' }));
$('notice-close').addEventListener('click', () => post('/api/notice'));
function search(typing) {
  clearTimeout(pause);
  if (!view) return;
  const models = usable().map((m) => m.id).filter((id) => !off.has(id));
  post('/api/search', { query: $('query').value, models, words: !off.has('words'), typing });
}
$('form').addEventListener('submit', (e) => { e.preventDefault(); search(false); });
// look while typing, but only once the typing pauses
let pause = 0;
$('query').addEventListener('input', () => {
  clearTimeout(pause);
  const length = $('query').value.trim().length;
  if (length >= 3 || length === 0) pause = setTimeout(() => search(true), 400);
});
$('ask').addEventListener('click', () => post('/api/ask'));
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
$('results').addEventListener('change', () => post('/api/settings', { results: Number($('results').value) }));
$('answer-model').addEventListener('change', () => post('/api/settings', { answer_model: $('answer-model').value || null }));

translate();
show('search');
fetch('/api/lang').then((r) => r.json()).then((more) => { slovak = Object.assign(slovak, more); }).catch(() => {}).finally(refresh);
