(() => {
  const t = window.MLXPilotLocale?.createTranslator('notesTasks', {
    'Notes & Tasks': 'Notas e tarefas', 'Notes': 'Notas', 'Scheduled tasks': 'Tarefas agendadas',
    'New note': 'Nova nota', 'Edit note': 'Editar nota', 'New task': 'Nova tarefa',
    'No notes yet.': 'Nenhuma nota ainda.', 'No scheduled tasks.': 'Nenhuma tarefa agendada.',
    'Title': 'Título', 'Content': 'Conteúdo', 'Untitled': 'Sem título', 'Color': 'Cor',
    'Default': 'Padrão', 'Red': 'Vermelho', 'Orange': 'Laranja', 'Yellow': 'Amarelo',
    'Green': 'Verde', 'Cyan': 'Ciano', 'Blue': 'Azul', 'Purple': 'Roxo', 'Pink': 'Rosa',
    'Due date': 'Vencimento', 'Overdue': 'Em atraso', 'Pin note': 'Fixar nota', 'Pinned': 'Fixada',
    'Checklist': 'Lista de itens', 'Add item': 'Adicionar item', 'Done': 'Concluído',
    'Remove item': 'Remover item', 'Item': 'Item', 'Cancel': 'Cancelar', 'Save': 'Salvar',
    'Add a title, text or checklist item.': 'Adicione um título, texto ou item.',
    'Create': 'Criar', 'Delete': 'Excluir', 'Delete note?': 'Excluir nota?', 'Delete task?': 'Excluir tarefa?',
    'Name': 'Nome', 'Reminder message': 'Mensagem do lembrete', 'Schedule': 'Agendamento',
    'Once': 'Uma vez', 'Interval': 'Intervalo', 'Local date and time': 'Data e hora locais',
    'Interval in seconds': 'Intervalo em segundos', 'Cron with seconds (UTC)': 'Cron com segundos (UTC)',
    'Run now': 'Executar agora', 'Pause': 'Pausar', 'Resume': 'Retomar', 'Paused': 'Pausada',
    'Inactive': 'Inativa', 'History': 'Histórico', 'No runs yet.': 'Nenhuma execução ainda.',
    'The app checks for reminders every 30 seconds while open.': 'O aplicativo verifica os lembretes a cada 30 segundos enquanto está aberto.',
    'Loading…': 'Carregando…', 'Retry': 'Tentar novamente', 'Task started': 'Tarefa iniciada',
    'success': 'Sucesso', 'running': 'Em execução', 'error': 'Erro', 'cancelled': 'Cancelada',
  }) ?? (value => value);
  const colors = { Default: '', Red: '#ff6b6b', Orange: '#ffa94d', Yellow: '#ffd43b', Green: '#69db7c',
    Cyan: '#39d0d8', Blue: '#74c0fc', Purple: '#b197fc', Pink: '#f783ac' };
  const dateTime = value => new Date(value).toLocaleString(document.documentElement.lang);

  function element(tag, text, className = '') {
    const node = document.createElement(tag);
    node.className = className;
    node.textContent = text;
    return node;
  }

  function button(label, action, style = 'ghost sm') {
    const node = element('button', t(label), 'wave1-btn ' + style);
    node.type = 'button';
    node.onclick = action;
    return node;
  }

  let stream;
  window.listenTaskReminders = function (base) {
    if (!window.EventSource || !base) return;
    try {
      const endpoint = new URL(base.replace(/\/+$/, '') + '/api/toast/stream');
      if (!['http:', 'https:'].includes(endpoint.protocol) || endpoint.username || endpoint.password) return;
      if (stream?.url === endpoint.href && stream.readyState !== EventSource.CLOSED) return;
      stream?.close();
      stream = new EventSource(endpoint.href);
    } catch { return; } // Notification support must not block daemon startup.
    stream.onmessage = event => {
      let data;
      try { data = JSON.parse(event.data); } catch { return; }
      if (!data?.title && !data?.message) return;
      let stack = document.getElementById('nt-notice');
      if (!stack) {
        stack = element('div', '');
        stack.setAttribute('role', 'status');
        stack.id = 'nt-notice';
        document.body.append(stack);
      }
      const notice = element('div', [data.title, data.message].filter(Boolean).join(' · '), 'wave1-toast show');
      notice.classList.toggle('error', data.kind === 'error');
      stack.append(notice);
      setTimeout(() => notice.remove(), 6000);
    };
  };
  window.addEventListener('pagehide', () => stream?.close());

  function editor(title, fields, submitLabel, save) {
    const dialog = document.createElement('dialog');
    dialog.className = 'wave1-modal nt-dialog';
    dialog.setAttribute('aria-label', t(title));
    const form = document.createElement('form');
    // Only fixed field markup goes here. Note text and reminder names use DOM properties.
    form.innerHTML = fields;
    const error = element('div', '', 'nt-error');
    error.setAttribute('role', 'alert');
    const footer = element('div', '', 'mfoot');
    const cancel = button('Cancel', () => dialog.close(), 'ghost');
    const submit = element('button', t(submitLabel), 'wave1-btn' + (submitLabel === 'Delete' ? ' danger' : ''));
    footer.append(cancel, submit);
    form.append(error, footer);
    dialog.append(element('h3', t(title)), form);
    document.getElementById('wave1-modal-root').append(dialog);
    dialog.onclose = () => dialog.remove();
    dialog.oncancel = event => { if (submit.disabled) event.preventDefault(); };
    form.onsubmit = async event => {
      event.preventDefault();
      if (submit.disabled) return;
      submit.disabled = cancel.disabled = true;
      try {
        await save(form);
        dialog.close();
      } catch (err) {
        error.textContent = err.message;
        submit.disabled = cancel.disabled = false;
      }
    };
    dialog.showModal();
    return form;
  }

  function editNote(note, update) {
    const form = editor(note ? 'Edit note' : 'New note', `
      <label>${t('Title')}<input class="wave1-input" name="title" autofocus></label>
      <label>${t('Content')}<textarea class="wave1-textarea" rows="4" name="content"></textarea></label>
      <div class="two">
        <label>${t('Color')}<select class="wave1-select" name="color"></select></label>
        <label>${t('Due date')}<input class="wave1-input" name="due" type="date"></label>
      </div>
      <label class="wave1-chk"><input type="checkbox" name="pinned">${t('Pin note')}</label>
      <fieldset><legend>${t('Checklist')}</legend><div class="nt-items"></div></fieldset>`, 'Save', async form => {
      const fields = form.elements;
      const checklist = Array.from(form.querySelectorAll('.nt-item'), row => ({
        text: row.querySelector('input[type=text]').value.trim(),
        done: row.querySelector('input[type=checkbox]').checked,
      })).filter(item => item.text);
      const title = fields.title.value.trim();
      const content = fields.content.value;
      if (!title && !content.trim() && !checklist.length) throw new Error(t('Add a title, text or checklist item.'));
      await update(note ? '/api/notes/' + encodeURIComponent(note.id) : '/api/notes', note ? 'PUT' : 'POST', {
        title, content, checklist, color: fields.color.value || null, pinned: fields.pinned.checked,
        due_date: fields.due.value || null,
      });
    });
    const fields = form.elements;
    fields.title.value = note?.title || '';
    fields.content.value = note?.content || '';
    fields.due.value = note?.due_date || '';
    fields.pinned.checked = !!note?.pinned;
    for (const [label, value] of Object.entries(colors)) fields.color.add(new Option(t(label), value));
    fields.color.value = note?.color || '';
    const items = form.querySelector('.nt-items');
    function appendItem(item) {
      const row = element('div', '', 'nt-item');
      const done = Object.assign(document.createElement('input'), { type: 'checkbox', checked: !!item?.done });
      const input = Object.assign(document.createElement('input'), { type: 'text', value: item?.text || '', className: 'wave1-input' });
      done.setAttribute('aria-label', t('Done'));
      input.setAttribute('aria-label', t('Item'));
      const remove = button('×', () => { row.remove(); add.focus(); });
      remove.setAttribute('aria-label', t('Remove item'));
      row.append(done, input, remove);
      items.append(row);
      if (!item) input.focus();
    }
    const add = button('Add item', () => appendItem());
    items.after(add);
    note?.checklist?.forEach(appendItem);
  }

  function newTask(update) {
    const form = editor('New task', `
      <p>${t('The app checks for reminders every 30 seconds while open.')}</p>
      <label>${t('Name')}<input class="wave1-input" name="taskName" required pattern=".*\\S.*" autofocus></label>
      <label>${t('Reminder message')}<textarea class="wave1-textarea" name="message"></textarea></label>
      <label>${t('Schedule')}<select class="wave1-select" name="kind">
        <option value="once">${t('Once')}</option><option value="interval">${t('Interval')}</option><option value="cron">Cron</option>
      </select></label>
      <label>${t('Local date and time')}<input class="wave1-input" required name="once" type="datetime-local"></label>
      <label>${t('Interval in seconds')}<input class="wave1-input" required name="interval" type="number" min="1" value="3600"></label>
      <label>${t('Cron with seconds (UTC)')}<input class="wave1-input" required name="cron" placeholder="0 0 9 * * *"></label>`, 'Create', async form => {
      const fields = form.elements;
      const kind = fields.kind.value;
      const message = fields.message.value.trim();
      const task = { name: fields.taskName.value.trim(), schedule_kind: kind, job_kind: 'generic',
        action_type: 'builtin', enabled: true, payload_json: message ? JSON.stringify({ message }) : null };
      if (kind === 'once') task.run_at = new Date(fields.once.value).toISOString();
      if (kind === 'interval') task.interval_secs = fields.interval.valueAsNumber;
      if (kind === 'cron') task.cron_expr = fields.cron.value.trim();
      await update('/scheduler/tasks', 'POST', task);
    });
    const kind = form.elements.kind;
    kind.onchange = () => {
      for (const option of kind.options) {
        const field = form.elements[option.value];
        field.parentElement.hidden = field.disabled = kind.value !== option.value;
      }
    };
    kind.onchange();
  }

  window.openNotesTasks = function (root, api, daemonUrl) {
    window.listenTaskReminders(daemonUrl);
    root.classList.add('wave1-root');
    root.innerHTML = `<div class="wave1-head"><h2>${t('Notes & Tasks')}</h2></div>
      <div class="wave1-toolbar"></div><div role="status"></div><div class="nt-cards"></div>`;
    const status = root.querySelector('[role=status]');
    const cards = root.querySelector('.nt-cards');
    const toolbar = root.querySelector('.wave1-toolbar');
    const notes = button('Notes', () => show(false), 'ghost');
    const tasks = button('Scheduled tasks', () => show(true), 'ghost');
    toolbar.append(notes, tasks);
    const add = button('New note', () => isTasks ? newTask(update) : editNote(null, update), '');
    root.querySelector('.wave1-head').append(add);
    let isTasks;
    let request = 0;

    async function update(url, method, data) {
      await api(url, { method, body: JSON.stringify(data) });
      await show(isTasks);
    }

    function deleteButton(url, label) {
      return button('Delete', () => {
        const form = editor(isTasks ? 'Delete task?' : 'Delete note?', '', 'Delete', () => update(url, 'DELETE'));
        form.prepend(element('p', label));
      }, 'danger sm');
    }

    function noteCard(note) {
      const card = element('article', '', 'nt-note');
      if (Object.values(colors).includes(note.color)) card.style.borderInlineStartColor = note.color;
      const title = note.title || t('Untitled');
      const edit = element('button', title, 'nt-title');
      edit.onclick = () => editNote(note, update);
      card.append(edit);
      if (note.content) card.append(element('p', note.content, 'nt-preview'));
      const info = element('div', '', 'wave1-badges');
      if (note.pinned) info.append(element('span', t('Pinned'), 'wave1-badge accent'));
      const list = note.checklist || [];
      const done = list.filter(item => item.done).length;
      if (list.length) info.append(element('span', t('Checklist') + ' ' + done + '/' + list.length, 'wave1-badge'));
      if (note.due_date) {
        const due = new Date(note.due_date + 'T00:00:00');
        const late = (!list.length || done < list.length) && due < new Date().setHours(0, 0, 0, 0);
        info.append(element('span', (late ? t('Overdue') : t('Due date')) + ' ' + due.toLocaleDateString(document.documentElement.lang), late ? 'wave1-badge nt-error' : 'wave1-badge'));
      }
      info.append(deleteButton('/api/notes/' + encodeURIComponent(note.id), title));
      card.append(info);
      return card;
    }

    function taskCard(task) {
      const id = encodeURIComponent(task.id);
      const path = '/api/tasks/' + id;
      const card = element('article', '', 'wave1-card');
      const schedule = task.schedule_kind === 'once' ? dateTime(task.run_at)
        : task.schedule_kind === 'interval' ? t('Interval') + ' · ' + task.interval_secs + ' s'
        : 'Cron · ' + task.cron_expr + ' UTC';
      const state = !task.enabled ? t('Inactive') : task.paused ? t('Paused') : '';
      const actions = element('div', '', 'wave1-actions');
      const history = element('div', '', 'nt-history');
      history.hidden = true;
      const historyButton = button('History', async () => {
        history.hidden = !history.hidden;
        historyButton.setAttribute('aria-expanded', String(!history.hidden));
        if (history.hidden) return;
        history.textContent = t('Loading…');
        try {
          const { runs } = await api(path + '/history');
          history.textContent = runs.length ? '' : t('No runs yet.');
          for (const run of runs) {
            history.append(element('p', [dateTime(run.started_at), t(run.status), run.error || run.output].filter(Boolean).join(' · ')));
          }
        } catch (error) { history.textContent = error.message; }
      });
      historyButton.setAttribute('aria-expanded', 'false');
      function action(label, route) {
        const control = button(label, async () => {
          control.disabled = true;
          try {
            await update(path + '/' + route, 'POST', route === 'run-now' ? {} : undefined);
            if (route === 'run-now') status.textContent = t('Task started');
          } catch (error) {
            status.textContent = error.message;
            control.disabled = false;
          }
        });
        return control;
      }
      actions.append(action('Run now', 'run-now'));
      if (task.enabled) actions.append(task.paused ? action('Resume', 'resume') : action('Pause', 'pause'));
      actions.append(historyButton, deleteButton('/scheduler/tasks/' + id, task.name));
      card.append(element('h3', task.name), element('p', [schedule, state].filter(Boolean).join(' · ')), actions, history);
      return card;
    }

    async function show(scheduled) {
      isTasks = scheduled;
      root.dataset.view = scheduled ? 'tasks' : 'notes';
      const current = ++request;
      for (const tab of [notes, tasks]) {
        const selected = tab === (scheduled ? tasks : notes);
        tab.classList.toggle('active', selected);
        tab.setAttribute('aria-pressed', String(selected));
      }
      add.textContent = t(scheduled ? 'New task' : 'New note');
      cards.classList.toggle('nt-grid', !scheduled);
      cards.replaceChildren();
      status.textContent = t('Loading…');
      try {
        const items = await api(scheduled ? '/scheduler/tasks' : '/api/notes');
        if (current !== request) return;
        status.textContent = '';
        if (items.length) cards.append(...items.map(scheduled ? taskCard : noteCard));
        else cards.append(element('p', t(scheduled ? 'No scheduled tasks.' : 'No notes yet.'), 'wave1-empty'));
      } catch (error) {
        if (current !== request) return;
        status.replaceChildren(error.message, button('Retry', () => show(scheduled)));
      }
    }
    return show(root.dataset.view === 'tasks');
  };
})();
