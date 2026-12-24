<div align="center">

<img src="./ui/src/assets/logo.png" alt="Weasel Browser Logo" width="96" height="96" />

# WEASEL BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**Rust ve CEF 158 ile geliştirilen gizlilik odaklı, açık kaynaklı Linux masaüstü web tarayıcısı — Glance yüzen bağlantı önizlemesi, 5 bantlı Weasel Audio Studio ekolayzır, yerel Ollama ve BYOK yapay zeka kenar çubuğu, dikey çalışma alanları, şeffaf izleyici engelleme, Chrome eklenti desteği ve modern web donanım sürücüleriyle.**

[![Sürüm](https://img.shields.io/badge/S%C3%BCr%C3%BCm-v2.5.4-FF6B4A?style=for-the-badge)](https://github.com/keqingexe/WeaselBrowser/releases/tag/v2.5.4)
[![Lisans](https://img.shields.io/badge/Lisans-GPL--3.0-10B981?style=for-the-badge)](./LICENSE)
[![Kaynak](https://img.shields.io/badge/Kaynak-A%C3%A7%C4%B1k%20Kaynak-8B5CF6?style=for-the-badge)](#lisans--dağıtım)
[![Platform](https://img.shields.io/badge/Platform-Linux-FF9966?style=for-the-badge)](#kurulum)
[![Motor](https://img.shields.io/badge/Motor-Rust%20%2B%20CEF%20158-38BDF8?style=for-the-badge)](#öne-çıkan-özellikler)
[![Diller](https://img.shields.io/badge/Dil-24%20Dil%20%2B%20RTL-10B981?style=for-the-badge)](#yerelleştirme--erişilebilirlik)
[![Donanım](https://img.shields.io/badge/Web%20S%C3%BCr%C3%BCc%C3%BCleri-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-donanım-sürücüleri)

Geliştirici: **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Genel Bakış

**Weasel Browser**, dikkat dağıtmayan sade bir masaüstü çalışma alanını GPU hızlandırmalı, yüksek hızlı **Rust + CEF 158 (Chromium)** gezinme motoru ve yerleşik gizlilik korumasıyla birleştirir. 4 dinamik tema (**Midnight Coral**, **Cyber Violet**, **Emerald & Gold** ve **Noir & Cream**) ile tema değiştiğinde dock, uygulama menüsü, pencere ve ana ekran logosu otomatik olarak canlı şekilde güncellenir; sekmelerinizi ve çalışma alanlarınızı düzenli tutar, ses ve video deneyimini özel stüdyo ekolayzırıyla geliştirir ve kendi Ollama kurulumunuz veya API anahtarınızla çalışan gizli bir yapay zeka asistanı sunar.

<p align="center">
  <img src="./ui/src/assets/logo-midnight-coral.png" alt="Midnight Coral" width="72" />&nbsp;&nbsp;
  <img src="./ui/src/assets/logo-cyber-violet.png" alt="Cyber Violet" width="72" />&nbsp;&nbsp;
  <img src="./ui/src/assets/logo-emerald-gold.png" alt="Emerald & Gold" width="72" />&nbsp;&nbsp;
  <img src="./ui/src/assets/logo-noir-cream.png" alt="Noir & Cream" width="72" />
</p>

> **Açık Kaynak (GPL-3.0):** Weasel Browser, **GNU General Public License v3.0** ile lisanslanmış özgür ve açık kaynaklı bir yazılımdır. Resmi Linux paketleri GitHub Actions üzerinden derlenip doğrudan **[Releases](https://github.com/keqingexe/WeaselBrowser/releases)** sayfasında yayınlanır.

---

## Kurulum

Resmi Linux paketleri, `SHA256SUMS.txt` doğrulama özetleriyle birlikte [Releases](https://github.com/keqingexe/WeaselBrowser/releases) sayfasında yayınlanır.

### Ubuntu / Debian (`.deb`)
1. [Releases](https://github.com/keqingexe/WeaselBrowser/releases) sayfasından `Weasel-Browser-*-linux-amd64.deb` paketini indirin.
2. Terminal üzerinden kurun:
   ```bash
   sudo apt install ./Weasel-Browser-*-linux-amd64.deb
   ```

### Fedora / RHEL / openSUSE (`.rpm`)
1. [Releases](https://github.com/keqingexe/WeaselBrowser/releases) sayfasından `Weasel-Browser-*-linux-x86_64.rpm` paketini indirin.
2. Terminal üzerinden kurun:
   - **Fedora / RHEL / Nobara / Rocky / Alma:**
     ```bash
     sudo dnf install ./Weasel-Browser-*-linux-x86_64.rpm
     ```
   - **openSUSE:**
     ```bash
     sudo zypper install ./Weasel-Browser-*-linux-x86_64.rpm
     ```

### Arch Linux ve Diğer Dağıtımlar (`.AppImage`)
1. [Releases](https://github.com/keqingexe/WeaselBrowser/releases) sayfasından `Weasel-Browser-*-x86_64.AppImage` dosyasını indirin.
2. Kalıcı bir klasöre taşıyıp çalıştırılabilir hale getirin:
   ```bash
   mkdir -p ~/Applications
   mv ~/Downloads/Weasel-Browser-*-x86_64.AppImage ~/Applications/WeaselBrowser.AppImage
   chmod +x ~/Applications/WeaselBrowser.AppImage
   ```
3. **Varsayılan Tarayıcı & Uygulama Menüsü Entegrasyonu:**
   - **Weasel Browser → Ayarlar** bölümünü açıp **Varsayılan Yap** butonuna tıklayın (yolun geçerli kalması için önce `.AppImage` dosyasını kalıcı klasörüne taşıyın).
   - *Arch / Wayland kullanıcıları için ipucu:* AppImage dosyasını uygulama menünüze entegre etmek için **Gear Lever** veya **AppImageLauncher** da kullanabilirsiniz.

### Taşınabilir Arşiv (`.tar.gz`)
1. [Releases](https://github.com/keqingexe/WeaselBrowser/releases) sayfasından `Weasel-Browser-*-linux-x86_64.tar.gz` dosyasını indirin.
2. Arşivi çıkarıp çalıştırın:
   ```bash
   tar -xzf Weasel-Browser-*-linux-x86_64.tar.gz -C ~/Applications/weasel-browser
   ~/Applications/weasel-browser/weasel-app
   ```

### Flatpak / Flathub
Flatpak manifestosu ve başlatıcı betikleri depodaki [`packaging/flathub/`](./packaging/flathub/) klasöründe tutulmaktadır. Weasel, Flathub inceleme ve yayınlama sürecine hazırlık olarak Flatpak/bubblewrap uyumluluğunu aktif şekilde geliştirmektedir.

---

## Öne Çıkan Özellikler

| Alan | Yetenekler |
| :--- | :--- |
| **Sade Arayüz & Canlı Temalar** | Sürüklenebilir üst başlık çubuğu ve yerel pencere kontrollerine sahip çerçevesiz pencere, daraltılabilir animasyonlu yan menü, kompakt yan panel modu, satır içi otomatik tamamlamalı üst adres çubuğu, hızlı komut paleti (`Ctrl+K`), kalıcı pencere boyutu/konumu ve anında değiştirilebilen 4 tema (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Noir & Cream*). |
| **Glance Bağlantı Önizleme** | Mevcut sekmenizden ayrılmadan herhangi bir bağlantıyı yüzen pencerede önizleyin (`Alt+Tık` veya sağ tık → *Glance'te Aç*). `Esc` ile kapatın veya tek tıkla tam sekmeye dönüştürün. |
| **Weasel AI Kenar Çubuğu** | Hem **yerel Ollama modellerini** (yerel uç noktadan otomatik listeleme) hem de **kendi API anahtarınızı (BYOK)** (*Gemini*, *Claude*, *OpenAI* veya OpenAI uyumlu özel uç noktalar) destekleyen, isteğe bağlı aktif sayfa bağlamı okuyabilen yerleşik yapay zeka paneli. |
| **Sekmeler, Çalışma Alanları & Çoklu Pencere** | Sürükle-bırak sıralanabilir dikey sekme listesi, çalışma alanları, kalıcı sabitlenmiş sekmeler, bellek kullanımını düşük tutan otomatik sekme uyutma, sınırsız eşzamanlı pencere (`Ctrl+N`), gizli pencere (`Ctrl+Shift+N`) ve canlı Görev Yöneticisi (`Shift+Esc`). |
| **Weasel Audio Studio 2.0** | **5 bantlı ekolayzır**, tek tıkla ses ön ayarları (*Düz*, *Müzik*, *Bas*, *Ses*, *Oyun*), **%0–%400 Ses Yükseltici**, **150Hz Bas Güçlendirme**, Saf Ses modu, sekme susturma ve Resim İçinde Resim (PiP) sunan yüzen medya paneli. |
| **Okuma & Yerleşik Görüntüleyiciler** | Dikkat dağıtmayan **Okuyucu Modu**, açık renkli siteler için site bazlı **Akıllı Karanlık Mod**, genel sayfa yakınlaştırma (`Ctrl+` / `Ctrl-`) ve yerleşik **PDF**, **DOCX**, JSON/CSV/kod/görsel/medya görüntüleyicileri. |
| **Gizlilik Kalkanı & Reklam Engelleyici** | Yerleşik `adblock-rust` reklam, izleyici, telemetri ve kripto-madenci engelleme; otomatik URL takip parametresi temizleyici (`utm_*`, `fbclid`, `gclid` vb.); kategori kırılımlı sekmeye özel canlı engelleme sayacı ve tek tıkla site bazlı kalkan yönetimi. |
| **Güvenlik & Şifre Kasası** | Otomatik kaydetme ve doldurma destekli şifreli yerel **Şifre Yöneticisi**, otomatik HTTPS-Only yükseltme, WebRTC IP sızıntısı koruması, 3. taraf çerez engelleme, tıklanabilir **SSL/TLS Sertifika Görüntüleyici**, sertifika yöneticisi ve tek tıkla tarama verisi temizleme. |
| **Kolay Geçiş** | Chrome, Firefox, Brave, Edge, Chromium, Vivaldi, Opera ve diğer uyumlu Chromium/Firefox profillerindeki yer imlerinizi, geçmişinizi, çerezlerinizi ve kayıtlı girişlerinizi tek tıkla Weasel'a aktarın. |
| **Medya & Kodek Desteği** | CEF 158 üzerinden geniş modern web medya desteği (H.264/AAC/MP3) ve otomatik Widevine DRM algılama (`UserData/WidevineCdm`). |
| **Chrome Web Mağazası Eklentileri** | Chrome Web Mağazası'ndan `.crx` eklenti kurulumu, URL/ID ile doğrudan yükleme veya yerel `.crx` paket desteği (açılır pencere ve içerik betiği desteğiyle). |
| **Web Donanım Sürücüleri** | **WebHID**, **WebUSB**, **WebSerial** ve **WebBluetooth** desteğiyle tarayıcı tabanlı klavye, fare ve çevre birimi yapılandırıcılarıyla doğrudan uyumlu. |
| **Akıllı Otomatik Güncelleyici** | Kurulum türünüzü (`.AppImage`, `.deb` veya `.rpm`) otomatik algılar, `SHA256SUMS.txt` doğrulaması yapar ve yeni sürüm çıktığında tek tıkla güncelleme imkânı sunar. |
| **24 Dil Desteği + RTL** | İlk açılışta sistem dilini otomatik algılama, Arapça için tam sağdan sola (RTL) yerleşim ve 24 tam çevrilmiş dil arasında yeniden başlatmadan anında geçiş. |

---

## Arayüz & Çalışma Alanı Deneyimi

- **Sürüklenebilir Üst Başlık Çubuğu:** Pencereyi rahatça taşımanızı, yan menüyü açıp kapatmanızı (`Ctrl+B`), Weasel AI panelini açmanızı ve küçültme/büyütme/kapatma kontrollerine ulaşmanızı sağlayan çerçevesiz sade üst şerit.
- **Kalıcı Pencere Boyutu & Konumu:** İlk açılışta tam boyutta açılır; sonraki açılışlarda tekli ve çoklu monitör kurulumlarında en son bıraktığınız pencere boyutunu, konumunu ve tam ekran durumunu hatırlar.
- **Daraltılabilir Dikey Yan Menü:** Gezinme butonları, Medya & Audio Studio, Çalışma Alanları, Yer İmleri & Klasörler, Sabitlenmiş Sekmeler, Dikey Sekmeler, Gizlilik Kalkanı, İndirmeler, Geçmiş, Eklentiler ve Ayarlar tek bir akıcı panelde.
- **Akıllı Üst Adres Çubuğu:** Sık ziyaret edilen siteler, geçmiş ve önceki aramaları birleştiren satır içi otomatik tamamlama, tek tıkla SSL sertifika inceleme ve yer imi ekleme.
- **Glance Yüzen Önizleme:** Sekme çubuğunu doldurmadan kaynakları, makaleleri ve bağlantıları hızlıca incelemek için yüzen önizleme katmanı.

---

## Weasel AI & Gizlilik

**Weasel AI** kenar çubuğu tamamen isteğe bağlıdır ve kullanıcı kontrolü merkeze alınarak tasarlanmıştır:

- **Yerel Ollama Modu:** Doğrudan yerel Ollama sunucunuza bağlanır, kurulu modelleri otomatik listeler ve bulut bağımlılığı olmadan sohbet etmenizi sağlar.
- **BYOK API Modu:** **Google Gemini**, **Anthropic Claude**, **OpenAI** veya **OpenAI uyumlu özel bir HTTPS uç noktası** için kendi API anahtarınızı kullanabilirsiniz.
- **Gizlilik Korumaları:** API anahtarları arayüzde maskelenir ve hiçbir zaman açık biçimde kaydedilmez/loglanmaz. Şifresiz veri aktarımını önlemek için uzak uç noktalarda düz HTTP engellenir.
- **Aktif Sayfa Bağlamı:** İsterseniz Weasel AI'dan bir sayfayı özetlemesini veya yanıtlamasını istediğinizde aktif sekmedeki okunabilir metni bağlam olarak gönderebilirsiniz.

---

## Klavye Kısayolları

| Kısayol | İşlev |
| :--- | :--- |
| `Ctrl+B` | Yan menüyü aç / kapat |
| `Ctrl+K` | Hızlı komut paletini aç |
| `Ctrl+N` | Yeni bağımsız pencere aç |
| `Ctrl+Shift+N` | Yeni gizli pencere aç |
| `Alt+Tık` | Bağlantıyı **Glance** yüzen önizlemede aç |
| `Esc` | **Glance** önizlemesini kapat |
| `Shift+Esc` | Canlı Görev Yöneticisini aç |
| `Ctrl++` / `Ctrl+-` | Aktif sayfayı yakınlaştır / uzaklaştır |

---

## Yerelleştirme & Erişilebilirlik

Weasel ilk açılışta işletim sisteminizin dilini otomatik algılar (eşleşmezse İngilizce açılır) ve şu **24 dili** eksiksiz olarak destekler:

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

---

## Web Donanım Sürücüleri

Weasel; *Wooting Wootility*, *VIA/QMK*, *Vial*, *Keychron Launcher*, *Lamzu*, *Pulsar*, *VGN* ve *Attack Shark* gibi tarayıcı tabanlı donanım yapılandırıcıları için yerleşik **WebHID**, **WebUSB**, **WebSerial** ve **WebBluetooth** cihaz seçicileri sunar. Linux sistemlerde cihazınızın görünmesi için ilgili donanımın standart `udev` kurallarının tanımlı olması yeterlidir.

---

## Geliştirici

- **Yazar & Geliştirici:** Yuheng Keqing (`@keqingexe`)
- **Instagram:** [@kaiser.der_nacht](https://www.instagram.com/kaiser.der_nacht/)
- **İletişim:** `yuhengkeqing.exe@gmail.com`

---

## Lisans & Dağıtım

**GNU General Public License v3.0 (GPL-3.0-or-later)**

Telif Hakkı © 2026 **Yuheng Keqing (`@keqingexe`)**.

Weasel Browser özgür ve açık kaynaklı bir yazılımdır:
- Kaynak kodu inceleyebilir, değiştirebilir ve **GNU GPL v3.0** şartları altında paylaşabilirsiniz.
- Katkılar ve hata bildirimleri **[keqingexe/WeaselBrowser](https://github.com/keqingexe/WeaselBrowser)** üzerinden memnuniyetle kabul edilir.
- Resmi paketler GitHub Actions tarafından otomatik derlenip **[Releases](https://github.com/keqingexe/WeaselBrowser/releases)** sayfasında yayınlanır.

Tam lisans metni için [LICENSE](./LICENSE) dosyasına bakın.
