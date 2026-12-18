<div align="center">

# SORA BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**Odaklı gezinme, akıcı sekme yönetimi, şeffaf izleyici koruması, yerel Chrome eklenti desteği, akıllı otomatik güncellemeler ve modern web donanım sürücüleri için tasarlanmış; gizlilik odaklı, Zen felsefesinden ilham alan masaüstü web tarayıcısı.**

[![Lisans](https://img.shields.io/badge/Lisans-GPL--3.0-10B981?style=for-the-badge)](./LICENSE)
[![Kaynak](https://img.shields.io/badge/Kaynak-A%C3%A7%C4%B1k%20Kaynak-8B5CF6?style=for-the-badge)](#lisans--dağıtım)
[![Platform](https://img.shields.io/badge/Platform-Linux-FF9966?style=for-the-badge)](#kurulum)
[![Diller](https://img.shields.io/badge/Dil-24%20Dil%20%2B%20RTL-10B981?style=for-the-badge)](#yerelleştirme--erişilebilirlik)
[![Donanım](https://img.shields.io/badge/Web%20S%C3%BCr%C3%BCc%C3%BCleri-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-donanım-sürücüleri)

Geliştirici: **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Genel Bakış

**Sora Browser**, dikkat dağıtmayan yüzen çerçeveli Zen çalışma alanını GPU hızlandırmalı yüksek hızlı modern bir gezinme motoru ve yerleşik gizlilik korumasıyla birleştirir. İmzası olan **Midnight Ember & Electric Coral** tasarım dili üzerine kurulan Sora; sekmelerinizi düzenli tutar, medya ve video oynatımını kesintisiz sürdürür ve engellenen her izleyiciyi tek bakışta şeffaf biçimde görmenizi sağlar.

> **Açık Kaynak (GPL-3.0):** Sora Browser, **GNU General Public License v3.0** ile lisanslanmış özgür ve açık kaynaklı bir yazılımdır. Resmi sürümler doğrudan **[Releases](https://github.com/keqingexe/Sora-Browser/releases)** sayfasında yayınlanır.

![Sora Browser](./screenshots/sora-main.png)

---

## Kurulum

Resmi Linux paketleri doğrudan [Releases](https://github.com/keqingexe/Sora-Browser/releases) sayfasında yayınlanır.

### Ubuntu / Debian (`.deb`)
1. [Releases](https://github.com/keqingexe/Sora-Browser/releases) sayfasından `Sora-Browser-*-linux-amd64.deb` paketini indirin.
2. Terminal üzerinden kurun:
   ```bash
   sudo apt install ./Sora-Browser-*-linux-amd64.deb
   ```

### Fedora / RHEL / openSUSE (`.rpm`)
1. [Releases](https://github.com/keqingexe/Sora-Browser/releases) sayfasından `Sora-Browser-*-linux-x86_64.rpm` paketini indirin.
2. Terminal üzerinden kurun:
   ```bash
   sudo dnf install ./Sora-Browser-*-linux-x86_64.rpm
   ```

### Arch Linux ve Diğer Dağıtımlar (`.AppImage`)
1. [Releases](https://github.com/keqingexe/Sora-Browser/releases) sayfasından `Sora-Browser-*-x86_64.AppImage` dosyasını indirin.
2. Kalıcı bir klasöre taşıyıp çalıştırılabilir hale getirin:
   ```bash
   mkdir -p ~/Applications
   mv ~/Downloads/Sora-Browser-*-x86_64.AppImage ~/Applications/SoraBrowser.AppImage
   chmod +x ~/Applications/SoraBrowser.AppImage
   ```
3. **Varsayılan Tarayıcı & Uygulama Menüsü Entegrasyonu:**
   - **Sora Browser → Ayarlar** bölümünü açıp **Varsayılan Yap** butonuna tıklayın (yolun geçerli kalması için önce `.AppImage` dosyasını kalıcı klasörüne taşıyın).
   - *Arch / Wayland kullanıcıları için ipucu:* AppImage dosyasını uygulama menünüze entegre etmek için **Gear Lever** veya **AppImageLauncher** da kullanabilirsiniz.

---

## Öne Çıkan Özellikler

| Alan | Yetenekler |
| :--- | :--- |
| **Zen Arayüz & Canlı Temalar** | Yüzen görünüm çerçevesi, daraltılabilir animasyonlu yan menü, kompakt mod, satır içi otomatik tamamlamalı üst adres çubuğu, hızlı komut paleti (`Ctrl+K`) ve anında değiştirilebilen 4 tema (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Zen Noir & Cream*). |
| **Sekmeler, Çalışma Alanları & Bellek Tasarrufu** | Sürükle-bırak sıralanabilir dikey sekmeler, çalışma alanları, kalıcı sabitlenmiş sekmeler, bellek kullanımını düşük tutan otomatik sekme uyutma, çoklu pencere (`Ctrl+N`), gizli pencere (`Ctrl+Shift+N`) ve canlı Görev Yöneticisi (`Shift+Esc`). |
| **Okuma & Gezinme Konforu** | Dikkat dağıtmayan yerleşik **Okuyucu Modu**, açık renkli siteler için site bazlı **Akıllı Karanlık Mod** ve yerleşik **PDF**, **DOCX** ile yerel medya/dosya görüntüleyicileri. |
| **Gizlilik Kalkanı & Reklam Engelleyici** | Yerleşik reklam, izleyici, telemetri ve kripto-madenci engelleme; URL takip parametresi temizleyici (`utm_*`, `fbclid`, `gclid` vb.); sekmeye özel canlı engelleme sayacı ve tek tıkla site bazlı kalkan yönetimi. |
| **Güvenlik & Şifre Kasası** | Otomatik kaydetme ve doldurma destekli şifreli yerel **Şifre Yöneticisi**, HTTPS-Only yükseltme, WebRTC IP sızıntısı koruması, 3. taraf çerez engelleme, tıklanabilir **SSL/TLS Sertifika Görüntüleyici**, sertifika yöneticisi ve tek tıkla tarama verisi temizleme. |
| **Kolay Geçiş** | Chrome, Firefox, Brave, Zen, Edge, Chromium, Vivaldi veya Opera'daki yer imlerinizi, geçmişinizi, çerezlerinizi ve kayıtlı girişlerinizi tek tıkla Sora'ya aktarın. |
| **Medya, Kodekler & Ses Motoru** | Geniş web medya desteği ve Widevine DRM uyumluluğunun yanında; **%0–%300 Ses Yükseltici**, **150Hz Bas Güçlendirme**, Saf Ses modu, sekme susturma ve Resim İçinde Resim (PiP) sunan yüzen medya paneli. |
| **Chrome Web Mağazası Eklentileri** | Chrome Web Mağazası'ndan `.crx` eklenti kurulumu, URL/ID ile doğrudan yükleme veya yerel `.crx` paket desteği. |
| **Web Donanım Sürücüleri** | **WebHID**, **WebUSB**, **WebSerial** ve **WebBluetooth** desteğiyle tarayıcı tabanlı klavye, fare ve çevre birimi yapılandırıcılarıyla doğrudan uyumlu. |
| **Akıllı Otomatik Güncelleyici** | Kurulum türünüzü (`.AppImage`, `.deb` veya `.rpm`) otomatik algılar ve yeni sürüm çıktığında üst çubukta tek tıkla güncelleme imkânı sunar. |
| **24 Dil Desteği + RTL** | İlk açılışta sistem dilini otomatik algılama, Arapça için tam sağdan sola (RTL) yerleşim ve 24 tam çevrilmiş dil arasında yeniden başlatmadan anında geçiş. |

---

## Arayüz & Çalışma Alanı Deneyimi

- **Minimal Başlık Çubuğu:** Çerçevesiz sade üst şerit, hızlı yan panel aç/kapa (`Ctrl+B`) ve pencere kontrolleri.
- **Daraltılabilir Zen Yan Menüsü:** Gezinme butonları, Medya & Ses Motoru, Çalışma Alanları, Yer İmleri & Klasörler, Sabitlenmiş Sekmeler, Dikey Sekmeler, Gizlilik Kalkanı, İndirmeler, Geçmiş, Eklentiler ve Ayarlar tek bir akıcı panelde.
- **Akıllı Üst Adres Çubuğu:** Sık ziyaret edilen siteler, geçmiş ve önceki aramaları birleştiren satır içi otomatik tamamlama, tek tıkla SSL sertifika inceleme ve yer imi ekleme.

---

## Yerelleştirme & Erişilebilirlik

Sora ilk açılışta işletim sisteminizin dilini otomatik algılar (eşleşmezse İngilizce açılır) ve şu **24 dili** eksiksiz olarak destekler:

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

---

## Web Donanım Sürücüleri

Sora; *Wooting Wootility*, *VIA/QMK*, *Vial*, *Keychron Launcher*, *Lamzu*, *Pulsar*, *VGN* ve *Attack Shark* gibi tarayıcı tabanlı donanım yapılandırıcıları için yerleşik **WebHID**, **WebUSB**, **WebSerial** ve **WebBluetooth** cihaz seçicileri sunar. Linux sistemlerde cihazınızın görünmesi için ilgili donanımın standart `udev` kurallarının tanımlı olması yeterlidir.

---

## Geliştirici

- **Yazar & Geliştirici:** Yuheng Keqing (`@keqingexe`)
- **Instagram:** [@kaiser.der_nacht](https://www.instagram.com/kaiser.der_nacht/)
- **İletişim:** `yuhengkeqing.exe@gmail.com`

---

## Lisans & Dağıtım

**GNU General Public License v3.0 (GPL-3.0-or-later)**

Telif Hakkı © 2026 **Yuheng Keqing (`@keqingexe`)**.

Sora Browser özgür ve açık kaynaklı bir yazılımdır:
- Kaynak kodu inceleyebilir, değiştirebilir ve **GNU GPL v3.0** şartları altında paylaşabilirsiniz.
- Katkılar ve hata bildirimleri **[keqingexe/Sora-Browser](https://github.com/keqingexe/Sora-Browser)** üzerinden memnuniyetle kabul edilir.
- Resmi paketler GitHub Actions tarafından otomatik derlenip **[Releases](https://github.com/keqingexe/Sora-Browser/releases)** sayfasında yayınlanır.

Tam lisans metni için [LICENSE](./LICENSE) dosyasına bakın.
