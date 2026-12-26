import React, { useEffect, useState } from 'react';
import { Code2, Globe, Sparkles } from 'lucide-react';

interface SiteFaviconProps {
  url?: string;
  hostname?: string;
  title?: string;
  faviconUrl?: string;
  size?: number;
  className?: string;
  fallbackClassName?: string;
  sparkleClassName?: string;
  isActive?: boolean;
}

function extractHost(url?: string, hostname?: string): string {
  const raw = hostname?.trim();
  if (raw) {
    return raw
      .toLowerCase()
      .replace(/^https?:\/\//, '')
      .replace(/\/.*$/, '')
      .replace(/\.$/, '');
  }
  if (!url) return '';
  try {
    return new URL(url).hostname.trim().toLowerCase().replace(/\.$/, '');
  } catch {
    return '';
  }
}

/**
 * Loads a website favicon through Weasel's privacy-preserving same-origin proxy
 * (`/api/favicon?host=...`) so strict `img-src 'self'` CSP stays intact with zero
 * third-party (Google/DuckDuckGo) domain leaks, falling back to an initial letter.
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
  isActive = false,
}) => {
  const [failed, setFailed] = useState(false);

  const isInternal = Boolean(url && url.startsWith('weasel://'));
  const isViewSource = Boolean(url && url.startsWith('view-source:'));
  const host = isInternal || isViewSource ? '' : extractHost(url, hostname);
  const canFetch = Boolean(host && host.includes('.') && host !== 'localhost');

  useEffect(() => {
    setFailed(false);
  }, [host, faviconUrl]);

  if (isViewSource) {
    return (
      <Code2
        style={{ width: size, height: size }}
        className={`shrink-0 ${sparkleClassName || (isActive ? 'text-[#C5A059]' : 'text-[#9E9791]')} ${className}`}
      />
    );
  }

  if (isInternal) {
    return (
      <Sparkles
        style={{ width: size, height: size }}
        className={`shrink-0 ${sparkleClassName || (isActive ? 'text-[#C5A059]' : 'text-[#9E9791]')} ${className}`}
      />
    );
  }

  if (!host) {
    return (
      <Globe
        style={{ width: size, height: size }}
        className={`shrink-0 ${isActive ? 'text-[#F2EFE9]' : 'text-[#9E9791]'} ${fallbackClassName} ${className}`}
      />
    );
  }

  if (canFetch && !failed) {
    return (
      <img
        src={`/api/favicon?host=${encodeURIComponent(host)}`}
        alt={title || host}
        width={size}
        height={size}
        loading="lazy"
        decoding="async"
        draggable={false}
        onError={() => setFailed(true)}
        style={{ width: size, height: size }}
        className={`shrink-0 rounded-[4px] object-contain select-none ${className}`}
      />
    );
  }

  const cleanTitle = title.trim().replace(/^www\./i, '');
  const cleanHost = host.replace(/^www\./, '');
  const initial = (cleanTitle[0] || cleanHost[0] || 'M').toUpperCase();
  if (fallbackClassName) {
    return <span className={`select-none ${fallbackClassName}`}>{initial}</span>;
  }
  return (
    <span
      style={{ width: size, height: size }}
      className={`flex shrink-0 items-center justify-center rounded-sm bg-white/10 text-[10px] font-bold text-[var(--v-text)] select-none ${className}`}
    >
      {initial}
    </span>
  );
};
