TRINITAS EDU TEST — LINUX (x64)
=================================

Aplikasi kiosk portal pembelajaran SMA Trinitas untuk Linux.
Dibuat dengan Rust, GTK 3, dan WebKitGTK 4.1.

ALAMAT PORTAL
-------------
  Kelas 10 : http://192.168.10.250
  Kelas 11 : http://192.168.10.251
  Kelas 12 : http://192.168.10.252

CARA MENJALANKAN
----------------
  1. Ekstrak arsip ini.
  2. Jalankan langsung:
       ./trinitas-edu-test
     atau pasang ke menu aplikasi:
       ./install.sh
  3. Setelah dipasang, jalankan lewat menu aplikasi
     atau perintah: ~/.local/bin/trinitas-edu-test

PERSYARATAN
-----------
  - GTK 3 dan WebKitGTK 4.1
  - NetworkManager (nmcli) untuk panel Wi-Fi
  - Ubuntu 22.04/24.04, Debian 12+, Fedora, atau distro setara

  Debian/Ubuntu:
    sudo apt install libgtk-3-0 libwebkit2gtk-4.1-0 network-manager

  Fedora:
    sudo dnf install gtk3 webkit2gtk4.1 NetworkManager

  Arch:
    sudo pacman -S gtk3 webkit2gtk-4.1 network-manager

MODE KIOSK
----------
  - Portal tampil layar penuh dan tidak bisa ditutup dari window manager.
  - Tombol Super/Meta, Alt+Tab, Alt+F4, dan pintasan WM lain diblokir
    menggunakan keyboard grab X11.
  - Satu-satunya cara keluar saat portal aktif:
        tekan Ctrl + C, lalu B (dalam 2,5 detik)
    atau Ctrl + Alt + B.
  - Panel Wi-Fi : Ctrl + ,
  - Muat ulang   : Ctrl + R atau F5

  PENTING: pemblokiran tombol global hanya bekerja pada sesi X11 (Xorg).
  Pada sesi Wayland, compositor tidak mengizinkan aplikasi menahan
  tombol Super/Alt+Tab. Pilih "Ubuntu on Xorg" saat login untuk ujian.

DATA
----
  Pengaturan dan sesi per kelas disimpan di:
    ~/.local/share/Trinitas Edu Test
  Log aplikasi:
    ~/.local/share/Trinitas Edu Test/logs/main.log

  "Lanjut dengan password" mempertahankan login portal.
  "Mulai Sesi Baru" menghapus cookie, local storage, dan cache kelas itu.

VERSI
-----
  Trinitas Edu Test 1.0.0 — Linux x64
  Johannes Alexander Putra, S.Pd.
