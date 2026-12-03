//! VesperBrowser Rust-Level Privacy & Ad-Blocking Engine (`adblock-rust`)
//!
//! Evaluates outgoing network & navigation requests using EasyList / EasyPrivacy / uBlock rules
//! before any socket is opened, blocking ads and trackers in sub-millisecond time
//! and automatically upgrading insecure HTTP navigations to HTTPS.

use adblock::request::Request;
use adblock::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Built-in EasyList / EasyPrivacy / uBlock Core filter ruleset (including YouTube & major ad networks).
pub const DEFAULT_FILTER_RULES: &[&str] = &[
    "||doubleclick.net^",
    "||googleads.g.doubleclick.net^",
    "||static.doubleclick.net^",
    "||googlesyndication.com^",
    "||pagead2.googlesyndication.com^",
    "||tpc.googlesyndication.com^",
    "||google-analytics.com^",
    "||googletagmanager.com^",
    "||googleadservices.com^",
    "||adservice.google.com^",
    "||youtube.com/api/stats/ads*",
    "||youtube.com/pagead/*",
    "||youtube.com/ptracking*",
    "||youtube.com/get_midroll_info*",
    "||youtube.com/youtubei/v1/log_event*",
    "||jnn-pa.googleapis.com^",
    "||facebook.net/en_US/fbevents.js",
    "||connect.facebook.net^$third-party",
    "||ads.twitter.com^",
    "||analytics.tiktok.com^",
    "||amazon-adsystem.com^",
    "||taboola.com^",
    "||outbrain.com^",
    "||scorecardresearch.com^",
    "||hotjar.com^",
    "||mixpanel.com^",
    "||segment.io^",
    "||criteo.com^",
    "||pubmatic.com^",
    "||rubiconproject.com^",
    "||adnxs.com^",
    "||adsrvr.org^",
    "||openx.net^",
    "||casalemedia.com^",
    "||advertising.com^",
    "||quantserve.com^",
    "||zedo.com^",
    "||moatads.com^",
    "/ads/banner*",
    "/tracking/pixel*",
];

/// Domains blocked at the native WebKit Content Blocker & fetch/XHR layer in sync with `adblock-rust`.
pub const BLOCKED_AD_DOMAINS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googleadservices.com",
    "adservice.google.com",
    "amazon-adsystem.com",
    "taboola.com",
    "outbrain.com",
    "scorecardresearch.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "criteo.com",
    "pubmatic.com",
    "rubiconproject.com",
    "adnxs.com",
    "adsrvr.org",
    "openx.net",
    "casalemedia.com",
    "moatads.com",
    "quantserve.com",
    "ads.twitter.com",
    "analytics.tiktok.com",
];

/// Video & audio streaming hosts/patterns strictly whitelisted from ad-blocking
/// so video playback never stalls or freezes.
pub const WHITELISTED_MEDIA_HOSTS: &[&str] = &[
    "googlevideo.com",
    "ytimg.com",
    "ggpht.com",
    "vimeocdn.com",
    "nflxvideo.net",
    "scdn.co",
    "ttvnw.net",
];

pub fn is_whitelisted_media_request(url: &str) -> bool {
    let lower = url.to_lowercase();
    if lower.contains("mime=video")
        || lower.contains("mime=audio")
        || lower.contains("/videoplayback")
        || lower.ends_with(".m3u8")
        || lower.ends_with(".mpd")
        || lower.ends_with(".m4s")
        || lower.ends_with(".ts")
    {
        return true;
    }

    let without_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let host = without_scheme
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");

    WHITELISTED_MEDIA_HOSTS
        .iter()
        .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShieldDecision {
    pub should_block: bool,
    pub upgraded_url: Option<String>,
    pub matched_filter: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShieldStats {
    pub enabled: bool,
    pub https_upgrade_enabled: bool,
    pub total_blocked: u64,
    pub total_https_upgrades: u64,
    pub blocked_per_tab: HashMap<String, u64>,
}

pub struct PrivacyEngine {
    engine: Engine,
    stats: ShieldStats,
}

impl Default for PrivacyEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PrivacyEngine {
    pub fn new() -> Self {
        Self::with_rules(DEFAULT_FILTER_RULES.iter().map(|s| s.to_string()))
    }

    pub fn with_rules<I: IntoIterator<Item = String>>(rules: I) -> Self {
        let list_text = rules.into_iter().collect::<Vec<_>>().join("\n");
        let engine = Engine::new_with_list_text(list_text);
        Self {
            engine,
            stats: ShieldStats {
                enabled: true,
                https_upgrade_enabled: true,
                total_blocked: 0,
                total_https_upgrades: 0,
                blocked_per_tab: HashMap::new(),
            },
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.stats.enabled = enabled;
    }

    pub fn set_https_upgrade_enabled(&mut self, enabled: bool) {
        self.stats.https_upgrade_enabled = enabled;
    }

    pub fn stats(&self) -> &ShieldStats {
        &self.stats
    }

    pub fn blocked_for_tab(&self, tab_id: &str) -> u64 {
        self.stats.blocked_per_tab.get(tab_id).copied().unwrap_or(0)
    }

    pub fn reset_tab_counter(&mut self, tab_id: &str) {
        self.stats.blocked_per_tab.insert(tab_id.to_string(), 0);
    }

    /// Evaluates a request inside CEF's `OnBeforeResourceLoad` or WebView's navigation handler.
    pub fn inspect_request(
        &mut self,
        tab_id: &str,
        url: &str,
        source_url: &str,
        resource_type: &str,
    ) -> ShieldDecision {
        if !self.stats.enabled || is_whitelisted_media_request(url) {
            return ShieldDecision {
                should_block: false,
                upgraded_url: None,
                matched_filter: None,
            };
        }

        if let Ok(req) = Request::new(url, source_url, resource_type, "GET") {
            let result = self.engine.check_network_request(&req);
            if result.filter.is_some() && result.exception.is_none() {
                self.stats.total_blocked += 1;
                *self
                    .stats
                    .blocked_per_tab
                    .entry(tab_id.to_string())
                    .or_insert(0) += 1;
                return ShieldDecision {
                    should_block: true,
                    upgraded_url: None,
                    matched_filter: result.filter.map(|f| format!("{f:?}")),
                };
            }
        }

        let upgraded_url = if self.stats.https_upgrade_enabled {
            self.maybe_upgrade_https(url)
        } else {
            None
        };

        if upgraded_url.is_some() {
            self.stats.total_https_upgrades += 1;
        }

        ShieldDecision {
            should_block: false,
            upgraded_url,
            matched_filter: None,
        }
    }

    /// Upgrades insecure `http://` URLs to `https://`, skipping local development hosts.
    pub fn maybe_upgrade_https(&self, url: &str) -> Option<String> {
        let rest = url.strip_prefix("http://")?;
        let host = rest.split('/').next().unwrap_or("").split(':').next().unwrap_or("");
        if host.is_empty()
            || host == "localhost"
            || host == "127.0.0.1"
            || host == "::1"
            || host.ends_with(".local")
        {
            return None;
        }
        Some(format!("https://{rest}"))
    }
}

/// Generates a lightweight runtime content-script blocker synchronized with `BLOCKED_AD_DOMAINS`
/// for blocking sub-resource ad/tracker requests and YouTube/display ad slots inside WebView.
pub fn content_webview_adblock_script() -> String {
    let domains_json = BLOCKED_AD_DOMAINS
        .iter()
        .map(|d| format!("\"{d}\""))
        .collect::<Vec<_>>()
        .join(",");

    format!(
        r#"(function() {{
  if (window.__VESPER_ADBLOCK_ACTIVE__) return;
  window.__VESPER_ADBLOCK_ACTIVE__ = true;

  const BLOCKED_HOSTS = [{domains_json}];
  const BLOCKED_PATH_FRAGMENTS = [
    '/pagead/',
    '/api/stats/ads',
    '/ptracking',
    '/get_midroll_info',
    '/ads/banner',
    '/tracking/pixel'
  ];

  function isBlockedUrl(input) {{
    try {{
      const raw = String(input);
      const lower = raw.toLowerCase();
      if (
        lower.includes('googlevideo.com') ||
        lower.includes('ytimg.com') ||
        lower.includes('mime=video') ||
        lower.includes('mime=audio') ||
        lower.includes('/videoplayback')
      ) {{
        return false;
      }}
      const u = new URL(raw, window.location.href);
      const h = u.hostname.toLowerCase();
      if (BLOCKED_HOSTS.some((d) => h === d || h.endsWith('.' + d))) return true;
      const p = u.pathname.toLowerCase();
      if (BLOCKED_PATH_FRAGMENTS.some((frag) => p.includes(frag))) return true;
    }} catch (_) {{}}
    return false;
  }}

  // Intercept fetch()
  const origFetch = window.fetch;
  if (typeof origFetch === 'function') {{
    window.fetch = function(input, init) {{
      const url = typeof input === 'string' ? input : (input && input.url);
      if (url && isBlockedUrl(url)) {{
        return Promise.resolve(new Response('', {{ status: 204, statusText: 'Blocked by Vesper Shield' }}));
      }}
      return origFetch.apply(this, arguments);
    }};
  }}

  // Intercept XMLHttpRequest
  const origOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function(method, url) {{
    if (url && isBlockedUrl(url)) {{
      this.__vesperBlocked = true;
      return origOpen.call(this, method, 'about:blank');
    }}
    this.__vesperBlocked = false;
    return origOpen.apply(this, arguments);
  }};
  const origSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function() {{
    if (this.__vesperBlocked) return;
    return origSend.apply(this, arguments);
  }};

  // Intercept navigator.sendBeacon
  if (navigator.sendBeacon) {{
    const origBeacon = navigator.sendBeacon.bind(navigator);
    navigator.sendBeacon = function(url, data) {{
      if (url && isBlockedUrl(url)) return true;
      return origBeacon(url, data);
    }};
  }}

  // Cosmetic ad hiding + YouTube ad cleanup
  const style = document.createElement('style');
  style.textContent = `
    .ytp-ad-module,
    .ytp-ad-overlay-container,
    .ytp-ad-text-overlay,
    ytd-ad-slot-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-display-ad-renderer,
    ytd-companion-slot-renderer,
    ytd-action-companion-ad-renderer,
    ytd-in-feed-ad-layout-renderer,
    #masthead-ad,
    #player-ads,
    ins.adsbygoogle,
    [id^="google_ads_iframe"] {{
      display: none !important;
      visibility: hidden !important;
      height: 0 !important;
      min-height: 0 !important;
    }}
  `;
  (document.head || document.documentElement).appendChild(style);

  // Auto-skip YouTube video ads ONLY on youtube.com (avoids polling DOM on all other sites)
  if (/(^|\.)youtube\.com$/i.test(window.location.hostname)) {{
    setInterval(function() {{
      const skipBtn = document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern');
      if (skipBtn) skipBtn.click();
      const adShowing = document.querySelector('.ad-showing video');
      if (adShowing && isFinite(adShowing.duration) && adShowing.duration > 0) {{
        adShowing.muted = true;
        adShowing.currentTime = adShowing.duration;
      }}
    }}, 500);
  }}
}})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_known_trackers_and_youtube_ads() {
        let mut privacy = PrivacyEngine::new();
        let d1 = privacy.inspect_request(
            "tab-1",
            "https://www.google-analytics.com/analytics.js",
            "https://example.com/",
            "script",
        );
        assert!(d1.should_block);

        let d2 = privacy.inspect_request(
            "tab-1",
            "https://www.youtube.com/api/stats/ads?adformat=15_2_1",
            "https://www.youtube.com/watch?v=123",
            "xhr",
        );
        assert!(d2.should_block);
        assert_eq!(privacy.blocked_for_tab("tab-1"), 2);
    }

    #[test]
    fn upgrades_public_http_but_keeps_localhost() {
        let mut privacy = PrivacyEngine::new();
        let pub_decision = privacy.inspect_request(
            "tab-1",
            "http://example.com/article",
            "http://example.com/",
            "document",
        );
        assert!(!pub_decision.should_block);
        assert_eq!(
            pub_decision.upgraded_url.as_deref(),
            Some("https://example.com/article")
        );

        let local_decision = privacy.inspect_request(
            "tab-1",
            "http://localhost:5173/",
            "http://localhost:5173/",
            "document",
        );
        assert!(local_decision.upgraded_url.is_none());
    }

    #[test]
    fn whitelists_video_streams_and_media_segments() {
        let mut privacy = PrivacyEngine::new();
        let yt_stream = privacy.inspect_request(
            "tab-1",
            "https://rr3---sn-abc.googlevideo.com/videoplayback?mime=video%2Fmp4&id=123",
            "https://www.youtube.com/watch?v=123",
            "media",
        );
        assert!(!yt_stream.should_block);

        let yt_thumb = privacy.inspect_request(
            "tab-1",
            "https://i.ytimg.com/vi/abc/hqdefault.jpg",
            "https://www.youtube.com/",
            "image",
        );
        assert!(!yt_thumb.should_block);
    }
}
