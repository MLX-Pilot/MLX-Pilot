import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { setImmediate as settle } from 'node:timers/promises';
import { JSDOM } from 'jsdom';

const ui = file => readFileSync(new URL('../ui/' + file, import.meta.url), 'utf8');
const daemon = 'http://127.0.0.1:11435';

async function panel(t, api, lang = 'en-US') {
  const { window } = new JSDOM(ui('index.html'), { runScripts: 'outside-only', url: 'https://app.test/?lang=' + lang });
  t.after(() => window.close());
  const { document, HTMLDialogElement } = window;
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new window.Event('close'));
  };
  const streams = [];
  window.EventSource = class {
    static CLOSED = 2;
    constructor(url) { this.url = url; streams.push(this); }
    close() { this.readyState = 2; }
  };
  for (const file of ['locale-catalog.js', 'locale.js', 'notes-tasks.js']) window.eval(ui(file));
  const root = document.getElementById('notes-tasks-root');
  const open = () => window.openNotesTasks(root, api, daemon);
  if (api) await open();
  const find = selector => document.querySelector(selector);
  async function click(label) {
    const buttons = (find('dialog[open]') || root).querySelectorAll('button');
    const button = [...buttons].find(btn => btn.textContent === label);
    assert.ok(button, label);
    button.click();
    await settle();
  }
  return { window, root, streams, open, find, click };
}

test('a verified daemon delivers reminders while chat is active, before visiting Notes', async t => {
  const { window, root, streams, find } = await panel(t);
  window.__MLX_PILOT_DAEMON_URL__ = daemon;
  const health = { status: 'ok', provider: 'auto', provider_ready: true, degraded: false };
  window.fetch = async url => {
    if (url === daemon + '/health') return { status: 200, url, text: async () => JSON.stringify(health) };
    if (url === daemon + '/api/notes') return Response.json([]);
    return new Promise(() => {}); // Runtime preparation can still be in progress.
  };
  window.eval(ui('app.js'));
  await settle();
  assert.ok(find('#panel-chat.active'));
  assert.equal(root.childElementCount, 0);
  assert.equal(streams.length, 1);
  for (const title of ['Lunch', 'Review']) streams[0].onmessage({ data: JSON.stringify({ title }) });
  assert.match(find('#nt-notice').textContent, /Lunch.*Review/);
  assert.equal(find('#nt-notice').parentElement, window.document.body);
  find('[data-panel="notes-tasks"]').click();
  await settle();
  assert.match(root.textContent, /No notes yet/);
  assert.equal(streams.length, 1);
  window.dispatchEvent(new window.Event('pagehide'));
  assert.equal(streams[0].readyState, 2);
});

test('notes preserve the checklist, date, pin, color and plain text through editing and deletion', async t => {
  let notes = [];
  const mutations = [];
  const { click, find, root } = await panel(t, async (path, opts) => {
    if (!opts) return notes;
    mutations.push([opts.method, path]);
    notes = opts.body ? [{ id: 'x/y', ...JSON.parse(opts.body) }] : [];
  }, 'pt-BR');
  await click('Nova nota');
  await click('Salvar');
  assert.equal(mutations.length, 0);
  assert.match(find('dialog [role=alert]').textContent, /Adicione/);
  const form = find('.nt-dialog form').elements;
  form.title.value = '<img src=x>';
  form.content.value = '  A\nB';
  form.due.value = '2020-01-01';
  form.pinned.checked = true;
  form.color.value = '#69db7c';
  await click('Adicionar item');
  find('.nt-item [type=text]').value = 'Review';
  await click('Salvar');
  assert.equal(root.querySelector('img'), null);
  assert.match(root.textContent, /Fixada/);
  assert.match(root.textContent, /Em atraso/);
  assert.equal(notes[0].color, '#69db7c');
  await click('<img src=x>');
  assert.equal(find('[name=content]').value, '  A\nB');
  assert.equal(find('[name=due]').value, '2020-01-01');
  find('.nt-item [type=checkbox]').checked = true;
  await click('Salvar');
  assert.deepEqual(notes[0].checklist, [{ done: true, text: 'Review' }]);
  assert.doesNotMatch(root.textContent, /Em atraso/);
  await click('Excluir');
  await click('Cancelar');
  assert.equal(notes.length, 1);
  await click('Excluir');
  await click('Excluir');
  assert.deepEqual(mutations, [['POST', '/api/notes'], ['PUT', '/api/notes/x%2Fy'], ['DELETE', '/api/notes/x%2Fy']]);
});

test('schedule fields send only the selected time format and use local reminders', async t => {
  const rows = [];
  const { click, find, window } = await panel(t, async (path, opts) => {
    if (!opts) return [];
    assert.equal(path, '/scheduler/tasks');
    assert.equal(opts.method, 'POST');
    rows.push(JSON.parse(opts.body));
  });
  await click('Scheduled tasks');
  for (const [kind, value] of [['once', '2030-11-30T08:15'], ['interval', '180'], ['cron', '0 30 7 * * *']]) {
    await click('New task');
    const fields = find('.nt-dialog form').elements;
    fields.taskName.value = 'Plan';
    fields.message.value = 'Check notes';
    fields.kind.value = kind;
    fields.kind.dispatchEvent(new window.Event('change'));
    fields[kind].value = value;
    await click('Create');
  }
  assert.deepEqual(rows, [
    { schedule_kind: 'once', run_at: new Date('2030-11-30T08:15').toISOString() },
    { schedule_kind: 'interval', interval_secs: 180 },
    { schedule_kind: 'cron', cron_expr: '0 30 7 * * *' },
  ].map(schedule => ({ name: 'Plan', ...schedule, job_kind: 'generic', enabled: true,
    action_type: 'builtin', payload_json: JSON.stringify({ message: 'Check notes' }) })));
});

test('task controls run, pause, resume, show history safely and delete after confirmation', async t => {
  const calls = [];
  const task = { name: 'Plan', id: 'a', enabled: true, schedule_kind: 'interval', interval_secs: 300 };
  const { root, click } = await panel(t, async (path, opts) => {
    if (path === '/api/notes') return [];
    if (path === '/scheduler/tasks') return [task];
    calls.push([path, opts?.method, opts?.body]);
    if (path.endsWith('/pause')) task.paused = true;
    if (path.endsWith('/history')) return { runs: [{ status: 'success', started_at: '2026-04-03T10:00:00Z', output: '<img src=x>' }] };
  });
  await click('Scheduled tasks');
  await click('Run now');
  await click('Pause');
  await click('Resume');
  await click('History');
  assert.match(root.textContent, /<img src=x>/);
  assert.equal(root.querySelector('img'), null);
  await click('Delete');
  await click('Delete');
  assert.deepEqual(calls, [
    ['/api/tasks/a/run-now', 'POST', '{}'], ['/api/tasks/a/pause', 'POST', undefined],
    ['/api/tasks/a/resume', 'POST', undefined], ['/api/tasks/a/history', undefined, undefined],
    ['/scheduler/tasks/a', 'DELETE', undefined],
  ]);
});

test('the panel reports read errors, preserves an unsaved note and reuses the notification stream', async t => {
  let offline = true;
  const { window, root, open, streams, click, find } = await panel(t, async (_, opts) => {
    if (offline || opts) throw new Error('Offline');
    return [];
  });
  assert.match(root.textContent, /Offline/);
  offline = false;
  await click('Retry');
  assert.match(root.textContent, /No notes yet/);
  await open();
  assert.equal(streams.length, 1);
  assert.equal(streams[0].url, daemon + '/api/toast/stream');
  streams[0].onmessage({ data: JSON.stringify({ title: '<b>Title</b>', message: 'Test' }) });
  assert.equal(find('#nt-notice').textContent, '<b>Title</b> · Test');
  assert.equal(find('#nt-notice b'), null);
  await click('New note');
  find('[name=content]').value = 'Keep this';
  await click('Save');
  assert.match(find('dialog [role=alert]').textContent, /Offline/);
  assert.equal(find('[name=content]').value, 'Keep this');
  window.dispatchEvent(new window.Event('pagehide'));
  assert.equal(streams[0].readyState, 2);
});
