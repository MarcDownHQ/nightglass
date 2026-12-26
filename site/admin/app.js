const $ = selector => document.querySelector(selector);
const token = location.hash.slice(1) || sessionStorage.getItem('session');
if (token) sessionStorage.setItem('session', token);
history.replaceState(null, '', '/');

let data;
let view = 'licenses';
let page = 0;
const size = 25;
const date = seconds => new Date(seconds * 1000).toISOString().slice(0, 10);
const time = seconds => seconds ? new Date(seconds * 1000).toLocaleString() : '—';
const sum = (rows, field) => rows.reduce((total, row) => total + row[field], 0);
const percent = (n, d) => d ? (100 * n / d).toFixed(1) + '%' : '—';
const money = (currency, minor) => {
  if (minor === null) return 'Pending';
  const format = new Intl.NumberFormat(undefined, { style: 'currency', currency });
  return format.format(minor / 10 ** format.resolvedOptions().maximumFractionDigits);
};

async function request(path, body = '') {
  const response = await fetch(path, { method: 'POST', headers: { Authorization: 'Bearer ' + token }, body });
  if (!response.ok) throw Error(String(response.status));
  return response.json();
}

function element(tag, value) {
  const el = document.createElement(tag);
  if (value !== undefined) el.textContent = value;
  return el;
}

function stats(container, values) {
  container.replaceChildren(...Object.entries(values).map(([label, count]) => {
    const item = element('div');
    item.append(element('dt', label), element('dd', count));
    return item;
  }));
}

function drawTrials() {
  const chart = $('#chart');
  const days = Array.from({ length: 30 }, (_, i) => date(data.at - (29 - i) * 86400));
  const counts = new Map(data.trials.map(t => [t.day, t.started]));
  const peak = Math.max(1, ...days.map(day => counts.get(day) || 0));
  const caption = days.reduce((n, d) => n + (counts.get(d) || 0), 0) + ' starts';
  $('#first').textContent = days[0];
  $('#hover').textContent = caption;
  chart.replaceChildren();
  for (const day of days) {
    const count = counts.get(day) || 0;
    const bar = element('button');
    bar.setAttribute('aria-label', day + ' · ' + count + ' starts');
    bar.onmouseenter = bar.onfocus = () => { $('#hover').textContent = bar.ariaLabel; };
    bar.onmouseleave = bar.onblur = () => { $('#hover').textContent = caption; };
    if (!count) bar.tabIndex = -1;
    bar.onclick = () => {
      selectView('trials');
      page = Math.max(0, Math.floor(data.trials.findIndex(t => t.day === day) / size));
      renderRows();
      $('nav').scrollIntoView();
    };
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    const rect = document.createElementNS(svg.namespaceURI, 'rect');
    const height = count ? Math.max(3, count * 100 / peak) : 0;
    rect.setAttribute('width', '100%');
    rect.setAttribute('y', (100 - height) + '%');
    rect.setAttribute('height', height + '%');
    rect.setAttribute('rx', '3');
    svg.append(rect);
    bar.append(svg);
    chart.append(bar);
  }
  const total = field => sum(data.trials, field);
  stats($('#trials'), { Started: total('started'), Running: total('running'), Unlocked: total('unlocked'), 'Expired without key': total('expired') });
  const resolved = total('expired') + total('unlocked');
  const rates = resolved ? percent(total('expired'), resolved) + ' trial drop-off · ' +
    percent(total('unlocked'), resolved) + ' unlocked among resolved trials. ' : '';
  $('#note').textContent = rates + 'Counts include gifts. A fresh installation can count again.' +
    (total('unknown') ? ' Earlier outcomes unknown for ' + total('unknown') + ' trials.' : '');
}

function drawMoney() {
  const box = $('#money');
  box.replaceChildren();
  if (!data.orders) {
    box.append(element('p', 'Paddle unavailable. Check the read-only API key and refresh.'));
    return;
  }
  if (!data.orders.length) box.append(element('p', 'No completed orders yet.'));
  for (const [currency, rows] of Object.entries(Object.groupBy(data.orders, o => o.currency))) {
    const net = rows.some(o => o.earned === null) ? null : sum(rows, 'earned');
    const amount = field => money(currency, sum(rows, field));
    const total = element('div', currency + ' · ' + money(currency, net));
    total.className = 'total';
    const list = element('dl');
    stats(list, { Orders: rows.length, Gross: amount('gross'), Refunds: amount('refunded'), Credits: amount('credits'), Chargebacks: amount('chargebacks') });
    box.append(total, list);
  }
}

function giftButton(id) {
  const button = element('button', id);
  button.className = 'link';
  button.title = 'Retrieve gift key';
  button.onclick = () => openGift(id);
  return button;
}

function records() {
  if (view === 'trials') return {
    headings: ['Start date (UTC)', 'Started', 'Running', 'Unlocked', 'Expired without key', 'Unknown'],
    rows: data.trials, cells: t => [t.day, t.started, t.running, t.unlocked, t.expired, t.unknown],
    scope: 'Seven days per installation. Older versions counted devices. Unlocked means a key was activated for that trial, even if later revoked. Store-only purchases are invisible here.',
    empty: 'No trials have started yet.',
  };
  if (view === 'orders') return {
    headings: ['Transaction', 'Currency', 'Gross', 'Refunds', 'Credits', 'Chargebacks', 'Earnings'],
    rows: data.orders ?? [], cells: o => [o.id, o.currency, ...['gross', 'refunded', 'credits', 'chargebacks', 'earned'].map(k => money(o.currency, o[k]))],
    scope: 'Approved adjustments only. Net earnings are in the original transaction currency. Actual payouts may differ.',
    empty: data.orders ? 'No completed orders yet.' : 'Paddle unavailable.',
  };
  const filter = $('#search').value.toLowerCase().trim();
  const provider = $('#provider').value.toLowerCase();
  const state = l => l.revoked ? 'Revoked' : 'Active';
  const orders = new Map(data.orders?.map(o => [o.id, o]));
  return {
    headings: ['Label or reference', 'Provider', 'State', 'Issued', 'Last order check', 'Email', 'Refunds'],
    rows: data.licenses.filter(l => (!provider || provider === l.provider) && l.id.toLowerCase().includes(filter)
      && (!$('#state').value || $('#state').value === state(l))),
    cells: l => {
      const o = l.provider === 'paddle' && orders.get(l.id);
      return [l.provider === 'gift' && !l.revoked ? giftButton(l.id) : l.id, l.provider, state(l),
        time(l.created), time(l.checked), l.provider === 'paddle' ? (l.sent ? 'Sent' : 'Unsent') : '—',
        o ? money(o.currency, o.refunded) : '—'];
    },
    scope: 'State is the last recorded license status. Refunds can precede revocation. A check verifies an order, not viewing activity. Store rows appear only after a key is issued.',
    empty: data.licenses.length ? 'No matching licenses. Try a different filter.' : 'No licenses yet. Create a gift or wait for the first order.',
  };
}

function renderRows() {
  const { rows, headings, cells, scope, empty } = records();
  page = Math.max(0, Math.min(page, Math.ceil(rows.length / size) - 1));
  const start = page * size;
  const header = element('tr');
  header.append(...headings.map(h => element('th', h)));
  $('thead').replaceChildren(header);
  $('tbody').replaceChildren(...rows.slice(start, start + size).map(row => {
    const tr = element('tr');
    for (const value of cells(row)) {
      const cell = element('td');
      cell.append(value);
      tr.append(cell);
    }
    return tr;
  }));
  $('#filters').hidden = view !== 'licenses';
  $('#scope').textContent = scope;
  $('#empty').textContent = rows.length ? '' : empty;
  $('#pages').hidden = rows.length <= size;
  $('#count').textContent = (start + 1) + '–' + Math.min(rows.length, start + size) + ' of ' + rows.length;
  $('#back').disabled = page === 0;
  $('#next').disabled = start + size >= rows.length;
}

function selectView(name) {
  view = name;
  page = 0;
  for (const button of document.querySelectorAll('nav button')) button.ariaPressed = String(button.dataset.view === name);
  renderRows();
}

let generation = 0;
async function refresh() {
  const current = ++generation;
  $('#refresh').disabled = true;
  $('#sync').textContent = 'Loading live data…';
  $('#error').hidden = true;
  try {
    const report = await request('/snapshot');
    if (current !== generation) return;
    data = report;
    const active = data.licenses.filter(l => !l.revoked);
    const gifts = active.filter(l => l.provider === 'gift').length;
    const revoked = data.licenses.length - active.length;
    stats($('#access'), { 'Active licenses': active.length, 'Active gifts': gifts, Revoked: revoked, 'Revoked share': percent(revoked, data.licenses.length) });
    drawTrials();
    drawMoney();
    renderRows();
    $('#report').hidden = false;
    $('#sync').textContent = 'Live · ' + time(data.at);
  } catch (error) {
    if (current !== generation) return;
    $('#sync').textContent = data ? 'Last loaded · ' + time(data.at) : 'Offline';
    $('#error').textContent = error.message === '403' ? 'Open the private link printed by mise run admin.' :
      'Could not load live data. Check Wrangler sign-in and D1 migrations, then refresh.';
    $('#error').hidden = false;
  } finally {
    if (current === generation) {
      $('#refresh').disabled = false;
      $('#new').disabled = !data;
    }
  }
}

const dialog = $('dialog');
function openGift(label) {
  $('#label').value = label;
  $('#label').readOnly = !!label;
  $('#create').textContent = label ? 'Retrieve key' : 'Create key';
  $('#gift-error').textContent = '';
  $('#copy').textContent = 'Copy key';
  $('#result').hidden = true;
  $('#create').hidden = false;
  dialog.showModal();
}
$('form').onsubmit = async event => {
  event.preventDefault();
  $('#create').disabled = $('#close').disabled = $('#label').disabled = true;
  $('#gift-error').textContent = '';
  try {
    const result = await request($('#label').readOnly ? '/retrieve' : '/gift', $('#label').value);
    $('#key').textContent = result.key;
    $('#result').hidden = false;
    $('#create').hidden = true;
    $('#copy').focus();
    if (!$('#label').readOnly) void refresh();
  } catch (error) {
    $('#gift-error').textContent = error.message === '409' ? 'Label unavailable. Select an active gift in the list to retrieve its key.' :
      'Could not confirm the gift. Refresh and check the label before retrying.';
  } finally {
    $('#create').disabled = $('#close').disabled = false;
    $('#label').disabled = !$('#result').hidden;
  }
};
dialog.oncancel = e => { if ($('#close').disabled) e.preventDefault(); };
dialog.onclose = () => { $('#key').textContent = ''; $('#label').disabled = false; };
$('#copy').onclick = async () => {
  try {
    await navigator.clipboard.writeText($('#key').textContent);
    $('#copy').textContent = 'Copied';
  } catch { $('#copy').textContent = 'Select and copy the key above'; }
};
$('#close').onclick = () => dialog.close();
$('#new').onclick = () => openGift('');
$('#refresh').onclick = refresh;
for (const button of document.querySelectorAll('nav button')) button.onclick = () => selectView(button.dataset.view);
$('#filters').oninput = () => selectView('licenses');
$('#back').onclick = () => { page--; renderRows(); };
$('#next').onclick = () => { page++; renderRows(); };
refresh();
