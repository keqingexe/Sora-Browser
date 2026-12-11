import { EN_TRANSLATIONS, type TranslationDict, type TranslationKey } from './en';
import { WESTERN_LOCALES } from './locales/western';
import { NORTHERN_LOCALES } from './locales/northern';
import { EASTERN_LOCALES } from './locales/eastern';
import { ASIAN_LOCALES } from './locales/asian';

export { EN_TRANSLATIONS, type TranslationDict, type TranslationKey };

export type LanguageCode =
  | 'tr'
  | 'en'
  | 'de'
  | 'fr'
  | 'es'
  | 'it'
  | 'pt'
  | 'ru'
  | 'ja'
  | 'ko'
  | 'zh'
  | 'ar'
  | 'hi'
  | 'nl'
  | 'pl'
  | 'sv'
  | 'no'
  | 'da'
  | 'fi'
  | 'uk'
  | 'cs'
  | 'el'
  | 'id'
  | 'vi';

export type LanguagePreference = 'auto' | LanguageCode;

export const SUPPORTED_LANGUAGES: { code: LanguageCode; nativeName: string; rtl?: boolean }[] = [
  { code: 'tr', nativeName: 'Türkçe' },
  { code: 'en', nativeName: 'English' },
  { code: 'de', nativeName: 'Deutsch' },
  { code: 'fr', nativeName: 'Français' },
  { code: 'es', nativeName: 'Español' },
  { code: 'it', nativeName: 'Italiano' },
  { code: 'pt', nativeName: 'Português' },
  { code: 'ru', nativeName: 'Русский' },
  { code: 'ja', nativeName: '日本語' },
  { code: 'ko', nativeName: '한국어' },
  { code: 'zh', nativeName: '中文 (简体)' },
  { code: 'ar', nativeName: 'العربية', rtl: true },
  { code: 'hi', nativeName: 'हिन्दी' },
  { code: 'nl', nativeName: 'Nederlands' },
  { code: 'pl', nativeName: 'Polski' },
  { code: 'sv', nativeName: 'Svenska' },
  { code: 'no', nativeName: 'Norsk' },
  { code: 'da', nativeName: 'Dansk' },
  { code: 'fi', nativeName: 'Suomi' },
  { code: 'uk', nativeName: 'Українська' },
  { code: 'cs', nativeName: 'Čeština' },
  { code: 'el', nativeName: 'Ελληνικά' },
  { code: 'id', nativeName: 'Bahasa Indonesia' },
  { code: 'vi', nativeName: 'Tiếng Việt' },
];

const TR_TRANSLATIONS: TranslationDict = {
  newTab: 'Yeni Sekme',
  searchPlaceholder: "Web'de arayın veya bir adres girin...",
  sidebarSearchPlaceholder: 'Ara veya URL gir...',
  general: 'Genel',
  back: 'Geri',
  forward: 'İleri',
  reload: 'Yenile',
  closeTab: 'Sekmeyi Kapat',
  pinTab: 'Sekmeyi Sabitle',
  unpinTab: 'Sabitlemeyi Kaldır',
  minimize: 'Küçült',
  maximize: 'Ekranı Kapla',
  restore: 'Önceki Boyut',
  close: 'Kapat',
  toggleSidebar: 'Yan Paneli Daralt / Genişlet (Ctrl+B)',
  bookmarks: 'Yer İmleri',
  addBookmark: 'Yer İmi Ekle',
  editBookmark: 'Yer İmini Düzenle',
  save: 'Kaydet',
  remove: 'Kaldır',
  newFolder: 'Yeni Klasör',
  folderNamePlaceholder: 'Klasör adı...',
  add: 'Ekle',
  all: 'Tümü',
  noBookmarksInFolder: 'Bu klasörde yer imi yok.',
  openInNewTab: 'Yeni Sekmede Aç',
  shield: 'Kalkan',
  shieldOnSite: 'Bu sitede kalkan aktif',
  shieldOffSite: 'Bu sitede kalkan kapalı',
  generalProtection: 'Genel Koruma',
  categoryAd: 'Reklam',
  categoryTracker: 'İzleyici',
  categoryTelemetry: 'Telemetri',
  blockedDomains: 'Engellenen Alan Adları',
  noBlockedYet: 'Bu sayfada henüz engellenen istek yok.',
  downloads: 'İndirmeler',
  noDownloadsYet: 'Henüz indirilen dosya yok',
  history: 'Geçmiş',
  searchHistoryTitle: 'Arama ve Gezinme Geçmişi',
  clearAllHistory: 'Tüm Geçmişi Temizle',
  searchInHistory: 'Geçmişte ara...',
  noHistoryYet: 'Henüz arama veya gezinme geçmişiniz bulunmuyor.',
  noMatchingHistory: 'Aramanızla eşleşen geçmiş kaydı bulunamadı.',
  webSearch: 'Web Araması',
  recentSearchesVisits: 'Son Aramalar ve Ziyaretler',
  mediaEngine: 'Medya ve Ses Motoru',
  playbackControl: 'Oynatma Kontrolü',
  volumeBooster: 'Ses Yükseltici',
  reset: 'Sıfırla',
  bassBoost: 'Bas Güçlendirme',
  audioOnly: 'Sadece Ses',
  pipWindow: 'PiP Pencere',
  extensions: 'Eklentiler',
  extensionStoreTitle: 'Eklenti Mağazası ve Yöneticisi',
  extensionStoreSubtitle: 'Chrome Web Mağazası URL veya 32 haneli ID ile .crx eklenti kurun ya da paketsiz yükleyin.',
  installedCount: 'Yüklü',
  pasteCrxPlaceholder: 'Chrome Web Mağazası URL veya Eklenti ID yapıştırın...',
  installToSora: "Sora'ya Kur",
  installing: 'Kuruluyor...',
  installThisToSora: "Sora'ya Kur",
  installedInSora: "Sora'da Kurulu ✓",
  openChromeWebStore: 'Chrome Web Mağazasını Aç',
  loadUnpacked: 'Paketsiz Yükle',
  noExtensionsYet: 'Henüz yüklü eklenti yok',
  openPopup: 'Arayüzü Aç',
  settings: 'Ayarlar',
  settingsCenterTitle: 'Sora Ayarlar Merkezi',
  settingsCenterSubtitle: 'Görünüm, dil, arama motoru, gizlilik kalkanı, SSL/TLS sertifikaları ve performans.',
  appearanceAndLanguage: 'Görünüm ve Dil',
  appLanguage: 'Uygulama Dili',
  appLanguageDesc: 'Sora Browser arayüz dilini seçin.',
  systemDefaultAuto: 'Sistem Dili (Otomatik)',
  compactSidebar: 'Kompakt Yan Panel',
  compactSidebarDesc: 'Yan paneli simge modunda daraltarak maksimum web alanı açın.',
  floatingFrame: 'Yüzen Çerçeve Boşluğu',
  floatingFrameDesc: '8px Zen yüzen çerçeve boşluğu ve yuvarlatılmış köşeleri etkinleştirin.',
  searchAndStartup: 'Arama ve Başlangıç',
  defaultSearchEngine: 'Varsayılan Arama Motoru',
  defaultSearchEngineDesc: 'Adres çubuğu ve yeni sekme aramasında kullanılacak arama motoru.',
  showQuickAccess: 'Yeni Sekmede Hızlı Erişim Kısayolları',
  showQuickAccessDesc: 'Yeni sekme sayfasındaki 8 öğeli hızlı erişim ızgarasını gösterin veya gizleyin.',
  privacySecurityCerts: 'Gizlilik, Güvenlik ve Sertifikalar',
  httpsOnly: 'Otomatik HTTPS Yükseltme (HTTPS-Only)',
  httpsOnlyDesc: 'Güvensiz HTTP isteklerini webRequest üzerinden otomatik HTTPS adresine yönlendirir.',
  webrtcProtection: 'WebRTC IP Sızıntısı Koruması',
  webrtcProtectionDesc: 'Yerel IP adresinizin WebRTC üzerinden dışarı sızmasını engeller.',
  blockThirdPartyCookies: 'Üçüncü Taraf Çerezlerini Engelle',
  blockThirdPartyCookiesDesc: 'Alt kaynaklardaki izleme amaçlı Cookie / Set-Cookie başlıklarını temizler.',
  certManager: 'Sertifika Yöneticisi (SSL / TLS)',
  certManagerDesc: 'Güvenilir kök sertifika otoritelerini ve aktif site güvenliğini inceleyin.',
  viewCertificates: 'Sertifikaları Görüntüle',
  certModalTitle: 'SSL / TLS Sertifika Görüntüleyici',
  certRootCountPrefix: 'Kayıtlı güvenilir kök sertifika otoritesi:',
  certLastVisitedSite: 'Son Ziyaret Edilen Site Bağlantısı:',
  certSearchPlaceholder: 'Kök sertifika otoritesi veya parmak izi ara...',
  certNoMatch: 'Eşleşen sertifika bulunamadı.',
  certLoading: 'Sertifika listesi yükleniyor...',
  certTrustedRoot: 'Güvenilir Kök',
  clearBrowsingData: 'Tarama Verilerini Temizle',
  clearBrowsingDataDesc: 'Önbellek, çerezler ve yerel arama/gezinme geçmişini tek tıkla sıfırlayın.',
  clearDataBtn: 'Verileri Temizle',
  cleared: 'Temizlendi ✓',
  performanceAndEngine: 'Performans ve Motor',
  memorySaver: 'Akıllı Sekme Uyutma (Bellek Tasarrufu)',
  memorySaverDesc: 'Arka planda boşta kalan sekmeleri uyutarak bellek kullanımını düşürür.',
  gpuAcceleration: 'Donanım Hızlandırma (GPU)',
  gpuAccelerationDesc: 'Chromium GPU donanım hızlandırma ve ekran yenileme hızı (Native Hz) aktif.',
  gpuActive: 'GPU Aktif',
  userProfileData: 'Kullanıcı Profili ve Veriler',
  userProfileDataDesc: 'Çerezlerin, eklentilerin ve ayarların tutulduğu yerel profil klasörünü açın.',
  openUserDataFolder: 'Veri Klasörünü Aç',
  aboutLicenses: 'Hakkında ve Üçüncü Taraf Lisans Bildirimleri (sora://about)',
  aboutSubtitle: 'Sora · Gizlilik Odaklı Masaüstü Web Tarayıcısı',
  themeMidnightDesc: 'Varsayılan · Derin lacivert ve elektrik mercan',
  themeVioletDesc: 'Gece moru ve neon ametist',
  themeEmeraldDesc: 'Derin zümrüt ve sıvı altın',
  themeZenDesc: 'Mat siyah ve sıcak krem',
  folderGeneral: 'Genel',
  folderDevelopment: 'Geliştirme',
  folderCollection: 'Koleksiyon',
  completed: 'Tamamlandı',
  cancelled: 'İptal Edildi',
  paused: 'Duraklatıldı',
  defaultBrowserTitle: 'Varsayılan Tarayıcı',
  defaultBrowserDesc: 'Bağlantıların doğrudan Sora ile açılması için sistem varsayılanı yapın.',
  makeDefaultBrowser: 'Varsayılan Yap',
  isDefaultBrowserBadge: 'Varsayılan Tarayıcı ✓',
  notNow: 'Şimdi Değil',
  createDesktopShortcut: 'Masaüstüne Kısayol Ekle',
  desktopShortcutCreated: 'Kısayol Masaüstüne Eklendi',
  developerFeedbackNote: 'Sora Browser aktif olarak geliştirilmeye devam ediyor. Bulduğunuz hataları veya önerilerinizi yukarıdaki e-posta adresi ya da Instagram üzerinden bana yazabilirsiniz.',
  stopLoading: 'Yüklemeyi Durdur',
  hidWantsConnect: 'bir HID / Fare cihazına bağlanmak istiyor',
  hidNoDevices: 'Uyumlu HID cihazı bulunamadı',
  hidCheckCable: 'Farenizin kablosunun veya 2.4 GHz alıcısının takılı olduğundan emin olun.',
  hidReady: 'Hazır',
  hidPermRequired: 'İzin Gerekli',
  hidLinuxPermTitle: 'Linux cihaz yazma izni gerekiyor',
  hidMatchingOnly: 'Yalnızca eşleşenler',
  hidShowAll: 'Tüm HID cihazları',
  hidConnect: 'Bağlan',
  copyCommand: 'Komutu kopyala',
  developerSection: 'Geliştirici ve Yapımcı',
  developerBio: 'Sora Browser geliştiricisi ve yapımcısı',
  visitGithubProfile: 'GitHub Profilini Ziyaret Et',
  contactEmail: 'İletişim E-postası',
  copyEmail: 'E-postayı Kopyala',
  emailCopied: 'Kopyalandı ✓',
  visitInstagramProfile: 'Instagram Profilini Ziyaret Et',
  importCookiesTitle: 'Oturum & Çerez İçe Aktar (.json / .txt)',
  importCookiesDesc: 'Cookie-Editor JSON veya Netscape cookies.txt dosyasından aktif oturumları (Google, YouTube vb.) aktarın.',
  importCookiesBtn: 'Çerez İçe Aktar',
  importCookiesSuccess: 'çerez içe aktarıldı ✓',
  notificationsTitle: 'Site Bildirimleri ve İzinleri',
  notificationsDesc: "Sora'nın modern bildirim sesiyle hangi sitelerin bildirim gönderebileceğini yönetin.",
  manageNotifications: 'İzinleri Yönet',
  testNotificationBtn: 'Bildirim Sesini Test Et',
  noNotificationSites: 'Henüz bildirim izni tanımlanmış bir site yok.',
  allowed: 'İzinli',
  blocked: 'Engelli',
  addSitePlaceholder: 'Site ekle (örn. instagram.com)...',
  renameBookmark: 'Yer İmini Yeniden Adlandır',
  backupSyncTitle: 'Şifreli Yer İmleri & Geçmiş Yedekleme / Eşitleme',
  backupSyncDesc: 'SQLite yer imlerinizi ve geçmişinizi tek tıkla şifreli paket (.vlsync) veya JSON olarak dışa/içe aktarın.',
  backupPassphrasePlaceholder: 'Şifreleme parolası (boş = düz JSON)...',
  exportBackup: 'Dışa Aktar',
  importBackup: 'İçe Aktar',
  backupCompleted: 'Yedekleme tamamlandı ✓',
  backupCanceled: 'Yedekleme iptal edildi',
  hardwareDevicesTitle: 'WebHID / WebUSB / WebBluetooth Cihazları',
  hardwareDevicesDesc: 'Wootility, VIA, Keychron, Lamzu ve diğer web sürücüleri için bağlı klavye/fare cihazlarını yönetin.',
  selectAndConnectDevice: 'Cihaz Seç ve Bağla',
  scanDevices: 'Tara',
  noHardwareDevices: 'Uyumlu HID / USB / Bluetooth cihazı bulunamadı.',
  connected: 'Bağlı',
  connect: 'Bağla',
  cancel: 'Vazgeç',
  updatesTitle: 'Sora Sürüm ve Güncellemeler',
  updateAvailableLabel: 'Yeni sürüm mevcut:',
  upToDateLabel: 'Sora Browser güncel.',
  checkUpdates: 'Kontrol Et',
  updateBtn: 'Güncelle',
  secureConnection: 'Güvenli Bağlantı',
  viewSslCert: 'SSL/TLS Sertifikasını Görüntüle',
  certSubject: 'Konu:',
  certIssuer: 'Yayıncı:',
  certValidFrom: 'Geçerlilik Başlangıcı',
  certValidTo: 'Geçerlilik Bitişi',
  certFingerprint: 'SHA-256 Parmak İzi',
  extensionUiTitle: 'Eklenti Arayüzü',
  showInFolder: 'Klasörde Göster',
  resume: 'Devam Et',
  pause: 'Duraklat',
  previousTrack: 'Önceki',
  playPauseTrack: 'Oynat / Duraklat',
  nextTrack: 'Sonraki',
  duckDuckGoPrivacy: 'DuckDuckGo (Gizlilik Odaklı)',
  minutes5: '5 dakika',
  minutes15: '15 dakika',
  minutes30: '30 dakika',
  off: 'Kapalı',
  newTabBackgroundTitle: 'Yeni Sekme Arka Plan Fotoğrafı',
  newTabBackgroundDesc: 'Yeni Sekme ekranının arka planı için bilgisayarınızdan özel bir fotoğraf seçin.',
  chooseWallpaperBtn: 'Fotoğraf Seç',
  multiWindowTitle: 'Çoklu Pencere & Gizli Mod (Incognito)',
  multiWindowDesc: 'Yeni Pencere (Ctrl+N), geçmiş/çerez kaydetmeyen Gizli Pencere (Ctrl+Shift+N) veya boşta sekmeleri hemen uyut.',
  newWindowBtn: 'Yeni Pencere',
  incognitoWindowBtn: 'Gizli Pencere',
  sleepTabsBtn: 'Sekmeleri Uyut',
  widevineTitle: 'Widevine DRM (Netflix / Spotify / Disney+)',
  widevineDesc: 'DRM korumalı yayın platformları için sistemdeki Widevine CDM bileşenini otomatik algılar ve kurar.',
  widevineInstalled: 'Kurulu',
  widevineNotInstalled: 'Kurulu Değil',
  widevineRecheckBtn: 'Yeniden Kontrol Et',
  widevineInstallBtn: 'Widevine Kur / Algıla',
  passwordVaultTitle: 'Şifre Kasası (Şifreli Yerel Depolama)',
  passwordVaultDesc: 'Site giriş bilgilerinizi cihazınıza özel anahtarla şifrelenmiş yerel SQLite kasasında güvenle saklayın.',
  vaultSitePlaceholder: 'Site (ör. instagram.com)',
  vaultUserPlaceholder: 'Kullanıcı adı / E-posta',
  vaultPassPlaceholder: 'Şifre',
  saveBtn: 'Kaydet',
  savedBtn: 'Kaydedildi',
  showBtn: 'Göster',
  hideBtn: 'Gizle',
  copyBtn: 'Kopyala',
  copiedBtn: 'Kopyalandı',
  savePasswordPromptTitle: 'Şifre Kaydedilsin mi?',
  autofillPromptTitle: 'Otomatik Doldurulsun mu?',
  autofillBtn: 'Doldur',
  laterBtn: 'Daha Sonra',
  usernameLabel: 'Kullanıcı Adı',
  passwordLabel: 'Şifre',
  showPasswordTooltip: 'Şifreyi göster',
  hidePasswordTooltip: 'Şifreyi gizle',
  updatePreparingLabel: 'Kurulum hazırlanıyor...',
};

const TRANSLATIONS: Record<LanguageCode, TranslationDict> = {
  en: EN_TRANSLATIONS,
  tr: TR_TRANSLATIONS,
  ...WESTERN_LOCALES,
  ...NORTHERN_LOCALES,
  ...EASTERN_LOCALES,
  ...ASIAN_LOCALES,
};

export function isSupportedLanguage(code: string): code is LanguageCode {
  return SUPPORTED_LANGUAGES.some((l) => l.code === code);
}

export function resolveSystemLanguage(rawLocale: string): LanguageCode {
  const twoLetter = (rawLocale || 'en').trim().toLowerCase().slice(0, 2);
  return isSupportedLanguage(twoLetter) ? twoLetter : 'en';
}

export function translateDefaultFolder(
  folderName: string,
  t: (key: TranslationKey) => string
): string {
  if (folderName === 'Genel' || folderName === 'General') return t('folderGeneral');
  if (folderName === 'Geliştirme' || folderName === 'Development') return t('folderDevelopment');
  if (folderName === 'Koleksiyon' || folderName === 'Collection') return t('folderCollection');
  return folderName;
}

export function getTranslation(lang: LanguageCode, key: TranslationKey): string {
  const dict = TRANSLATIONS[lang];
  return (dict && dict[key]) || EN_TRANSLATIONS[key];
}
