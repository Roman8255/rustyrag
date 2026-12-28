// One document: its text with the found passage marked, its look, and the search inside it.
// Everything from the document is put in with textContent; none of it is ever markup.
const doc = { id: 0, name: '', blocks: null, mark: null, tab: 'text', look: null, hits: null, asked: '', problem: '', back: 0 };
let docPause = 0;

async function getJson(url) {
  const reply = await fetch(url);
  const body = await reply.json().catch(() => ({}));
  if (!reply.ok) throw new Error(body.error || '');
  return body;
}

async function openDocument(hit) {
  Object.assign(doc, { id: hit.doc_id, name: hit.doc_name, blocks: null, mark: { chunk: hit.chunk_id, focus: hit.focus }, tab: 'text', look: null, hits: null, asked: '', problem: '', back: scrollY });
  $('doc-query').value = '';
  show('document');
  scrollTo(0, 0);
  drawDocument();
  try {
    const got = await getJson('/api/doc?id=' + hit.doc_id);
    if (doc.id !== hit.doc_id) return;
    doc.name = got.name;
    doc.blocks = got.blocks;
  } catch (e) {
    doc.problem = e.message ? server(e.message) : t('failed');
  }
  drawDocument();
  jump();
}

async function lookAt() {
  const id = doc.id;
  if (doc.look) return;
  doc.look = {};
  drawBody();
  try {
    const got = await getJson('/api/preview?id=' + id);
    if (doc.id !== id) return;
    doc.look = got;
  } catch (e) {
    if (doc.id !== id) return;
    doc.look = { problem: e.message ? server(e.message) : t('failed') };
  }
  drawBody();
  jump();
}

function drawDocument() {
  if (!doc.id) return;
  $('doc-name').textContent = doc.name;
  $('doc-file').hidden = !!(view && view.public) || !doc.blocks;
  $('doc-file').href = '/api/file?id=' + doc.id;
  $('doc-tools').hidden = !doc.blocks;
  for (const b of document.querySelectorAll('[data-tab]')) b.classList.toggle('on', b.dataset.tab === doc.tab);
  drawFinds();
  drawBody();
}

const squeeze = (s) => s.split(/\s+/).filter(Boolean).join(' ');

/** The text of a passage, with the sentence closest to the question marked. */
function marked(text) {
  const span = el('span', null, 'passage');
  const focus = doc.mark.focus;
  const at = focus ? text.indexOf(focus) : -1;
  if (at < 0) span.textContent = text;
  else span.append(text.slice(0, at), el('mark', focus), text.slice(at + focus.length));
  return span;
}

function textView() {
  return doc.blocks.map((b) => {
    const card = el('div', null, 'card');
    const where = [b.page ? t('page') + ' ' + b.page : null, b.label].filter(Boolean).join(', ');
    if (where) card.append(el('p', where, 'muted'));
    const p = el('p', null, 'text');
    const here = doc.mark && b.passages.find((x) => x.chunk === doc.mark.chunk);
    if (here) p.append(b.text.slice(0, here.from), marked(b.text.slice(here.from, here.to)), b.text.slice(here.to));
    else p.textContent = b.text;
    card.append(p);
    return card;
  });
}

function pieceView(piece) {
  if (piece.table) {
    const table = el('table');
    for (const row of piece.table) {
      const tr = el('tr');
      tr.append(...row.map((cell) => el('td', cell)));
      table.append(tr);
    }
    const wrap = el('div', null, 'wide');
    wrap.append(table);
    return wrap;
  }
  if (piece.picture) {
    const img = el('img');
    img.src = piece.picture;
    img.alt = '';
    return img;
  }
  const text = piece.heading ?? piece.text ?? piece.item ?? '';
  const node = el(piece.heading !== undefined ? (piece.level > 1 ? 'h3' : 'h2') : piece.item !== undefined ? 'li' : 'p', text, 'text');
  // a sentence may run over into the next paragraph
  const all = squeeze(text);
  const focus = squeeze((doc.mark && doc.mark.focus) || '');
  if (focus && (all.includes(focus) || (all.length > 30 && focus.includes(all)))) node.classList.add('found');
  return node;
}

function previewView() {
  const look = doc.look;
  if (look.problem) return [el('p', look.problem, 'bad')];
  if (look.pages) {
    const width = Math.min(1800, Math.round($('doc-body').clientWidth * (devicePixelRatio || 1)));
    return look.pages.map(([w, h], n) => {
      const img = el('img', null, 'sheet');
      // the size is known before the picture comes, so jumping to a page lands on it
      img.width = Math.round(w);
      img.height = Math.round(h);
      img.loading = 'lazy';
      img.alt = t('page') + ' ' + (n + 1);
      img.src = '/api/page?id=' + doc.id + '&n=' + n + '&w=' + width;
      return img;
    });
  }
  if (look.pieces) {
    const card = el('div', null, 'card');
    card.append(...look.pieces.map(pieceView));
    return [el('p', t('simple_look'), 'muted'), card];
  }
  return [el('p', t('opening'), 'muted')];
}

function drawBody() {
  if (doc.problem) return $('doc-body').replaceChildren(el('p', doc.problem, 'bad'));
  if (!doc.blocks) return $('doc-body').replaceChildren(el('p', t('opening'), 'muted'));
  $('doc-body').replaceChildren(...(doc.tab === 'preview' && doc.look ? previewView() : textView()));
}

/** Bring the marked place into view. */
async function jump() {
  // pictures inside a simplified look push the text down until they are read
  await Promise.all([...$('doc-body').querySelectorAll('img:not(.sheet)')].map((img) => img.decode().catch(() => {})));
  let target = null;
  if (doc.tab === 'preview' && doc.look && doc.look.pages) {
    const block = doc.blocks.find((b) => doc.mark && b.passages.some((x) => x.chunk === doc.mark.chunk));
    if (block && block.page) target = $('doc-body').querySelectorAll('img.sheet')[block.page - 1];
  } else {
    target = $('doc-body').querySelector(doc.tab === 'preview' ? '.found' : 'mark, .passage');
  }
  // below the header that stays at the top
  if (target) scrollTo({ top: scrollY + target.getBoundingClientRect().top - $('doc-head').offsetHeight - 24 });
}

function drawFinds() {
  const list = $('doc-finds');
  if (!doc.asked) return list.replaceChildren();
  if (!doc.hits) return list.replaceChildren(el('p', t('searching'), 'muted'));
  if (!doc.hits.length) return list.replaceChildren(el('p', t('nothing'), 'muted'));
  list.replaceChildren(...doc.hits.map((h) => {
    const words = h.focus || h.text;
    const line = (h.page ? t('page') + ' ' + h.page + ': ' : '') + (words.length > 140 ? words.slice(0, 140) + '…' : words);
    return button(line, () => {
      doc.mark = { chunk: h.chunk_id, focus: h.focus };
      drawBody();
      jump();
    }, doc.mark && doc.mark.chunk === h.chunk_id ? 'find primary' : 'find');
  }));
  for (const b of list.children) b.addEventListener('click', drawFinds);
}

async function findHere() {
  clearTimeout(docPause);
  const id = doc.id;
  const query = $('doc-query').value.trim();
  if (query === doc.asked) return;
  Object.assign(doc, { asked: query, hits: null });
  drawFinds();
  if (!query) return;
  const models = usable().map((m) => m.id).filter((m) => !off.has(m));
  let hits = [];
  try {
    const reply = await fetch('/api/find', { method: 'POST', headers: { 'X-RustyRag': '1', 'Content-Type': 'application/json' }, body: JSON.stringify({ doc: id, query, models, words: !off.has('words') }) });
    if (!reply.ok) throw new Error(reply.status);
    hits = (await reply.json()).hits;
  } catch (e) {
    if (doc.id === id && doc.asked === query) { doc.asked = ''; $('doc-finds').replaceChildren(el('p', t('failed'), 'bad')); }
    return;
  }
  // an answer to an older question is of no use
  if (doc.id !== id || doc.asked !== query) return;
  doc.hits = hits;
  drawFinds();
}

$('doc-back').addEventListener('click', () => { show('search'); scrollTo(0, doc.back); });
$('doc-form').addEventListener('submit', (e) => { e.preventDefault(); findHere(); });
$('doc-query').addEventListener('input', () => { clearTimeout(docPause); docPause = setTimeout(findHere, 700); });
for (const b of document.querySelectorAll('[data-tab]')) {
  b.addEventListener('click', () => {
    doc.tab = b.dataset.tab;
    drawDocument();
    if (doc.tab === 'preview' && !doc.look) lookAt();
    else jump();
  });
}
