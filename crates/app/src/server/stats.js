'use strict';
// The Analytics page. Loaded before page.js, whose helpers it uses once it runs.
// Text goes in with textContent only; bar sizes are set as properties, the policy forbids style="".

let stats = null;
let statsTimer;

const grouped = (n) => n.toLocaleString(lang === 'sk' ? 'sk-SK' : 'en-GB');
const estimate = (n) => '≈ ' + grouped(n);
const took = (ms) => (ms < 1000 ? ms + ' ms' : (ms / 1000).toLocaleString(lang === 'sk' ? 'sk-SK' : 'en-GB', { maximumFractionDigits: 1 }) + ' s');
const day = (date) => new Date(date + 'T12:00:00').toLocaleDateString(lang === 'sk' ? 'sk-SK' : 'en-GB', { day: 'numeric', month: 'numeric' });
const share = (n, all) => Math.floor((n * 100) / Math.max(all, 1));

function tiles(items) {
  const row = el('div', null, 'tiles');
  row.append(...items.map(([value, label]) => {
    const tile = el('div');
    tile.append(el('strong', value), el('div', label, 'muted'));
    return tile;
  }));
  return row;
}

/** Horizontal bars of [label, amount, shown], against the largest or against `most`. */
function bars(rows, most, cls) {
  const list = el('div', null, 'bars');
  const top = most || Math.max(1, ...rows.map((r) => r[1]));
  for (const [label, amount, shown] of rows) {
    const track = el('span', null, 'track');
    const fill = el('span', null, 'fill' + (cls ? ' ' + cls : ''));
    fill.style.width = (100 * amount) / top + '%';
    track.append(fill);
    const row = el('div', null, 'bar');
    row.append(el('span', label), track, el('span', shown, 'muted'));
    list.append(row);
  }
  return list;
}

/** Upright bars of [amount, tip], with the two ends named under them. */
function columns(values, first, last) {
  const box = el('div');
  const chart = el('div', null, 'columns');
  const top = Math.max(1, ...values.map((v) => v[0]));
  for (const [amount, tip] of values) {
    const slot = el('span');
    slot.title = tip;
    slot.setAttribute('aria-label', tip);
    const fill = el('span');
    fill.style.height = (amount ? Math.max(3, (100 * amount) / top) : 0) + '%';
    slot.append(fill);
    chart.append(slot);
  }
  const ends = el('div', null, 'ends muted');
  ends.append(el('span', first), el('span', last));
  box.append(chart, ends);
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
  const parts = [el('p', t('stats_marks_hint'), 'muted')];
  if (!total) {
    parts.push(el('p', t('stats_no_marks')));
  } else {
    const row = (key, n) => [t(key), n, grouped(n) + ' (' + share(n, total) + ' %)'];
    parts.push(
      tiles([[share(m.first, total) + ' %', t('stats_right_first')], [share(m.first + m.top5, total) + ' %', t('stats_first_five')], [grouped(total), t('stats_marked')]]),
      bars([row('stats_first', m.first), row('stats_second', m.top5), row('stats_lower', m.lower)], total, 'good'),
      bars([row('stats_missing', m.missing)], total, 'poor'),
    );
    if (s.missed.length) {
      parts.push(el('h2', t('stats_missed')), ...s.missed.map((q) => el('p', day(q.date) + '  ·  ' + q.question, 'text')));
    }
  }
  return card(t('stats_found'), ...parts);
}

function searchCard(s) {
  if (!s.searches) return card(t('stats_searches'), el('p', t('stats_no_searches')));
  const count = (key, n) => [t(key), n, grouped(n)];
  const days = s.days.map((d) => [d.searches, day(d.date) + ': ' + grouped(d.searches) + ', ' + t('stats_usual') + ' ' + took(d.median_ms)]);
  const parts = [
    tiles([[grouped(s.searches), t('stats_in_all')], [took(s.median_ms), t('stats_median')], [took(s.slowest_ms), t('stats_slowest')], [share(s.sorted, s.searches) + ' %', t('stats_sorted')]]),
    el('p', t('stats_per_day'), 'muted'),
    columns(days, day(s.days[0].date), day(s.days[s.days.length - 1].date)),
    el('p', t('stats_latest'), 'muted'),
    columns(s.recent_ms.map((ms) => [ms, took(ms)]), t('stats_older'), t('stats_newest')),
    el('h2', t('stats_first_by')),
    bars([count('stats_only_words', s.first_words_only), count('stats_only_meaning', s.first_meaning_only), count('stats_both', s.first_both)]),
  ];
  if (s.first_models.length) {
    parts.push(el('p', t('stats_first_models'), 'muted'), bars(s.first_models.map(([id, n]) => [modelName(id), n, grouped(n)])));
  }
  return card(t('stats_searches'), ...parts);
}

function libraryCard(s) {
  const parts = [tiles([[grouped(s.documents), t('stats_documents')], [grouped(s.passages), t('stats_passages')], [size(s.database_bytes), t('stats_database')], [size(s.models_bytes), t('stats_models')]])];
  if (s.types.length) {
    parts.push(el('p', t('stats_types'), 'muted'), bars(s.types.map((f) => [f.ending ? f.ending.toUpperCase() : t('stats_other'), f.documents, grouped(f.documents) + ' · ' + size(f.bytes)])));
  }
  if (s.models.length) {
    parts.push(
      el('p', t('stats_embeddings'), 'muted'),
      bars(s.models.map((m) => [modelName(m.id), m.vectors || 0, m.vectors === null ? t('stats_unknown') : grouped(m.vectors)])),
      ...s.models.map((m) => el('p', modelName(m.id) + ': ' + grouped(m.passages) + ' ' + t('stats_prepared') + ', ' + size(m.bytes), 'muted')),
    );
  }
  return card(t('stats_library'), ...parts);
}

function tokenCard(s) {
  const row = (key, n) => [t(key), n, estimate(n)];
  return card(
    t('stats_tokens'),
    el('p', t('stats_tokens_hint'), 'muted'),
    bars([row('stats_stored', s.stored_tokens), row('stats_indexed', s.indexed_tokens), row('stats_questions', s.question_tokens),
      row('stats_sorting', s.sorting_tokens), row('stats_read', s.answer_read_tokens), row('stats_written', s.answer_written_tokens)]),
    el('p', t('stats_through') + ' ' + estimate(s.question_tokens + s.sorting_tokens) + '. ' + t('stats_answers') + ' ' + grouped(s.answers) + '.'),
  );
}

function drawStats() {
  if (!changed('stats', [stats, view && view.models.map((m) => m.name)])) return;
  if (!stats || !view) {
    $('stats-body').replaceChildren(el('p', t('stats_counting'), 'muted'));
    return;
  }
  $('stats-body').replaceChildren(foundCard(stats), searchCard(stats), libraryCard(stats), tokenCard(stats));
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
