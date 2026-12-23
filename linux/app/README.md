# Trinitas Edu Test — Linux (Rust)

Aplikasi kiosk portal pembelajaran SMA Trinitas untuk Linux, ditulis dalam
Rust dengan GTK 3 + WebKitGTK 4.1.

## Fitur

- Layar gerbang: pilih kelas, masuk dengan password, atau mulai sesi baru.
- Portal kelas dimuat layar penuh (kiosk) dengan WebKitGTK.
- Sesi, cookie, dan local storage dipisahkan per kelas.
- Panel Wi-Fi memakai NetworkManager (`nmcli`) — pindai, hubungkan, dan status.
- Halaman offline bila portal tidak dapat dijangkau.
- Kiosk X11: keyboard grab memblokir Super/Meta, Alt+Tab, Alt+F4, dll.
- Keluar hanya dengan **Ctrl + C lalu B** (atau Ctrl + Alt + B).

## Alamat portal

| Kelas | Alamat |
|-------|--------|
| X     | http://192.168.10.250 |
| XI    | http://192.168.10.251 |
| XII   | http://192.168.10.252 |

Ubah di `src/main.rs` (`CLASSES`) bila alamat server berubah.

## Membangun

```bash
sudo apt install build-essential pkg-config libgtk-3-dev \
     libwebkit2gtk-4.1-dev libx11-dev
cargo build --release
```

Hasil: `target/release/trinitas-edu-test`.

## Membuat paket TAR.GZ

```bash
./package.sh
```

Menghasilkan `../Trinitas_Edu_Test-linux-x64.tar.gz` berisi binary, ikon,
skrip instalasi, dan README.

## Catatan kiosk

Pemblokiran tombol global memakai `XGrabKeyboard` (X11). Pada sesi Wayland,
compositor tidak mengizinkan aplikasi menahan tombol Super/Alt+Tab, jadi
gunakan sesi **X11/Xorg** untuk ujian.

Data aplikasi: `~/.local/share/Trinitas Edu Test`.
