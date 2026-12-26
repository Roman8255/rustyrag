'use strict';
// The Analytics page. Loaded before page.js, whose helpers it uses once it runs.
// Text goes in with textContent only; bar sizes are set as properties, the policy forbids inline styles.

let stats = null;
let statsTimer;

const grouped = (n) => n.toLocaleString(lang === 'sk' ? 'sk-SK' : 'en-GB');
const took = (ms) => (ms < 1000 ? ms + ' ms' : (ms / 1000).toLocaleString(lang === 'sk' ? 'sk-SK' : 'en-GB', { maximumFractionDigits: 1 }) + ' s');
const day = (date) => new Date(date + 'T12:00:00').toLocaleDateString(lang === 'sk' ? 'sk-SK' : 'en-GB', { day: 'numeric', month: 'numeric' });
const share = (n, all) => Math.floor((n * 100) / Math.max(all, 1));
const fill = (key, ...values) => values.reduce((text, v) => text.replace('{}', v), t(key));

function tiles(items, cls) {
  const row = el('div', null, cls);
  row.append(...items.map(([value, label]) => {
    const tile = el('div', null, cls === 'tiles' ? 'card' : '');
    tile.append(el('strong', value), el('div', label, 'muted'));
    return tile;
  }));
  return row;
}

/** Horizontal bars of [label, amount, shown]; the number stands where its bar ends. */
function bars(rows, cls) {
  const list = el('div', null, 'bars');
  const top = Math.max(1, ...rows.map((r) => r[1]));
  for (const [label, amount, shown] of rows) {
    const track = el('span', null, 'track');
    const bar = el('span', null, 'fill' + (cls ? ' ' + cls : ''));
    bar.style.width = 'calc((100% - 9em) * ' + amount / top + ')';
    if (amount) bar.style.minWidth = '4px';
    track.append(bar, el('span', shown, 'muted'));
    list.append(el('span', label), track);
  }
  return list;
}

/** What each colour stands for, with its number and share. Parts are [label, amount, colour]. */
function legend(parts, total) {
  const list = el('div', null, 'legend');
  for (const [label, n, color] of parts) {
    const row = el('div');
    row.append(el('span', null, 'dot ' + color), el('span', label), el('span', grouped(n) + ' · ' + share(n, total) + ' %', 'muted'));
    list.append(row);
  }
  return list;
}

/** A ring cut into parts, with a number in the middle. */
function donut(parts, total, big, small) {
  const ring = el('div', null, 'donut');
  ring.setAttribute('role', 'img');
  ring.setAttribute('aria-label', big + ' ' + small);
  let from = 0;
  const slices = parts.map(([, n, color]) => {
    const at = from;
    from += (100 * n) / total;
    return 'var(--' + color + ') ' + at + '% ' + from + '%';
  });
  ring.style.background = 'conic-gradient(' + slices.join(', ') + ')';
  const hole = el('div');
  hole.append(el('strong', big), el('span', small, 'muted'));
  ring.append(hole);
  return ring;
}

/** One bar in parts. */
function stacked(parts, total) {
  const bar = el('div', null, 'stacked');
  for (const [, n, color] of parts) {
    if (!n) continue;
    const piece = el('span', null, color);
    piece.style.width = (100 * n) / total + '%';
    bar.append(piece);
  }
  return bar;
}

/** The next round number: 2, 4 or 10 times a power of ten. */
function roundUp(n) {
  for (let step = 1; ; step *= 10) {
    for (const m of [2, 4, 10]) if (n <= m * step) return m * step;
  }
}

/** Upright bars of [amount, tip], a scale on the left and names under [index, name] bars. */
function chart(values, names, said) {
  const highest = Math.max(0, ...values.map((v) => v[0]));
  const top = roundUp(highest);
  const box = el('div', null, 'chart');
  const axis = el('div', null, 'axis muted');
  axis.append(...[top, top / 2, 0].map((m) => el('span', said(m))));
  const plot = el('div', null, 'plot');
  const under = el('div', null, 'under muted');
  values.forEach(([amount, tip], i) => {
    const slot = el('div');
    slot.title = tip;
    slot.setAttribute('aria-label', tip);
    const bar = el('span');
    bar.style.height = amount ? Math.max(2, (100 * amount) / top) + '%' : '0';
    // every bar where there are few of them, else only the highest one
    if (amount && (values.length <= 14 && said === grouped || amount === highest)) bar.append(el('b', said(amount), 'muted'));
    slot.append(bar);
    plot.append(slot);
  });
  under.append(...names.map((name) => el('span', name)));
  box.append(axis, plot, el('span'), under);
  return box;
}

function card(title, ...children) {
  const box = el('div', null, 'card');
  box.append(el('h2', title), ...children);
  return box;
}

function foundCard(s) {
  const m = s.marks;
  const total = m.first + m.top5 + m.lower + m.missing;
  const parts = [];
  if (!total) {
    parts.push(el('p', t('stats_no_marks')));
  } else {
    const slices = [[t('stats_first'), m.first, 'ok'], [t('stats_second'), m.top5, 'blue'], [t('stats_lower'), m.lower, 'warn'], [t('stats_missing'), m.missing, 'bad']];
    const row = el('div', null, 'ringrow');
    row.append(donut(slices, total, share(m.first, total) + ' %', t('stats_right_first')), legend(slices, total));
    parts.push(row, el('p', fill('stats_marked', grouped(total))));
  }
  parts.push(el('p', t('stats_marks_hint'), 'muted'));
  return card(t('stats_found'), ...parts);
}

function dayCard(s) {
  if (!s.searches) return card(t('stats_per_day'), el('p', t('stats_no_searches')));
  const days = s.days.map((d) => [d.searches, day(d.date) + ': ' + grouped(d.searches) + ', ' + t('stats_usual') + ' ' + took(d.median_ms)]);
  const names = [0, Math.floor(s.days.length / 2), s.days.length - 1].map((i) => day(s.days[i].date));
  return card(t('stats_per_day'), chart(days, names, grouped));
}

function timeCard(s) {
  if (!s.searches) return card(t('stats_latest'), el('p', t('stats_no_searches')));
  return card(
    t('stats_latest'),
    chart(s.recent_ms.map((ms) => [ms, took(ms)]), s.recent_ms.length > 2 ? [t('stats_older'), t('stats_newest')] : [], took),
    el('p', fill('stats_slowest', took(s.slowest_ms), share(s.sorted, s.searches)), 'muted'),
  );
}

function firstCard(s) {
  const total = s.first_words_only + s.first_meaning_only + s.first_both;
  if (!total) return card(t('stats_first_by'), el('p', t('stats_nothing_found')));
  const slices = [[t('stats_only_words'), s.first_words_only, 'warn'], [t('stats_only_meaning'), s.first_meaning_only, 'blue'], [t('stats_both'), s.first_both, 'ok']];
  const parts = [stacked(slices, total), legend(slices, total)];
  if (s.first_models.length) {
    parts.push(el('p', t('stats_first_models'), 'muted'), bars(s.first_models.map(([id, n]) => [modelName(id), n, grouped(n)])));
  }
  return card(t('stats_first_by'), ...parts);
}

function tokenCard(s) {
  const row = (key, n) => [t(key), n, grouped(n)];
  const parts = [
    bars([row('stats_stored', s.stored_tokens), row('stats_indexed', s.indexed_tokens), row('stats_questions', s.question_tokens),
      row('stats_sorting', s.sorting_tokens), row('stats_read', s.answer_read_tokens), row('stats_written', s.answer_written_tokens)]),
    el('p', fill('stats_through', grouped(s.question_tokens + s.sorting_tokens), grouped(s.answers))),
  ];
  if (s.stored_counted < s.passages) parts.push(el('p', fill('stats_counted', grouped(s.stored_counted), grouped(s.passages)), 'muted'));
  if (s.stored_by.length) parts.push(el('p', fill('stats_split_by', s.stored_by.map(modelName).join(', ')), 'muted'));
  parts.push(el('p', t('stats_tokens_hint'), 'muted'));
  return card(t('stats_tokens'), ...parts);
}

function libraryCard(s) {
  const parts = [tiles([[grouped(s.passages), t('stats_passages')], [size(s.database_bytes), t('stats_database')], [size(s.models_bytes), t('stats_models')]], 'figures')];
  if (s.types.length) {
    parts.push(el('p', t('stats_types'), 'muted'), bars(s.types.map((f) => [f.ending ? f.ending.toUpperCase() : t('stats_other'), f.documents, grouped(f.documents) + ' · ' + size(f.bytes)])));
  }
  if (s.models.length) {
    parts.push(
      el('p', t('stats_embeddings'), 'muted'),
      bars(s.models.map((m) => [modelName(m.id), m.vectors || 0, m.vectors === null ? t('stats_unknown') : grouped(m.vectors)]), 'good'),
      ...s.models.map((m) => el('p', modelName(m.id) + ': ' + grouped(m.passages) + ' ' + t('stats_prepared') + ', ' + size(m.bytes), 'muted')),
    );
  }
  return card(t('stats_library'), ...parts);
}

function missedCard(s) {
  return card(t('stats_missed'), ...s.missed.map((q) => el('p', day(q.date) + '  ·  ' + q.question, 'text')));
}

function emptyCard() {
  const box = el('div', null, 'card empty');
  const add = el('button', t('stats_add'), 'primary');
  add.type = 'button';
  add.addEventListener('click', () => document.querySelector('nav button[data-page="documents"]').click());
  box.append(el('h2', t('stats_empty')), el('p', t('stats_empty_hint'), 'muted'), add);
  return box;
}

function pageOf(s) {
  if (!s.documents && !s.searches && !s.indexed_tokens && !(s.marks.first + s.marks.top5 + s.marks.lower + s.marks.missing)) return [emptyCard()];
  const marked = s.marks.first + s.marks.top5 + s.marks.lower + s.marks.missing;
  const grid = el('div', null, 'cards');
  grid.append(foundCard(s), dayCard(s), timeCard(s), firstCard(s), tokenCard(s), libraryCard(s));
  return [
    tiles([
      [grouped(s.documents), t('stats_documents')],
      [grouped(s.searches), t('stats_in_all')],
      [marked ? share(s.marks.first + s.marks.top5, marked) + ' %' : '–', t('stats_first_five')],
      [s.searches ? took(s.median_ms) : '–', t('stats_median')],
    ], 'tiles'),
    grid,
    ...(s.missed.length ? [missedCard(s)] : []),
  ];
}

function drawStats() {
  if (!changed('stats', [stats, view && view.models.map((m) => m.name), lang])) return;
  if (!stats || !view) {
    $('stats-body').replaceChildren(el('p', t('stats_counting'), 'muted'));
    return;
  }
  $('stats-erase').hidden = !stats.documents && !stats.searches;
  $('stats-body').replaceChildren(...pageOf(stats));
}

/** Ask only while the page is looked at: counting a large library takes a moment. */
async function lookAtStats() {
  clearTimeout(statsTimer);
  if ($('analytics').hidden) return;
  try {
    const reply = await fetch('/api/stats');
    if (reply.ok) stats = await reply.json();
  } catch (e) { /* page.js says when the server is gone */ }
  drawStats();
  statsTimer = setTimeout(lookAtStats, stats ? 2000 : 300);
}
