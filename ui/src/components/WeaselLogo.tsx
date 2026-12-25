import React from 'react';
import weaselLogo from '../assets/logo.png';
import type { ThemeId } from '../types/browser';

export const THEME_LOGO_MAP: Record<ThemeId, string> = {
  'midnight-coral': weaselLogo,
  'cyber-violet': weaselLogo,
  'emerald-gold': weaselLogo,
  'noir-cream': weaselLogo,
  'crimson-ash': weaselLogo,
  'rose-espresso': weaselLogo,
  'ochre-onyx': weaselLogo,
  'plum-dusk': weaselLogo,
};

export function getLogoForTheme(_theme?: string | null): string {
  return weaselLogo;
}

interface WeaselLogoProps {
  size?: number;
  theme?: ThemeId;
  className?: string;
}

/**
 * Unified minimalist Weasel Browser emblem (Midnight Coral orange edition)
 * shared consistently across all themes.
 */
export const WeaselLogo: React.FC<WeaselLogoProps> = ({ size = 56, className = '' }) => {
  return (
    <img
      src={weaselLogo}
      alt="Weasel Browser"
      width={size}
      height={size}
      draggable={false}
      style={{ filter: 'drop-shadow(0 0 18px var(--v-accent-glow))' }}
      className={`shrink-0 select-none transition-[filter] duration-200 ${className}`}
    />
  );
};
