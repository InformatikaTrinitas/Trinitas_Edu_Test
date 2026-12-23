'use strict';

(() => {
  const api = window.trinitas;
  if (!api) return;

  const params = new URLSearchParams(window.location.search);
  const config = window.__TRINITAS_OFFLINE || {};
  const label = config.label || params.get('label') || 'kelas ini';
  const host = config.host || params.get('host') || '';
  const detail = config.detail || params.get('detail') || '';

  document.getElementById('message').textContent = host
    ? `Tidak dapat memuat portal ${label} (${host}).`
    : `Tidak dapat memuat portal ${label}.`;

  const detailElement = document.getElementById('detail');
  if (detail) {
    const friendly = friendlyError(detail);
    detailElement.textContent = friendly ? `${friendly} (${detail})` : detail;
    detailElement.classList.remove('hidden');
  }

  const retry = document.getElementById('btnRetry');
  const retryLabel = document.getElementById('retryLabel');
  retry.addEventListener('click', () => {
    retry.disabled = true;
    retryLabel.textContent = 'Mencoba\u2026';
    api.portal.retry().finally(() => {
      setTimeout(() => {
        retry.disabled = false;
        retryLabel.textContent = 'Coba Lagi';
      }, 4000);
    });
  });

  document.getElementById('btnWifi').addEventListener('click', () => api.portal.wifi());

  function friendlyError(code) {
    const text = String(code).toUpperCase();
    if (text.includes('ERR_CONNECTION_REFUSED')) {
      return 'Server menolak koneksi. Pastikan server portal menyala.';
    }
    if (text.includes('ERR_TIMED_OUT') || text.includes('TIMED_OUT')) {
      return 'Koneksi ke server melewati batas waktu.';
    }
    if (text.includes('ERR_NAME_NOT_RESOLVED')) {
      return 'Alamat server tidak ditemukan.';
    }
    if (text.includes('ERR_INTERNET_DISCONNECTED')) {
      return 'Perangkat tidak terhubung ke jaringan.';
    }
    if (text.includes('ERR_NETWORK_CHANGED')) {
      return 'Jaringan berubah saat halaman dimuat.';
    }
    if (text.includes('ERR_ADDRESS_UNREACHABLE')) {
      return 'Alamat server tidak dapat dijangkau.';
    }
    return '';
  }
})();
