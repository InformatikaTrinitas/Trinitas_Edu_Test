'use strict';

(() => {
  const api = window.trinitas || {};
  const $ = (id) => document.getElementById(id);

  const FALLBACK_CLASSES = [
    { id: 'x', label: 'Kelas 10', host: '192.168.10.250' },
    { id: 'xi', label: 'Kelas 11', host: '192.168.10.251' },
    { id: 'xii', label: 'Kelas 12', host: '192.168.10.252' }
  ];

  const elements = {
    classes: $('classes'),
    subtitle: $('subtitle'),
    password: $('password'),
    error: $('error'),
    status: $('status'),
    statusText: $('statusText'),
    statusSpinner: $('statusSpinner'),
    btnFresh: $('btnFresh'),
    btnEnter: $('btnEnter'),
    btnWifi: $('btnWifi')
  };

  let classes = [];
  let selected = null;
  let busy = false;

  init();

  async function init() {
    wire();

    let state = null;
    try {
      state = await api.gate.state();
    } catch {
      state = null;
    }

    if (state) {
      classes = Array.isArray(state.classes) ? state.classes : [];
      selected = state.lastClass;
      if (state.appName) $('appName').textContent = state.appName;
      if (state.version) $('version').textContent = `v${state.version}`;
      if (state.credit) $('credit').textContent = `Dibuat oleh ${state.credit}`;
    }

    if (!classes.length) classes = FALLBACK_CLASSES;
    if (!classes.some((item) => item.id === selected)) selected = classes[0] ? classes[0].id : null;

    renderClasses();
    updateSubtitle();
  }

  function wire() {
    $('btnMinimize').addEventListener('click', () => api.gate.minimize());
    $('btnClose').addEventListener('click', () => api.gate.quit());
    elements.btnWifi.addEventListener('click', () => api.gate.wifi());
    elements.btnFresh.addEventListener('click', () => start('fresh'));
    elements.btnEnter.addEventListener('click', () => start('keep'));

    elements.password.addEventListener('keydown', (event) => {
      if (event.key === 'Enter') {
        event.preventDefault();
        start('keep');
      }
    });
    elements.password.addEventListener('input', hideError);

    $('cardKeep').addEventListener('click', (event) => {
      if (event.target.closest('button, input')) return;
      elements.password.focus();
    });
  }

  function renderClasses() {
    elements.classes.innerHTML = '';
    for (const item of classes) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'class-btn';
      button.dataset.id = item.id;
      button.textContent = item.label;
      button.setAttribute('role', 'tab');
      button.addEventListener('click', () => {
        if (busy) return;
        selected = item.id;
        hideError();
        updateSubtitle();
        updateSelection();
        if (api.gate.select) api.gate.select(item.id).catch(() => {});
      });
      elements.classes.appendChild(button);
    }
    updateSelection();
  }

  function updateSelection() {
    for (const button of elements.classes.children) {
      const active = button.dataset.id === selected;
      button.classList.toggle('selected', active);
      button.setAttribute('aria-selected', active ? 'true' : 'false');
    }
  }

  function updateSubtitle() {
    const item = classes.find((entry) => entry.id === selected);
    elements.subtitle.textContent = item
      ? `Portal pembelajaran SMA Trinitas \u2022 ${item.label} \u2022 ${item.host}`
      : 'Portal pembelajaran SMA Trinitas';
  }

  async function start(mode) {
    if (busy) return;
    const item = classes.find((entry) => entry.id === selected);
    if (!item) return;

    hideError();

    if (mode === 'keep' && !elements.password.value) {
      showError('Masukkan password terlebih dahulu.');
      elements.password.focus();
      return;
    }

    if (mode === 'fresh' && api.gate.confirmFresh) {
      let confirmed = false;
      try {
        confirmed = await api.gate.confirmFresh(item.label, item.host);
      } catch {
        confirmed = false;
      }
      if (!confirmed) return;
    }

    setBusy(true, mode === 'fresh' ? `Menyiapkan sesi ${item.label}\u2026` : 'Membuka portal\u2026');

    try {
      const result = await api.gate.start({
        mode,
        classId: item.id,
        password: elements.password.value
      });

      if (!result || result.ok) return;

      setBusy(false);
      if (result.cancelled) return;

      if (mode === 'keep') {
        elements.password.value = '';
        showError(result.error || 'Password salah. Silakan coba lagi.');
        elements.password.focus();
      } else {
        showError(result.error || 'Terjadi kesalahan. Coba lagi.');
      }
    } catch {
      setBusy(false);
      showError('Terjadi kesalahan. Coba lagi.');
    }
  }

  function setBusy(on, message) {
    busy = on;
    for (const button of elements.classes.children) button.disabled = on;
    elements.btnFresh.disabled = on;
    elements.btnEnter.disabled = on;
    elements.btnWifi.disabled = on;
    elements.password.disabled = on;

    elements.status.classList.toggle('hidden', !on);
    elements.statusSpinner.classList.toggle('hidden', !on);
    elements.statusText.textContent = on ? message || '' : '';

    if (on) hideError();
  }

  function showError(message) {
    elements.error.textContent = message;
    elements.error.classList.remove('hidden');

    const card = $('cardKeep');
    card.classList.remove('shake');
    void card.offsetWidth;
    card.classList.add('shake');
  }

  function hideError() {
    elements.error.classList.add('hidden');
    elements.error.textContent = '';
  }
})();
