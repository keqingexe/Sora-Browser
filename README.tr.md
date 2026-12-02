<div align="center">

# VELLUM BROWSER

**[🇬🇧 English](./README.md)** · **[🇹🇷 Türkçe](./README.tr.md)**

**Odaklı gezinme, akıcı sekme yönetimi, şeffaf izleyici koruması, yerel Chrome eklenti desteği ve modern web donanım sürücüleri için tasarlanmış; gizlilik odaklı, Zen felsefesinden ilham alan masaüstü web tarayıcısı.**

[![Lisans](https://img.shields.io/badge/Lisans-Kapal%C4%B1%20Kaynak%20%7C%20T%C3%BCm%20Haklar%C4%B1%20Sakl%C4%B1d%C4%B1r-FF5E5B?style=for-the-badge)](./LICENSE)
[![Kaynak](https://img.shields.io/badge/Kaynak-Closed--Source-131620?style=for-the-badge)](#lisans--dağıtım)
[![Platformlar](https://img.shields.io/badge/Platformlar-Windows%20%7C%20Linux-FF9966?style=for-the-badge)](#kurulum)
[![Diller](https://img.shields.io/badge/Dil-24%20Dil%20%2B%20RTL-10B981?style=for-the-badge)](#yerelleştirme--erişilebilirlik)
[![Donanım](https://img.shields.io/badge/Web%20S%C3%BCr%C3%BCc%C3%BCleri-WebHID%20%7C%20WebUSB%20%7C%20WebSerial%20%7C%20WebBT-38BDF8?style=for-the-badge)](#web-donanım-sürücüleri)

Geliştirici: **[Yuheng Keqing (`@keqingexe`)](https://github.com/keqingexe)**

</div>

---

## Genel Bakış

**Vellum Browser**, dikkat dağıtmayan yüzen çerçeveli Zen çalışma alanını yüksek hızlı modern bir gezinme deneyimi ve yerleşik gizlilik korumasıyla birleştirir. İmzası olan **Midnight Ember & Electric Coral** tasarım dili üzerine kurulan Vellum; sekmelerinizi düzenli tutar, medya ve video oynatımını kesintisiz sürdürür ve engellenen her izleyiciyi tek bakışta şeffaf biçimde görmenizi sağlar.

> **Kapalı Kaynak Bildirimi:** Vellum Browser **kapalı kaynaklı özel (Proprietary — All Rights Reserved)** bir yazılımdır. Kaynak kodu kamuya açık değildir; dışarıdan katkı (PR), fork veya resmi olmayan yeniden dağıtım kabul edilmez. Resmi sürümler yalnızca **[Releases](https://github.com/keqingexe/Vellum-Browser/releases)** sayfası üzerinden yayınlanır.

---

## Kurulum

### Windows
1. [Releases](https://github.com/keqingexe/Vellum-Browser/releases) sayfasından `Vellum Browser Setup *.exe` kurulum dosyasını (veya Portable `.exe` sürümünü) indirin.
2. Kurulumu çalıştırın ve **Ayarlar** bölümünden **Vellum Browser**'ı varsayılan tarayıcınız olarak ayarlayın.

### Linux (Ubuntu / Debian)
1. [Releases](https://github.com/keqingexe/Vellum-Browser/releases) sayfasından `.deb` paketini indirin.
2. Terminal üzerinden kurun:
   ```bash
   sudo apt install ./vellum-browser-desktop_*.deb
   ```

### Linux (Arch Linux / Diğer Dağıtımlar — AppImage)
1. [Releases](https://github.com/keqingexe/Vellum-Browser/releases) sayfasından `.AppImage` dosyasını indirin.
2. Kalıcı bir klasöre taşıyıp çalıştırılabilir hale getirin:
   ```bash
   mkdir -p ~/Applications
   mv ~/Downloads/Vellum-Browser-*.AppImage ~/Applications/VellumBrowser.AppImage
   chmod +x ~/Applications/VellumBrowser.AppImage
   ```
3. **Varsayılan Tarayıcı & Uygulama Menüsü Entegrasyonu:**
   - **Vellum Browser → Ayarlar** bölümünü açın ve **Varsayılan Yap** butonuna tıklayın (uygulama yolunun geçerli kalması için önce `.AppImage` dosyasını kalıcı klasörüne taşıdığınızdan emin olun).
   - *Arch / Wayland kullanıcıları için ipucu:* AppImage dosyasını uygulama menünüze temiz biçimde entegre etmek için **Gear Lever** veya **AppImageLauncher** da kullanabilirsiniz.

---

## Öne Çıkan Özellikler

| Alan | Yetenekler |
| :--- | :--- |
| **Zen Arayüz & Canlı Temalar** | Yüzen görünüm çerçevesi, daraltılabilir animasyonlu yan menü, kompakt yan menü modu, hızlı komut paleti (`Ctrl+K`) ve anında değiştirilebilen 4 tema (*Midnight Ember & Electric Coral*, *Cyber Violet & Amethyst*, *Emerald & Liquid Gold*, *Zen Noir & Cream*). |
| **Kesintisiz Çoklu Sekme Deneyimi** | Sürükle-bırak sıralanabilir dikey sekme listesi, sekmeler arası geçişte arka plandaki YouTube/müzik oynatımını sıfırlamayan sekme izolasyonu ve son sekme kapatıldığında temiz tek sekme düzeni. |
| **Sabitlenmiş Sekmeler & Yer İmleri** | Yanlışlıkla kapatma korumalı yatay **Zen Sabitlenmiş Sekmeler** ızgarası, sağ tıkla sabitleme/kaldırma, adres çubuğu yıldız (`★`) klasör seçicisi ve açılır/kapanır **Yer İmleri & Klasörler** çekmecesi. |
| **Gizlilik Kalkanı & Reklam Engelleyici** | Yerleşik reklam, izleyici, telemetri ve kripto-madenci engelleme; URL takip parametresi temizleyici (`utm_*`, `fbclid`, `gclid` vb.); sekmeye özel canlı engelleme sayacı ve kategori dağılımı (*Reklam / İzleyici / Telemetri*); site bazlı kalkan aç/kapa ve YouTube reklam koruması. |
| **Güvenlik & Veri Kontrolü** | Otomatik HTTPS-Only yükseltme, WebRTC IP sızıntısı koruması, 3. taraf çerez engelleme, Global Privacy Control (`Sec-GPC`), yerleşik **SSL/TLS Sertifika Görüntüleyici** ve tek tıkla Tarama Verilerini Temizleme. |
| **Yüzen Medya & Ses Motoru** | Sayfa düzenini kaydırmadan doğrudan üst katmanda açılan şeffaf medya kontrol paneli — **%0–%300 Ses Yükseltici**, **150Hz Bas Güçlendirme**, Saf Ses modu, PiP Pencere (Resim İçinde Resim) ve oynatma kontrolleri. |
| **Chrome Web Mağazası Eklentileri** | Chrome Web Mağazası sayfalarında tek tıkla **"Vellum'a Ekle"** algılama, URL/ID ile doğrudan kurulum veya klasörden eklenti yükleme — eklenti açılır pencereleri ve proxy/gizlilik eklentileriyle uyumlu. |
| **Web Donanım Sürücüleri** | **WebHID**, **WebUSB**, **WebSerial** ve **WebBluetooth** desteğiyle tarayıcı tabanlı klavye, fare ve çevre birimi yapılandırıcılarıyla doğrudan uyumlu. |
| **İndirme Yöneticisi & Geçmiş** | Canlı ilerleme çubuğu, duraklat/devam ettir/iptal ve *Klasörde Göster* özellikli yüzen indirme paneli; ayrıca aranabilir kronolojik gezinme geçmişi. |
| **24 Dil Desteği + RTL** | İlk açılışta işletim sistemi dilini otomatik algılama, Arapça için tam sağdan sola (RTL) yerleşim ve Ayarlar'dan yeniden başlatma gerektirmeden anında dil değiştirme. |

---

## Arayüz & Çalışma Alanı Deneyimi

- **Minimal Başlık Çubuğu:** Çerçevesiz sade üst şerit, hızlı yan panel aç/kapa (`Ctrl+B`) ve pencere kontrolleri.
- **Daraltılabilir Zen Yan Menüsü:** Gezinme butonları, Adres/Komut Çubuğu (`Ctrl+K`), Medya & Ses Motoru, Çalışma Alanları, Yer İmleri & Klasörler, Sabitlenmiş Sekmeler, Dikey Sekmeler, Gizlilik Kalkanı, İndirmeler, Geçmiş, Eklentiler ve Ayarlar tek bir akıcı panelde.
- **Yüzen Görünüm Çerçevesi:** Web sayfalarını yumuşak köşeli modern bir çerçevede (veya Ayarlar'dan tam ekran kenarsız modda) sunar.

---

## Yerelleştirme & Erişilebilirlik

Vellum ilk açılışta işletim sisteminizin dilini otomatik algılar (eşleşmezse İngilizce açılır) ve şu **24 dili** yerleşik olarak destekler:

`Türkçe` · `English` · `Deutsch` · `Français` · `Español` · `Italiano` · `Português` · `Русский` · `日本語` · `한국어` · `中文 (简体)` · `العربية (RTL)` · `हिन्दी` · `Nederlands` · `Polski` · `Svenska` · `Norsk` · `Dansk` · `Suomi` · `Українська` · `Čeština` · `Ελληνικά` · `Bahasa Indonesia` · `Tiếng Việt`

---

## Web Donanım Sürücüleri

Vellum; *Wooting Wootility*, *VIA/QMK*, *Vial*, *Keychron Launcher*, *Lamzu*, *Pulsar*, *VGN* ve *Attack Shark* gibi tarayıcı tabanlı donanım yapılandırıcıları için yerleşik **WebHID**, **WebUSB**, **WebSerial** ve **WebBluetooth** cihaz seçicileri sunar. Linux sistemlerde cihazınızın görünmesi için ilgili donanımın standart `udev` kurallarının tanımlı olması yeterlidir.

---

## Geliştirici

- **Yazar & Geliştirici:** Yuheng Keqing (`@keqingexe`)
- **GitHub:** [https://github.com/keqingexe](https://github.com/keqingexe)

---

## Lisans & Dağıtım

**Proprietary Software — All Rights Reserved.**

Telif Hakkı © 2026 **Yuheng Keqing (`@keqingexe`)**.

Vellum Browser **kapalı kaynaklı özel bir yazılımdır**:
- Kaynak kodun veya derlenmiş paketlerin izinsiz kopyalanması, dağıtılması, değiştirilmesi, tersine mühendislik (reverse engineering) yapılması ve türevlerinin oluşturulması kesinlikle yasaktır.
- Açık kaynak katkı (PR), fork ve resmi olmayan yeniden paketlemeler **kabul edilmez**.
- Resmi sürümler **yalnızca** hak sahibi tarafından yayınlanan resmi **[Releases](https://github.com/keqingexe/Vellum-Browser/releases)** sayfasından dağıtılır.

Tüm hukuki şartlar için [LICENSE](./LICENSE) dosyasına bakın.
