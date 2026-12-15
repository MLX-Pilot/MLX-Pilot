(() => {
  'use strict';

  const tooLarge = (size, width, height) => size > 8 * 1024 * 1024 || width * height > 8_000_000;
  const clamp = (n, min, max) => Math.min(max, Math.max(min, n));

  async function open({ blob, name, normalized, original, trigger, replace, api, t }) {
    const dialog = document.importNode(document.getElementById('image-inspector').content, true).firstElementChild;
    const find = selector => dialog.querySelector(selector);
    const button = action => find('[data-image-action="' + action + '"]');
    const stage = find('.image-stage');
    const frame = find('.image-frame');
    const image = find('img');
    const selection = find('.image-selection');
    const text = find('.image-ocr-text');
    const status = find('.image-feedback');
    const url = URL.createObjectURL(blob);
    let scale, area, drag, pending;
    image.alt = name;
    image.src = url;
    try {
      await image.decode();
    } catch {
      URL.revokeObjectURL(url);
      throw new Error(t('Could not open this image.'));
    }
    const width = image.naturalWidth, height = image.naturalHeight;
    dialog.setAttribute('aria-label', name);
    find('strong').textContent = name;
    find('small').hidden = !normalized;
    button('apply').hidden = !replace;
    button('restore').hidden = !replace || !original;
    dialog.addEventListener('close', () => {
      pending?.abort();
      URL.revokeObjectURL(url);
      dialog.remove();
      trigger?.focus();
    }, { once: true });
    document.body.append(dialog);
    dialog.showModal();

    function render() {
      const w = area?.w ?? width, h = area?.h ?? height;
      const large = tooLarge(area ? 0 : blob.size, w, h);
      find('.image-limit').hidden = !large;
      find('.image-size').textContent = w + ' × ' + h + ' px';
      button('apply').disabled = !!pending || !area || large;
      button('ocr').disabled = !!pending || large;
      button('select').setAttribute('aria-pressed', !!area);
      selection.hidden = !area;
      if (area) Object.assign(selection.style, {
        left: area.x / width * 100 + '%', top: area.y / height * 100 + '%',
        width: w / width * 100 + '%', height: h / height * 100 + '%',
      });
    }

    function zoom(value) {
      const fit = Math.min(1, stage.clientWidth / width, stage.clientHeight / height);
      scale = clamp(value ?? fit, fit, 16);
      image.style.width = (width * scale) + 'px';
      image.style.height = (height * scale) + 'px';
      stage.scrollLeft = (area ? area.x + area.w / 2 : width / 2) * scale - stage.clientWidth / 2;
      stage.scrollTop = (area ? area.y + area.h / 2 : height / 2) * scale - stage.clientHeight / 2;
      find('.image-scale').textContent = Math.round(scale * 100) + '%';
      button('zoom-out').disabled = scale === fit;
      button('zoom-in').disabled = scale === 16;
    }
    button('zoom-in').onclick = () => zoom(scale * 2);
    button('zoom-out').onclick = () => zoom(scale / 2);
    button('fit').onclick = () => zoom();
    button('pixels').onclick = () => {
      button('pixels').setAttribute('aria-pressed', image.classList.toggle('sharp'));
    };

    // Keep the crop in oriented source pixels regardless of viewport zoom or display scaling.
    function point(event) {
      const rect = image.getBoundingClientRect();
      return {
        x: clamp(Math.round((event.clientX - rect.left) * width / rect.width), 0, width),
        y: clamp(Math.round((event.clientY - rect.top) * height / rect.height), 0, height),
      };
    }

    function select(rect) {
      pending?.abort();
      pending = null;
      area = rect;
      status.textContent = text.value = '';
      text.hidden = button('copy').hidden = true;
      render();
    }
    function adjust(rect, dx, dy, resize) {
      const { x, y, w, h } = rect;
      select(resize
        ? { x, y, w: clamp(w + dx, 1, width - x), h: clamp(h + dy, 1, height - y) }
        : { x: clamp(x + dx, 0, width - w), y: clamp(y + dy, 0, height - h), w, h });
    }
    button('select').onclick = () => {
      select(area ? null : {
        x: Math.floor(width / 4), y: Math.floor(height / 4),
        w: Math.ceil(width / 2), h: Math.ceil(height / 2),
      });
      stage.focus();
      if (area) selection.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    };
    stage.onkeydown = e => {
      if (!area || !['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) return;
      e.preventDefault();
      const step = e.ctrlKey ? 10 : 1;
      const dx = e.key === 'ArrowRight' ? step : e.key === 'ArrowLeft' ? -step : 0;
      const dy = e.key === 'ArrowDown' ? step : e.key === 'ArrowUp' ? -step : 0;
      adjust(area, dx, dy, e.shiftKey);
      selection.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    };
    frame.onpointerdown = e => {
      if (e.button !== 0 || !e.isPrimary) return;
      stage.focus({ preventScroll: true });
      frame.setPointerCapture(e.pointerId);
      drag = { id: e.pointerId, ...point(e), area: selection.contains(e.target) ? area : null, resize: e.target === selection.firstElementChild };
    };
    frame.onpointermove = e => {
      if (drag?.id !== e.pointerId) return;
      const { x, y } = point(e);
      const dx = x - drag.x, dy = y - drag.y;
      if (drag.area) adjust(drag.area, dx, dy, drag.resize);
      else if (dx && dy) select({ x: Math.min(x, drag.x), y: Math.min(y, drag.y), w: Math.abs(dx), h: Math.abs(dy) });
    };
    frame.onlostpointercapture = () => { drag = null; };

    async function region() {
      if (!area) return blob;
      const { x, y, w, h } = area;
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      canvas.getContext('2d').drawImage(image, x, y, w, h, 0, 0, w, h);
      const png = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'));
      if (!png) throw new Error(t('Could not crop this image.'));
      if (tooLarge(png.size, w, h)) throw new Error(find('.image-limit').textContent);
      return png;
    }

    function commit(file) {
      trigger = replace(file);
      dialog.close();
    }
    button('restore').onclick = () => {
      try { commit(original); } catch (error) { status.textContent = error.message; }
    };
    async function process(extract) {
      const controller = pending = new AbortController();
      const signal = controller.signal;
      status.textContent = extract ? t('Reading text…') : '';
      render();
      try {
        const source = await region();
        signal.throwIfAborted();
        if (!extract) {
          const stem = (original?.name || name).replace(/\.[^.]+$/, '');
          commit(new File([source], stem + '-crop.png', { type: 'image/png' }));
          return;
        }
        const result = await api('/vision/ocr', {
          method: 'POST', body: source, headers: { 'Content-Type': source.type }, signal, timeoutMs: 120000,
        });
        signal.throwIfAborted();
        text.value = result.text || '';
        text.hidden = button('copy').hidden = !text.value;
        status.textContent = !text.value ? t('No text found.') : result.neural_available ? '' : t('System OCR only.');
        if (text.value) text.focus();
      } catch (error) {
        if (!signal.aborted) status.textContent = error.message;
      } finally {
        if (pending === controller) { pending = null; render(); }
      }
    }
    button('apply').onclick = () => process(false);
    button('ocr').onclick = () => process(true);
    button('copy').onclick = async () => {
      try {
        await navigator.clipboard.writeText(text.value);
        status.textContent = t('Copied');
      } catch { status.textContent = t('Copy failed'); }
    };
    zoom();
    render();
  }

  window.MLXPilotImageInspector = { open, tooLarge };
})();
