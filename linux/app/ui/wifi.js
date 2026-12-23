'use strict';

(() => {
  const api = window.trinitas || {};
  const $ = (id) => document.getElementById(id);

  const LOCK_SVG =
    '<span class="lock" aria-label="Terkunci"><svg viewBox="0 0 24 24" width="11" height="11" fill="currentColor" aria-hidden="true"><path d="M17 9V7a5 5 0 0 0-10 0v2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8a2 2 0 0 0-2-2h-1Zm-8-2a3 3 0 0 1 6 0v2H9V7Zm3 10a2 2 0 1 1 0-4 2 2 0 0 1 0 4Z"/></svg></span>';

  const elements = {
    currentSsid: $('currentSsid'),
    count: $('count'),
    list: $('list'),
    password: $('password'),
    btnRefresh: $('btnRefresh'),
    btnConnect: $('btnConnect'),
    btnSettings: $('btnSettings'),
    status: $('status'),
    statusText: $('statusText'),
    statusSpinner: $('statusSpinner')
  };

  let networks = [];
  let selected = -1;
  let busy = false;
  let scanToken = 0;

  init();

  function init() {
    wire();
    refresh();
  }

  function wire() {
    $('btnClose').addEventListener('click', () => api.wifi.close());
    $('backdrop').addEventListener('click', (event) => {
      if (event.target === $('backdrop')) api.wifi.close();
    });
    elements.btnRefresh.addEventListener('click', refresh);
    elements.btnConnect.addEventListener('click', connect);
    elements.btnSettings.addEventListener('click', () => api.wifi.openSettings());
    elements.password.addEventListener('keydown', (event) => {
      if (event.key === 'Enter') {
        event.preventDefault();
        connect();
      }
    });

    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        api.wifi.close();
      }
    });
  }

  async function refresh() {
    if (busy) return;
    scanToken += 1;
    const token = scanToken;

    networks = [];
    selected = -1;
    elements.password.value = '';
    elements.password.placeholder = 'Password Wi-Fi';
    elements.count.textContent = '';
    renderList([], 'Memindai jaringan\u2026');
    setBusy(true, 'Memindai jaringan Wi-Fi\u2026');

    try {
      const [scanResult, currentResult] = await Promise.all([
        api.wifi.scan(),
        api.wifi.current()
      ]);

      if (token !== scanToken) return;

      if (!scanResult || scanResult.ok === false) {
        setBusy(false);
        renderList([], 'Tidak dapat memindai jaringan.');
        setStatus((scanResult && scanResult.error) || 'Pemindaian gagal.', 'danger');
        return;
      }

      networks = Array.isArray(scanResult.networks) ? scanResult.networks : [];
      const active =
        scanResult.currentSsid || (currentResult && currentResult.ssid) || 'Tidak terhubung';
      elements.currentSsid.textContent = active;
      elements.count.textContent = networks.length ? `${networks.length} jaringan` : '';
      renderList(networks, 'Tidak ada jaringan ditemukan.');

      setBusy(false);
      setStatus(
        scanResult.message ||
          (networks.length
            ? `${networks.length} jaringan ditemukan.`
            : 'Tidak ada jaringan ditemukan.'),
        networks.length ? '' : 'warn'
      );
    } catch {
      if (token !== scanToken) return;
      setBusy(false);
      renderList([], 'Tidak dapat memindai jaringan.');
      setStatus('Pemindaian gagal. Coba lagi.', 'danger');
    }
  }

  function renderList(items, emptyText) {
    elements.list.innerHTML = '';

    if (!items || !items.length) {
      const empty = document.createElement('div');
      empty.className = 'empty';
      empty.textContent = emptyText || 'Tidak ada jaringan.';
      elements.list.appendChild(empty);
      return;
    }

    items.forEach((item, index) => {
      const row = document.createElement('button');
      row.type = 'button';
      row.className = 'net';
      row.dataset.index = String(index);
      row.setAttribute('role', 'option');

      const name = document.createElement('span');
      name.className = 'net-name';
      name.textContent = item.ssid;
      row.appendChild(name);

      const meta = document.createElement('span');
      meta.className = 'net-meta';

      if (item.saved) {
        const saved = document.createElement('span');
        saved.className = 'saved';
        saved.textContent = 'Tersimpan';
        meta.appendChild(saved);
      }

      if (item.secured) meta.insertAdjacentHTML('beforeend', LOCK_SVG);

      const percent = document.createElement('span');
      percent.className = 'pct';
      percent.textContent = typeof item.signal === 'number' ? `${item.signal}%` : '\u2014';
      meta.appendChild(percent);

      row.appendChild(meta);
      row.addEventListener('click', () => select(index));
      elements.list.appendChild(row);
    });
  }

  function select(index) {
    if (busy) return;
    const item = networks[index];
    if (!item) return;

    selected = index;
    for (const row of elements.list.children) {
      row.classList.toggle('selected', Number(row.dataset.index) === index);
    }

    if (!item.secured) {
      elements.password.value = '';
      elements.password.placeholder = 'Tidak perlu password';
    } else if (item.saved) {
      elements.password.placeholder = 'Password Wi-Fi (kosongkan jika tersimpan)';
    } else {
      elements.password.placeholder = 'Password Wi-Fi';
    }

    updateConnectAvailability();

    if (item.enterprise) {
      setStatus(
        'Jaringan enterprise (802.1X) belum didukung. Hubungkan lewat pengaturan jaringan Linux.',
        'warn'
      );
    } else {
      setStatus(`Dipilih: ${item.ssid}`, '');
    }
  }

  async function connect() {
    const item = networks[selected];
    if (!item || busy) return;

    if (item.enterprise) {
      setStatus('Jaringan enterprise (802.1X) belum didukung. Hubungkan lewat pengaturan jaringan Linux.', 'warn');
      return;
    }

    const password = elements.password.value;
    if (item.secured && !item.saved && !password) {
      setStatus(`Masukkan password untuk ${item.ssid}.`, 'danger');
      elements.password.focus();
      return;
    }

    setBusy(true, `Menghubungkan ke ${item.ssid}\u2026`);

    try {
      const result = await api.wifi.connect({
        ssid: item.ssid,
        password,
        auth: item.auth,
        saved: item.saved,
        secured: item.secured
      });

      if (!result || result.ok === false) {
        setBusy(false);
        setStatus((result && result.error) || 'Gagal terhubung ke jaringan.', 'danger');
        return;
      }

      elements.password.value = '';
      elements.currentSsid.textContent = result.currentSsid || item.ssid;
      setStatus(result.message || `Terhubung ke ${item.ssid}.`, 'success');
      setBusy(false);

      setTimeout(() => {
        if (!busy) refresh();
      }, 1800);
    } catch {
      setBusy(false);
      setStatus('Gagal terhubung. Coba lagi.', 'danger');
    }
  }

  function updateConnectAvailability() {
    const item = networks[selected];
    elements.password.disabled = busy || !item || !item.secured;
    elements.btnConnect.disabled = busy || !item || Boolean(item.enterprise);
  }

  function setBusy(on, message, tone) {
    busy = on;
    elements.statusSpinner.classList.toggle('hidden', !on);
    elements.btnRefresh.disabled = on;
    for (const row of elements.list.querySelectorAll('.net')) row.disabled = on;
    updateConnectAvailability();
    if (message) setStatus(message, tone);
  }

  function setStatus(text, tone) {
    elements.statusText.textContent = text || '';
    elements.status.classList.remove('success', 'danger', 'warn');
    if (tone) elements.status.classList.add(tone);
  }
})();
