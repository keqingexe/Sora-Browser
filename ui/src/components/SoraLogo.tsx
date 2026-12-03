import React from 'react';
import logoSvg from '../assets/logo.svg';

interface SoraLogoProps {
  size?: number;
  className?: string;
}

/**
 * Modern minimalist Sora Browser emblem:
 * Luminous geometric "S" sky-ribbon on a Midnight Ember squircle.
 */
export const SoraLogo: React.FC<SoraLogoProps> = ({ size = 56, className = '' }) => {
  return (
    <img
      src={logoSvg}
      alt="Sora Browser"
      width={size}
      height={size}
      draggable={false}
      className={`shrink-0 select-none drop-shadow-[0_0_16px_rgba(255,94,91,0.38)] ${className}`}
    />
  );
};
