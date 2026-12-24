import React, { useEffect, useMemo, useState } from 'react';
import { Globe, Sparkles } from 'lucide-react';

interface SiteFaviconProps {
  url?: string;
  hostname?: string;
  title?: string;
  faviconUrl?: string;
  size?: number;
  className?: string;
  fallbackClassName?: string;
  sparkleClassName?: string;
}

function extractCleanHost(url?: string, hostname?: string): string {
  const raw = hostname?.trim();
  if (raw) {
    return raw.replace(/^https?:\/\//i, '').replace(/\/.*$/, '').replace(/^www\./i, '');
  }
  if (!url) return '';
  try {
    return new URL(url).hostname.replace(/^www\./i, '');
  } catch {
    return '';
  }
}

/**
 * Loads a crisp real website favicon with multi-source fallback:
 * 1. Explicit `faviconUrl` (if provided)
 * 2. Google S2 Favicon API (high-res PNG)
 * 3. DuckDuckGo icon service
 * 4. Site origin `/favicon.ico`
 * 5. Stylized initial letter fallback
 */
export const SiteFavicon: React.FC<SiteFaviconProps> = ({
  url,
  hostname,
  title = '',
  faviconUrl,
  size = 16,
  className = '',
  fallbackClassName = '',
  sparkleClassName = '',
}) => {
  const isInternal = Boolean(url && url.startsWith('magpie://'));
  const cleanHost = useMemo(
    () => (isInternal ? '' : extractCleanHost(url, hostname)),
    [isInternal, url, hostname]
  );

  const candidates = useMemo(() => {
    if (!cleanHost) return [];
    const list: string[] = [];
    if (faviconUrl) list.push(faviconUrl);
    const sz = size >= 28 ? 128 : 64;
    list.push(`https://www.google.com/s2/favicons?domain=${encodeURIComponent(cleanHost)}&sz=${sz}`);
    list.push(`https://icons.duckduckgo.com/ip3/${encodeURIComponent(cleanHost)}.ico`);
    list.push(`https://${cleanHost}/favicon.ico`);
    return list;
  }, [cleanHost, faviconUrl, size]);

  const [sourceIndex, setSourceIndex] = useState(0);

  useEffect(() => {
    setSourceIndex(0);
  }, [cleanHost, faviconUrl]);

  if (isInternal) {
    return (
      <Sparkles
        style={{ width: size, height: size }}
        className={`shrink-0 ${sparkleClassName}`}
      />
    );
  }

  if (!cleanHost) {
    return (
      <Globe
        style={{ width: size, height: size }}
        className={`shrink-0 ${fallbackClassName}`}
      />
    );
  }

  const currentSrc = candidates[sourceIndex];
  if (currentSrc) {
    return (
      <img
        src={currentSrc}
        alt={title || cleanHost}
        width={size}
        height={size}
        loading="lazy"
        decoding="async"
        referrerPolicy="no-referrer"
        draggable={false}
        onError={() => setSourceIndex((prev) => prev + 1)}
        style={{ width: size, height: size }}
        className={`shrink-0 rounded-[4px] object-contain select-none ${className}`}
      />
    );
  }

  const initial = (title.trim()[0] || cleanHost[0] || 'M').toUpperCase();
  return (
    <span
      style={{ width: size, height: size }}
      className={`flex shrink-0 items-center justify-center rounded-sm bg-white/10 font-bold text-[var(--v-text)] select-none ${fallbackClassName}`}
    >
      {initial}
    </span>
  );
};
