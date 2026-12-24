import React, { useEffect, useState } from 'react';
import logoMidnightCoral from '../assets/logo-midnight-coral.png';
import logoCyberViolet from '../assets/logo-cyber-violet.png';
import logoEmeraldGold from '../assets/logo-emerald-gold.png';
import logoNoirCream from '../assets/logo-noir-cream.png';
import type { ThemeId } from '../types/browser';

export const THEME_LOGO_MAP: Record<ThemeId, string> = {
  'midnight-coral': logoMidnightCoral,
  'cyber-violet': logoCyberViolet,
  'emerald-gold': logoEmeraldGold,
  'noir-cream': logoNoirCream,
};

export function getLogoForTheme(theme?: string | null): string {
  if (theme && theme in THEME_LOGO_MAP) {
    return THEME_LOGO_MAP[theme as ThemeId];
  }
  return logoMidnightCoral;
}

function readDocumentTheme(): ThemeId {
  if (typeof document === 'undefined') return 'midnight-coral';
  const attr = document.documentElement.dataset.theme;
  if (attr && attr in THEME_LOGO_MAP) return attr as ThemeId;
  return 'midnight-coral';
}

interface WeaselLogoProps {
  size?: number;
  theme?: ThemeId;
  className?: string;
}

/**
 * Theme-aware minimalist Weasel Browser emblem:
 * Automatically switches between the 4 theme-matched weasel squircle logos
 * whenever `data-theme` on `<html>` changes.
 */
export const WeaselLogo: React.FC<WeaselLogoProps> = ({ size = 56, theme, className = '' }) => {
  const [activeTheme, setActiveTheme] = useState<ThemeId>(() => theme ?? readDocumentTheme());

  useEffect(() => {
    if (theme) {
      setActiveTheme(theme);
      return;
    }
    setActiveTheme(readDocumentTheme());
    if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return;
    const observer = new MutationObserver(() => {
      setActiveTheme(readDocumentTheme());
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => observer.disconnect();
  }, [theme]);

  const logoSrc = getLogoForTheme(theme ?? activeTheme);

  return (
    <img
      src={logoSrc}
      alt="Weasel Browser"
      width={size}
      height={size}
      draggable={false}
      style={{ filter: 'drop-shadow(0 0 18px var(--v-accent-glow))' }}
      className={`shrink-0 select-none transition-[filter] duration-200 ${className}`}
    />
  );
};
