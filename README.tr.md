<div align="center">

<img width="512" height="512" alt="logo" src="https://github.com/user-attachments/assets/df5cbc5c-ae15-4703-9751-b50fcd97082a" />

# Mi Box Debloater

**Xiaomi Mi Box / Android TV için basit masaüstü arayüzlü (GUI) debloater ve optimizer. Rust + egui, tek dosya.**

[![Release](https://img.shields.io/github/v/release/bxiefr/Mi-Box-Debloater?logo=github&color=2ea44f)](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/bxiefr/Mi-Box-Debloater/build.yml?logo=githubactions&logoColor=white&label=build)](https://github.com/bxiefr/Mi-Box-Debloater/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024-orange?logo=rust)](https://www.rust-lang.org/)

[English](README.md) · **Türkçe**

[İndir](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) · [Hata bildir](https://github.com/bxiefr/Mi-Box-Debloater/issues)

</div>

---

## Neden?

Mi Box; Mi TV+, Mi Music, analitik servisleri ve önceden yüklü yayın uygulamaları gibi istemediğin uygulamalarla gelir. Bu araç onları ağ üzerinden, geri yüklenebilir bir yedek alarak kaldırır.

## Özellikler

- Hangi paketlerin kaldırılacağını kategoriye göre kendin seç, her paketin yanında güvenli / isteğe bağlı etiketi var
- Canlı log paneli (`mibox_debloater.log` dosyasına da yazılır)
- Deneme modu (dry-run), onay penceresi, iptal düğmesi
- Yedekleme ve geri yükleme. Yedek biçimi düz JSON ve eski Python sürümüyle aynı
- Korumalı paketler (launcher, ayarlar, Play Services, `com.droidlogic*` vb.) asla kaldırılamaz
- Daha hızlı arayüz: animasyon hızı ayarı, isteğe bağlı dexopt
- Paket listesini dışa aktarma
- Türkçe ve İngilizce arayüz

## Hızlı başlangıç

1. **Mi Box'ta hata ayıklamayı aç:** Ayarlar, Cihaz Tercihleri, Hakkında, *Derleme* üzerine 7 kez bas. Sonra Geliştirici seçenekleri'nden **Ağ hata ayıklama**'yı aç.
2. **Mi Box IP adresini** ağ ayarlarından bul.
3. [Son sürümden](https://github.com/bxiefr/Mi-Box-Debloater/releases/latest) sistemine uygun dosyayı indir ve aynı ağdaki bir bilgisayarda çalıştır.
   - **Windows:** `Mi-Box-Debloater-vX.Y.Z-windows-x64.zip`. Çıkar ve `platform-tools` klasörünü exe'nin yanında bırak. ADB içinde, ayrıca bir şey kurman gerekmez.
   - **Linux / macOS:** sistemine uygun `.tar.gz`. ADB (`platform-tools`) `PATH`'te olmalı ya da `platform-tools` klasörünü binary'nin yanına koy.
4. IP'yi gir, **Bağlan**'a bas, ilk seferde TV ekranındaki hata ayıklama iznini onayla.
5. Seçimi gözden geçir ve **Temizle**'ye bas.

## Kaldırma nasıl çalışır

Paketler yalnızca mevcut kullanıcı için kaldırılır (`pm uninstall -k --user 0`), APK sistem bölümünde kalır. Her çalıştırmada bir `mibox_backup_*.json` dosyası yazılır ve **Geri yükle** paketleri `cmd package install-existing` ile geri getirir. Sonradan kendin yüklediğin uygulamaları Play Store'dan tekrar kurman gerekebilir, uygulama bunları sana söyler.

## Kaynaktan derleme

```
cargo run --release
cargo test
```

Güncel bir stable Rust araç zinciri gerekir. Linux'ta ayrıca olağan X11/Wayland ve OpenGL kütüphaneleri lazım.

## Sürümler

`v1.2.0` gibi bir etiket (tag) gönderince GitHub Actions iş akışı testleri çalıştırır, Windows, Linux ve macOS (Apple silicon) için derler ve sürüm yayınlar. Actions sekmesinden elle de başlatılabilir.

## Lisans

[MIT](LICENSE)
