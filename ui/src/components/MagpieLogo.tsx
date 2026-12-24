import React from 'react';
import logoSvg from '../assets/logo.svg';

interface MagpieLogoProps {
  size?: number;
  className?: string;
}

/**
 * Modern minimalist Magpie Browser emblem:
 * Two-tone geometric magpie silhouette on a Midnight Ember squircle.
 */
export const MagpieLogo: React.FC<MagpieLogoProps> = ({ size = 56, className = '' }) => {
  return (
    <img
      src={logoSvg}
      alt="Magpie Browser"
      width={size}
      height={size}
      draggable={false}
      className={`shrink-0 select-none drop-shadow-[0_0_16px_rgba(255,94,91,0.38)] ${className}`}
    />
  );
};
