// The choice is a new, explicit user message. It never approves a tool call.
window.mountFilenameReview = function (parent, review, images, openImage, submit, t) {
  if (!parent?.isConnected || !review?.suggestions?.length) return;
  const card = document.createElement('form');
  card.className = 'filename-review';
  const title = document.createElement('strong');
  title.textContent = t('Check filenames before reading');
  card.append(title);
  const inputs = [];
  const maxNames = 24;
  let add;
  const status = document.createElement('span');
  status.setAttribute('role', 'status');
  const reasons = {
    ambiguous: 'Check similar characters',
    disagreement: 'The readers disagree',
    small: 'Small text',
    unavailable: 'OCR unavailable',
    invalid: 'Enter an exact filename',
    unresolved: 'Check this filename',
    undetected: 'Check the original image',
    agreement: 'Check the selection',
  };
  function button(text, click) {
    const b = Object.assign(document.createElement('button'), {
      type: 'button', className: 'toggle-chip', textContent: t(text),
    });
    b.onclick = click;
    return b;
  }
  function updateRemoveButtons() {
    const min = review.plural ? 2 : 1;
    card.querySelectorAll('[data-remove-name]').forEach(b => { b.hidden = inputs.length <= min; });
  }
  function row(s) {
    const group = document.createElement('label');
    const note = document.createElement('span');
    note.textContent = t(reasons[s.reason] || reasons.invalid);
    if (s.strong && s.name && !s.alternate && s.reason === 'small') note.textContent += ' · ' + t('Check the original image');
    if (s.alternate) note.textContent += ' · ' + s.alternate;
    const input = Object.assign(document.createElement('input'), {
      type: 'text', value: s.name, required: true, spellcheck: false, maxLength: 255, autocomplete: 'off',
    });
    group.append(note, input);
    inputs.push(input);
    const line = document.createElement('div');
    line.append(group);
    const image = images[s.image];
    if (image) {
      const zoom = button('Zoom', () => openImage(image, zoom).catch(error => { status.textContent = error.message; }));
      line.append(zoom);
    }
    if (review.suggestions.length > 1 || review.plural) {
      const remove = button('Remove', () => {
        if (inputs.length <= (review.plural ? 2 : 1)) return;
        inputs.splice(inputs.indexOf(input), 1);
        line.remove();
        if (add) add.disabled = inputs.length >= maxNames;
        status.textContent = '';
        updateRemoveButtons();
      });
      remove.dataset.removeName = '';
      line.append(remove);
    }
    card.insertBefore(line, card.querySelector('.review-actions'));
    updateRemoveButtons();
  }
  for (const s of review.suggestions) row(s);
  const actions = document.createElement('div');
  actions.className = 'review-actions';
  if (review.plural) {
    while (inputs.length < 2) row({ name: '', image: 0 });
    add = button('Add filename', () => {
      row({ name: '', image: 0 });
      inputs.at(-1).focus();
      add.disabled = inputs.length >= maxNames;
    });
    add.disabled = inputs.length >= maxNames;
    actions.append(add);
  }
  const confirm = button('Confirm filenames', null);
  confirm.type = 'submit';
  actions.append(confirm, button('Cancel', () => card.remove()), status);
  card.append(actions);
  card.onsubmit = event => {
    event.preventDefault();
    const names = inputs.map(input => input.value.trim());
    if (names.length > maxNames) {
      status.textContent = t('Select at most 24 filenames.');
      return;
    }
    if (names.some(n => !/^[\p{L}\p{N}_-]+\.(txt|md|log|csv)$/u.test(n) || n.length > 255) ||
        new Set(names.map(n => n.toLowerCase())).size !== names.length ||
        (names.length > 1) !== review.plural) {
      status.textContent = t('Check unique names and extensions');
      return;
    }
    if (submit(names)) card.remove();
    else status.textContent = t('Selection expired or draft changed');
  };
  (parent.querySelector('.msg-body') || parent).append(card);
};
