'use strict';

/**
 * Vellum Browser Advanced Privacy & Ad-Blocking Engine (Electron webRequest)
 *
 * - Comprehensive EasyList / EasyPrivacy / Peter Lowe / Fanboy Annoyances domain & path rules
 * - Categorized live blocking logs ('Reklam' | 'İzleyici' | 'Telemetri')
 * - URL tracking parameter stripping (utm_*, fbclid, gclid, yclid, igshid, etc.)
 * - Strict YouTube / 4K video streaming whitelist so playback never stalls
 * - Site-specific shield toggle, Auto HTTPS-Only upgrade, 3P cookie stripping & Sec-GPC
 */

const WHITELISTED_MEDIA_HOSTS = [
  'googlevideo.com',
  'ytimg.com',
  'ggpht.com',
  'vimeocdn.com',
  'nflxvideo.net',
  'scdn.co',
  'ttvnw.net',
  'akamaized.net',
];

const BLOCKED_AD_DOMAINS = [
  // Google / DoubleClick Ads
  'doubleclick.net',
  'googleads.g.doubleclick.net',
  'static.doubleclick.net',
  'ad.doubleclick.net',
  'cm.g.doubleclick.net',
  'googlesyndication.com',
  'pagead2.googlesyndication.com',
  'tpc.googlesyndication.com',
  'ade.googlesyndication.com',
  'googleadservices.com',
  'adservice.google.com',
  'adservice.google.com.tr',
  'fundingchoicesmessages.google.com',
  // Major Ad Networks & Exchanges
  'amazon-adsystem.com',
  'aax.amazon-adsystem.com',
  'taboola.com',
  'trc.taboola.com',
  'cdn.taboola.com',
  'outbrain.com',
  'widgets.outbrain.com',
  'criteo.com',
  'criteo.net',
  'pubmatic.com',
  'rubiconproject.com',
  'adnxs.com',
  'ib.adnxs.com',
  'adsrvr.org',
  'openx.net',
  'casalemedia.com',
  'indexww.com',
  'moatads.com',
  'zedo.com',
  'adform.net',
  'adroll.com',
  'adcolony.com',
  'admob.com',
  'advertising.com',
  'adtechus.com',
  'adition.com',
  'bidswitch.net',
  'bluekai.com',
  'contextweb.com',
  'conversantmedia.com',
  'demdex.net',
  'dotomi.com',
  'everesttech.net',
  'exelator.com',
  'exoclick.com',
  'eyeota.net',
  'fastclick.net',
  'flashtalking.com',
  'gumgum.com',
  'idio.co',
  'imrworldwide.com',
  'inmobi.com',
  'innovid.com',
  'ipredictive.com',
  'kargo.com',
  'krxd.net',
  'lijit.com',
  'liveintent.com',
  'mathtag.com',
  'media.net',
  'mediavine.com',
  'mgid.com',
  'mookie1.com',
  'nativo.com',
  'narrative.io',
  'nexac.com',
  'npttech.com',
  'onetag-sys.com',
  'popads.net',
  'popcash.net',
  'propellerads.com',
  'revcontent.com',
  'rfihub.com',
  'richaudience.com',
  'rlcdn.com',
  'rhythmone.com',
  'rtbhouse.com',
  'sharethrough.com',
  'simpli.fi',
  'smartadserver.com',
  'sonobi.com',
  'spotxchange.com',
  'springserve.com',
  'stickyadstv.com',
  'teads.tv',
  'tidaltv.com',
  'tremorhub.com',
  'tribalfusion.com',
  'triplelift.com',
  'turn.com',
  'undertone.com',
  'unruly.co',
  'yieldmo.com',
  'yieldlab.net',
  'zemanta.com',
  'ads.twitter.com',
  'ads-api.twitter.com',
  'ads.yahoo.com',
  'ads.linkedin.com',
  'ads.pinterest.com',
  'ads.reddit.com',
  'ads.tiktok.com',
  'adserver.adtech.de',
  'serving-sys.com',
  'sizmek.com',
  '33across.com',
  '3lift.com',
  'adskeeper.com',
  'buysellads.com',
  'carbonads.com',
  'clickadu.com',
  'hilltopads.net',
  'juicyads.com',
  'trafficjunky.net',
  'trafficstars.com',
  'vungle.com',
  // Regional / TR Ad Networks
  'reklamstore.com',
  'reklamz.com',
  'admatic.com.tr',
  'virgul.com',
  'gemius.pl',
];

const BLOCKED_TRACKER_DOMAINS = [
  'google-analytics.com',
  'ssl.google-analytics.com',
  'googletagmanager.com',
  'analytics.google.com',
  'analytics.tiktok.com',
  'analytics.twitter.com',
  'analytics.yahoo.com',
  'scorecardresearch.com',
  'sb.scorecardresearch.com',
  'quantserve.com',
  'pixel.quantserve.com',
  'pixel.facebook.com',
  'connect.facebook.net',
  'bat.bing.com',
  'clarity.ms',
  'mc.yandex.ru',
  'metrika.yandex.ru',
  'top-fwz1.mail.ru',
  'chartbeat.com',
  'chartbeat.net',
  'comscore.com',
  'crazyegg.com',
  'fullstory.com',
  'heapanalytics.com',
  'inspectlet.com',
  'kissmetrics.com',
  'luckyorange.com',
  'mouseflow.com',
  'newrelic.com',
  'bam.nr-data.net',
  'omtrdc.net',
  '2o7.net',
  'parsely.com',
  'pendo.io',
  'piwik.pro',
  'plausible.io',
  'posthog.com',
  'qualtrics.com',
  'snap.licdn.com',
  'px.ads.linkedin.com',
  't.co',
  'tr.snapchat.com',
  'sc-static.net',
  'ct.pinterest.com',
  'alb.reddit.com',
  'stats.wp.com',
  'pixel.wp.com',
  'doubleverify.com',
  'iasds01.com',
  'adsafeprotected.com',
  'branch.io',
  'app.link',
  'adjust.com',
  'appsflyer.com',
  'kochava.com',
  'singular.net',
  'braze.com',
  'onesignal.com',
  'clevertap.com',
  'moengage.com',
  'insider.com',
  'useinsider.com',
  'webengage.com',
  'marketo.net',
  'mktoresp.com',
  'pardot.com',
  'hubspot.com',
  'hs-analytics.net',
  'hs-scripts.com',
  'hsadspixel.net',
  'klaviyo.com',
  'optinmonster.com',
];

const BLOCKED_TELEMETRY_DOMAINS = [
  'hotjar.com',
  'static.hotjar.com',
  'mixpanel.com',
  'api.mixpanel.com',
  'segment.io',
  'api.segment.io',
  'cdn.segment.com',
  'amplitude.com',
  'api.amplitude.com',
  'sentry.io',
  'browser-intake-datadoghq.com',
  'logrocket.io',
  'bugsnag.com',
  'rollbar.com',
  'raygun.io',
  'optimizely.com',
  'cdn.optimizely.com',
  'vwo.com',
  'dev.visualwebsiteoptimizer.com',
  'launchdarkly.com',
  'events.launchdarkly.com',
  'split.io',
  'statsig.com',
  'coinhive.com',
  'coin-hive.com',
  'cryptoloot.pro',
  'minero.cc',
];

const BLOCKED_AD_SUBSTRINGS = [
  'adservice.google',
  'taboola',
  'outbrain',
  'doubleclick',
  'googlesyndication',
  'pagead',
  'popads',
  'propellerads',
  'exoclick',
  'mgid.com',
];

const BLOCKED_AD_PATHS = [
  '/pagead/',
  '/api/stats/ads',
  '/get_midroll_info',
  '/ads/banner',
  '/adserver/',
  '/adsystem/',
  '/adservice/',
  '/advert/',
  '/adverts/',
  '/sponsored/',
  '/popunder',
  '/prebid',
  '/vast.xml',
  '/vpaid',
  '/gpt/pubads',
];

const BLOCKED_TRACKER_PATHS = [
  '/ptracking',
  '/tracking/pixel',
  '/pixel.gif',
  '/beacon.js',
  '/analytics.js',
  '/gtag/js',
  '/gtm.js',
  '/fbevents.js',
  '/tr?id=',
  '/collect?v=',
  '/r/collect',
];

const BLOCKED_TELEMETRY_PATHS = [
  '/telemetry',
  '/log_event',
  '/api/v1/ingest',
  '/client_metrics',
  '/diagnostics/report',
];

const TRACKING_QUERY_PARAMS = [
  'utm_source',
  'utm_medium',
  'utm_campaign',
  'utm_term',
  'utm_content',
  'utm_id',
  'fbclid',
  'gclid',
  'dclid',
  'gbraid',
  'wbraid',
  'yclid',
  'msclkid',
  'mc_cid',
  'mc_eid',
  'igshid',
  '_hsenc',
  '_hsmi',
];

const GENERAL_AD_COSMETIC_CSS = `
  ins.adsbygoogle,
  iframe[id^="google_ads_iframe"],
  div[id^="div-gpt-ad"],
  div[id^="google_ads_"],
  .adsbygoogle,
  .ad-banner,
  .ad-container,
  .ad-wrapper,
  .ad-slot,
  .sponsored-ad,
  .taboola-container,
  [id^="taboola-"],
  .OUTBRAIN,
  [data-ad-slot],
  [data-google-query-id] {
    display: none !important;
  }
`;

function isLocalHost(host) {
  return (
    !host ||
    host === 'localhost' ||
    host === '127.0.0.1' ||
    host === '::1' ||
    host.endsWith('.local')
  );
}

function hostMatches(host, list) {
  const lower = host.toLowerCase();
  return list.some((domain) => lower === domain || lower.endsWith('.' + domain));
}

function isWhitelistedMediaUrl(rawUrl, parsed) {
  const lower = rawUrl.toLowerCase();
  if (
    lower.includes('mime=video') ||
    lower.includes('mime=audio') ||
    lower.includes('/videoplayback') ||
    lower.endsWith('.m3u8') ||
    lower.endsWith('.mpd') ||
    lower.endsWith('.m4s') ||
    lower.endsWith('.ts')
  ) {
    return true;
  }
  return hostMatches(parsed.hostname, WHITELISTED_MEDIA_HOSTS);
}

function getBaseDomain(hostname) {
  const parts = hostname.toLowerCase().split('.');
  if (parts.length <= 2) return hostname.toLowerCase();
  return parts.slice(-2).join('.');
}

function classifyBlockedRequest(host, pathAndQueryLower) {
  if (
    hostMatches(host, BLOCKED_AD_DOMAINS) ||
    BLOCKED_AD_SUBSTRINGS.some((sub) => host.includes(sub)) ||
    BLOCKED_AD_PATHS.some((frag) => pathAndQueryLower.includes(frag))
  ) {
    return 'Reklam';
  }
  if (
    hostMatches(host, BLOCKED_TRACKER_DOMAINS) ||
    BLOCKED_TRACKER_PATHS.some((frag) => pathAndQueryLower.includes(frag))
  ) {
    return 'İzleyici';
  }
  if (
    hostMatches(host, BLOCKED_TELEMETRY_DOMAINS) ||
    BLOCKED_TELEMETRY_PATHS.some((frag) => pathAndQueryLower.includes(frag))
  ) {
    return 'Telemetri';
  }
  return null;
}

function stripTrackingParams(parsed) {
  let changed = false;
  for (const param of TRACKING_QUERY_PARAMS) {
    if (parsed.searchParams.has(param)) {
      parsed.searchParams.delete(param);
      changed = true;
    }
  }
  return changed ? parsed.toString() : null;
}

function attachPrivacyShield(targetSession, hooks = {}) {
  const disabledSites = new Set();
  const state = {
    enabled: true,
    httpsUpgrade: true,
    blockThirdPartyCookies: true,
    blockedCount: 0,
    httpsUpgradeCount: 0,
  };

  function isSiteShieldEnabled(siteHost) {
    if (!state.enabled) return false;
    if (!siteHost) return true;
    const normalized = siteHost.toLowerCase().replace(/^www\./, '');
    return !disabledSites.has(normalized);
  }

  const chromeFull = process.versions.chrome || '134.0.0.0';
  const chromeMajor = chromeFull.split('.')[0] || '134';
  const secPlatform =
    process.platform === 'win32'
      ? '"Windows"'
      : process.platform === 'darwin'
        ? '"macOS"'
        : '"Linux"';
  const cleanSecChUa = `"Chromium";v="${chromeMajor}", "Google Chrome";v="${chromeMajor}", "Not:A-Brand";v="24"`;
  const cleanSecChUaFull = `"Chromium";v="${chromeFull}", "Google Chrome";v="${chromeFull}", "Not:A-Brand";v="24.0.0.0"`;

  function isGoogleSignInHost(hostname) {
    const h = (hostname || '').toLowerCase();
    return h === 'accounts.google.com' || h === 'accounts.youtube.com';
  }

  function isGoogleAuthHost(hostname) {
    const h = (hostname || '').toLowerCase();
    return (
      h === 'accounts.google.com' ||
      h === 'accounts.youtube.com' ||
      h === 'myaccount.google.com' ||
      h === 'apis.google.com' ||
      h === 'ogs.google.com' ||
      h === 'play.google.com' ||
      h.endsWith('.googleusercontent.com') ||
      h.endsWith('.gstatic.com') ||
      h === 'gstatic.com'
    );
  }

  // 1. Ad / Tracker / Telemetry Blocking + Tracking Param Strip + Automatic HTTPS Upgrade
  targetSession.webRequest.onBeforeRequest({ urls: ['*://*/*'] }, (details, callback) => {
    if (!state.enabled) {
      callback({});
      return;
    }

    const tabInfo =
      typeof hooks.resolveTabInfo === 'function'
        ? hooks.resolveTabInfo(details.webContentsId)
        : null;

    let refHost = '';
    if (details.referrer) {
      try {
        refHost = new URL(details.referrer).hostname.toLowerCase();
      } catch {
        // Ignore
      }
    }

    const siteHost = tabInfo?.siteHost || refHost || '';

    if (!isSiteShieldEnabled(siteHost)) {
      callback({});
      return;
    }

    let parsed;
    try {
      parsed = new URL(details.url);
    } catch {
      callback({});
      return;
    }

    const host = parsed.hostname.toLowerCase();
    if (
      isLocalHost(host) ||
      isWhitelistedMediaUrl(details.url, parsed) ||
      isGoogleSignInHost(host) ||
      isGoogleSignInHost(siteHost) ||
      isGoogleSignInHost(refHost)
    ) {
      callback({});
      return;
    }

    const pathAndQueryLower = `${parsed.pathname}${parsed.search}`.toLowerCase();
    const category = classifyBlockedRequest(host, pathAndQueryLower);

    if (category) {
      state.blockedCount += 1;
      if (typeof hooks.onBlocked === 'function') {
        hooks.onBlocked(tabInfo?.tabId || null, {
          url: details.url,
          domain: host,
          category,
          timestamp: Date.now(),
        });
      }
      callback({ cancel: true });
      return;
    }

    // Strip tracking query parameters on mainFrame navigations
    if (details.resourceType === 'mainFrame' && parsed.search) {
      const cleanedUrl = stripTrackingParams(parsed);
      if (cleanedUrl && cleanedUrl !== details.url) {
        callback({ redirectURL: cleanedUrl });
        return;
      }
    }

    // Automatic HTTPS Upgrade for public HTTP requests
    if (state.httpsUpgrade && parsed.protocol === 'http:') {
      state.httpsUpgradeCount += 1;
      callback({ redirectURL: details.url.replace(/^http:\/\//i, 'https://') });
      return;
    }

    callback({});
  });

  function stripElectronFromUa(ua) {
    if (typeof ua !== 'string' || !ua) return ua;
    return ua
      .replace(/\s*Electron\/[^\s]+/gi, '')
      .replace(/\s*Vellum(?:Browser)?(?:-[^\s/]+)?\/[^\s]+/gi, '')
      .replace(/\s*vellum-browser-desktop\/[^\s]+/gi, '')
      .replace(/\s*vesper-browser-desktop\/[^\s]+/gi, '')
      .replace(/\s{2,}/g, ' ')
      .trim();
  }

  // 2. Strip Third-Party Tracking Cookies + Global Privacy Control (Sec-GPC: 1) + Clean Chrome UA & Client Hints
  targetSession.webRequest.onBeforeSendHeaders({ urls: ['*://*/*'] }, (details, callback) => {
    const headers = { ...details.requestHeaders };
    let reqHost = '';
    let refHost = '';
    try {
      reqHost = new URL(details.url).hostname.toLowerCase();
    } catch {
      // Ignore
    }
    if (details.referrer) {
      try {
        refHost = new URL(details.referrer).hostname.toLowerCase();
      } catch {
        // Ignore
      }
    }

    const isGoogleSignIn = isGoogleSignInHost(reqHost) || isGoogleSignInHost(refHost);

    if (!isGoogleSignIn) {
      headers['Sec-GPC'] = '1';
      headers['DNT'] = '1';
    }

    if (headers['User-Agent']) {
      headers['User-Agent'] = stripElectronFromUa(headers['User-Agent']);
    }
    if (headers['user-agent']) {
      headers['user-agent'] = stripElectronFromUa(headers['user-agent']);
    }

    if ('Sec-CH-UA' in headers) headers['Sec-CH-UA'] = cleanSecChUa;
    if ('sec-ch-ua' in headers) headers['sec-ch-ua'] = cleanSecChUa;
    if ('Sec-CH-UA-Full-Version-List' in headers) {
      headers['Sec-CH-UA-Full-Version-List'] = cleanSecChUaFull;
    }
    if ('sec-ch-ua-full-version-list' in headers) {
      headers['sec-ch-ua-full-version-list'] = cleanSecChUaFull;
    }
    if ('Sec-CH-UA-Platform' in headers) headers['Sec-CH-UA-Platform'] = secPlatform;
    if ('sec-ch-ua-platform' in headers) headers['sec-ch-ua-platform'] = secPlatform;
    if ('Sec-CH-UA-Mobile' in headers) headers['Sec-CH-UA-Mobile'] = '?0';
    if ('sec-ch-ua-mobile' in headers) headers['sec-ch-ua-mobile'] = '?0';

    if (state.enabled && state.blockThirdPartyCookies && refHost && reqHost) {
      try {
        const reqDomain = getBaseDomain(reqHost);
        const refDomain = getBaseDomain(refHost);
        if (
          reqDomain !== refDomain &&
          details.resourceType !== 'mainFrame' &&
          !isGoogleAuthHost(reqHost) &&
          !isGoogleAuthHost(refHost)
        ) {
          delete headers['Cookie'];
          delete headers['cookie'];
        }
      } catch {
        // Ignore malformed URLs
      }
    }

    callback({ requestHeaders: headers });
  });

  // 3. Block Third-Party Set-Cookie Headers on Sub-Resources
  targetSession.webRequest.onHeadersReceived({ urls: ['*://*/*'] }, (details, callback) => {
    if (
      !state.enabled ||
      !state.blockThirdPartyCookies ||
      !details.responseHeaders ||
      details.resourceType === 'mainFrame'
    ) {
      callback({});
      return;
    }

    if (details.referrer) {
      try {
        const reqHost = new URL(details.url).hostname;
        const refHost = new URL(details.referrer).hostname;
        const reqDomain = getBaseDomain(reqHost);
        const refDomain = getBaseDomain(refHost);
        if (reqDomain !== refDomain && !isGoogleAuthHost(reqHost) && !isGoogleAuthHost(refHost)) {
          const responseHeaders = { ...details.responseHeaders };
          delete responseHeaders['set-cookie'];
          delete responseHeaders['Set-Cookie'];
          callback({ responseHeaders });
          return;
        }
      } catch {
        // Ignore malformed URLs
      }
    }

    callback({});
  });

  return {
    setEnabled(enabled) {
      state.enabled = Boolean(enabled);
    },
    setSiteEnabled(siteHost, enabled) {
      if (!siteHost) return;
      const normalized = siteHost.toLowerCase().replace(/^www\./, '');
      if (enabled) disabledSites.delete(normalized);
      else disabledSites.add(normalized);
    },
    isSiteEnabled(siteHost) {
      return isSiteShieldEnabled(siteHost);
    },
    setHttpsUpgrade(enabled) {
      state.httpsUpgrade = Boolean(enabled);
    },
    setBlockThirdPartyCookies(enabled) {
      state.blockThirdPartyCookies = Boolean(enabled);
    },
    getStats() {
      return { ...state, disabledSites: Array.from(disabledSites) };
    },
  };
}

module.exports = {
  attachPrivacyShield,
  GENERAL_AD_COSMETIC_CSS,
};
