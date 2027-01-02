<div align="center">

<img width="300" height="300" alt="logo" src="https://github.com/user-attachments/assets/df5cbc5c-ae15-4703-9751-b50fcd97082a" />

# Mi Box Debloater

**Xiaomi Mi Box / Android TV için sade masaüstü arayüzlü temizleyici ve optimize edici. Rust + egui, tek çalıştırılabilir dosya.**

[![Sürüm](https://img.shields.io/github/v/release/bxiefr/Mi-Box-Debloater?logo=github&color=2ea44f&label=s%C3%BCr%C3%BCm)](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest)
[![Derleme](https://img.shields.io/github/actions/workflow/status/bxiefr/Mi-Box-Debloater/build.yml?logo=githubactions&logoColor=white&label=derleme)](https://github.com/bxiefr/Mi-Box-Debloater/actions/workflows/build.yml)
[![Lisans: MIT](https://img.shields.io/badge/lisans-MIT-blue)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024-orange?logo=rust)](https://www.rust-lang.org/)

[English](README.md) · **Türkçe**

[İndir](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) · [Hata bildir](https://github.com/bxiefr/Mi-Box-Debloater/issues)

<br>

<p align="center">
  <img src="docs/box1.png" alt="Xiaomi Mi Box 1 (temsili)" height="110">
  &nbsp;&nbsp;
  <img src="docs/box2.png" alt="Xiaomi Mi Box 2 (temsili)" height="110">
  &nbsp;&nbsp;
  <img src="docs/box3.png" alt="Xiaomi Mi Box 3 (temsili)" height="110">
  &nbsp;&nbsp;
  <img src="docs/stick1.png" alt="Xiaomi TV Stick 1 (temsili)" height="110">
  &nbsp;&nbsp;
  <img src="docs/stick2.png" alt="Xiaomi TV Stick 2 (temsili)" height="110">
  &nbsp;
  <img src="docs/stick3.png" alt="Xiaomi TV Stick 3 (temsili)" height="110">
</p>
<p align="center"><sub>Temsili cihaz görselleri.</sub></p>

</div>

---

## Neden?

Mi Box, istemediğin uygulamalarla gelir: Mi TV+, Mi Music, analitik servisleri, önceden yüklü yayın uygulamaları ve fazlası. Bu araç onları ağ üzerinden, root ve kablo olmadan kaldırır ya da dondurur ve istediğin zaman geri yükleyebileceğin bir yedek tutar.

<p align="center">
  <img src="docs/ui-debloat.png" alt="Temizle sekmesi" width="49%"> <img src="docs/ui-remote.png" alt="Kumanda sekmesi" width="49%">
</p>
<p align="center"><sub>Arayüz görüntüleri simüle edilmiş bir cihaza karşı alınmıştır.</sub></p>

## Özellikler

- **Kaldır veya Dondur.** Kaldır, mevcut kullanıcı için siler (`pm uninstall -k --user 0`). Dondur yalnızca uygulamayı devre dışı bırakır (`pm disable-user --user 0`) ve tamamen geri alınabilir.
- **Hazır setler.** Hafif, Telemetri ve Maks. Perf tek tıkla mantıklı bir seçim yapar. İstersen paketleri kategorilere göre elle de işaretleyebilirsin (Güvenli / İsteğe bağlı etiketiyle).
- **JSON profiller.** Seçimini `mibox_profile_*.json` olarak kaydet, başka bir kutuya yükle. Korumalı paketler yüklenirken süzülür.
- **Yedekleme ve geri yükleme.** JSON yedeği kaldırılan ve dondurulan paketleri ayrı ayrı, animasyon hızlarıyla birlikte saklar. Her işlemden hemen sonra (iptal etsen bile) yazılır, üst çubuktaki **Hızlı geri yükle** son işlemi geri alır.
- **Kalıntı temizliği.** Kaldırmadan sonra uygulama `/sdcard/Download` içindeki `.apk`, `.apkm`, `.xapk`, `.tmp` ve `.log` dosyalarını, ayrıca kaldırılan paketlerin `Android/data`, `obb` ve `media` klasörlerini tarar. Neyin silineceğini sen seçersin, her yol önce bir izin listesinden geçer.
- **Güvenlik ağı.** Korumalı paketler (ana ekran / launcher, ayarlar, Play Hizmetleri, `com.droidlogic*` ve fazlası) asla kaldırılamaz. Deneme modu, onay penceresi ve iptal düğmesi var.
- **Cihazlar.** Birden fazla kutuyu etiketle `mibox_devices.json` dosyasına kaydet, **Ağda ara** ile bul (/24 ağında 5555 portunda ADB arar).
- **Cihaz bilgisi ve ayar.** Model, Android sürümü, boş `/data`, canlı RAM, önbellek temizleme, animasyon hızı (0.0x / 0.5x / 1.0x), isteğe bağlı dexopt ve sonda yeniden başlatma.
- **Kumanda sekmesi.** Yön tuşları, sistem ve medya tuşları, metin gönderme ve PNG ekran görüntüsü (`mibox_screenshot_*.png`).
- **Paket listesi.** Arama, Güvenli / İsteğe bağlı filtresi, cihazda olmayan paketleri gösterme, metin dosyasına aktarma ve bilinmeyen paketleri GitHub sorun kaydı (issue) için kopyalama.
- **Güncelleme kontrolü.** Yeni sürüm çıkınca uygulama haber verir.
- **Canlı günlük (log)** paneli, ayrıca `mibox_debloater.log` dosyasına yazılır. Türkçe ve İngilizce arayüz, [Project Fluent](https://projectfluent.org/) ile.

## Hızlı başlangıç

1. **Mi Box'ta hata ayıklamayı aç:** Ayarlar, Cihaz Tercihleri, Hakkında, *Derleme*'ye 7 kez bas. Sonra Geliştirici seçenekleri'nden **Ağ hata ayıklama**'yı aç.
2. Ağ ayarlarından **Mi Box IP adresini** bul (ya da uygulamadaki **Ağda ara**'yı kullan).
3. [Son sürümden](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) sistemine uygun dosyayı indir ve aynı ağdaki bir bilgisayarda çalıştır. Sürüm arşivleri ADB'yi (`platform-tools`) içerir, ayrıca bir şey kurmana gerek yok. `platform-tools` klasörünü uygulamanın yanında tut.
  - Windows: `Mi-Box-Debloater-vX.Y.Z-windows-x64.zip`
  - Linux: `...-linux-x64.tar.gz`
  - macOS (Apple Silicon): `...-macos-arm64.tar.gz`
4. IP'yi gir, **Bağlan**'a bas ve ilk seferde TV'deki hata ayıklama isteğini onayla.
5. Bir hazır set ya da kendi seçimini yap, sonra **Debloat**'a bas.

## Kaldırma nasıl çalışır

Paketler yalnızca mevcut kullanıcı için kaldırılır, APK sistem bölümünde durur ve fabrika ayarlarına dönmek tüm sistem uygulamalarını geri getirir. **Geri yükle**, paketleri `cmd package install-existing` (kaldırılanlar) veya `pm enable` (dondurulanlar) ile geri getirir. Kendi yüklediğin uygulamaları Play Store'dan yeniden kurman gerekebilir, uygulama hangileri olduğunu söyler. Sorumluluk sana aittir; Hafif set ve Deneme moduyla başlaman iyi olur.

## Dosyalar nereye kaydedilir

Her şey uygulamayı başlattığın klasöre yazılır: `mibox_backup_*.json`, `mibox_profile_*.json`, `mibox_screenshot_*.png`, `mibox_packages_*.txt`, `mibox_devices.json` ve `mibox_debloater.log`.

## Çeviriler

Çeviriler amaca göre bölünmüştür (Fluent biçimi):

- **Uygulama:** `src/locales/<dil>/*.ftl`, her ekran için bir dosya: `common`, `debloat`, `restore`, `device`, `remote`, `leftovers` ve `log` (canlı günlük satırları). İkili dosyanın içine gömülür.
- **Site:** `docs/i18n/<dil>.ftl` (`site-*` anahtarları). Site `docs/` klasöründen yayınlandığı için kendi dosyalarını kullanır; sitenin alıntıladığı birkaç uygulama etiketi `site-ref-*` mesajlarındadır ve uygulamadan ayrışırsa test başarısız olur.

Uygulama ilk açılışta sistem dilini seçer (desteklenmiyorsa İngilizce) ve elle yaptığın seçimi `mibox_settings.json` içinde hatırlar. Bir çeviride eksik metin varsa onlar İngilizce gösterilir ve uygulama kaç tane olduğunu söyler. Sitedeki paket adları da aynı `.ftl` dosyalarındadır (`site-pkg-*`).

Bir çeviriyi düzeltmek için ilgili `.ftl` dosyasını düzenlemen yeter. Yeni dil eklemek için `src/locales/en/` klasörünü ve `docs/i18n/en.ftl` dosyasını kopyala, değerleri çevir (anahtarlar aynı kalsın), `src/i18n.rs` içindeki `Lang`'a bir seçenek (ve dosya listesi), `src/main.rs`'e bir düğme ve `docs/index.html` içindeki `LANGS` listesine dil kodunu ekle. Siteyi yerelde denemek için `python3 -m http.server -d docs` çalıştır (sayfa `.ftl` dosyalarını fetch eder). `cargo test` her dilde aynı anahtarların olduğunu, hiçbir mesajın tekrarlanmadığını ya da kullanılmadan kalmadığını ve uygulama ile sitede kullanılan her anahtarın var olduğunu denetler. Arapça ve CJK gibi Latin olmayan yazılar için egui'ye ayrıca font eklemek gerekir.

## Paket önerisi

Listede olmayan bir paket mi buldun? Paket listesi sekmesinde **Bilinmeyen paketleri kopyala**'yı kullan ve yeni bir [sorun kaydı (issue)](https://github.com/bxiefr/Mi-Box-Debloater/issues) olarak yapıştır. Paket tablosu `src/data.rs` içindedir.

## Kaynaktan derleme

```
cargo run --release
cargo test
```

Güncel bir kararlı (stable) Rust araç zinciri gerekir. Linux'ta ayrıca X11/Wayland, OpenGL kütüphaneleri ve `PATH` üzerinde ya da çalıştırılabilir dosyanın yanındaki `platform-tools` klasöründe ADB gerekir.

## Sürümler

`v1.2.0` gibi bir etiket gönderince GitHub Actions iş akışı clippy ve testleri çalıştırır, `platform-tools` dahil Windows, Linux ve macOS (Apple Silicon) için derler ve sürüm yayınlar. Actions (İşlemler) sekmesinden elle de başlatılabilir.

## Lisans

[MIT](LICENSE)
