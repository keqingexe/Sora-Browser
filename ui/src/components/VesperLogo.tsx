import React from 'react';
import logoSvg from '../assets/logo.svg';

interface VesperLogoProps {
  size?: number;
  className?: string;
}

/**
 * Modern minimalist Vellum Browser emblem:
 * Floating layered Electric Coral Zen frame on a Midnight Ember squircle.
 */
export const VesperLogo: React.FC<VesperLogoProps> = ({ size = 56, className = '' }) => {
  return (
    <img
      src={logoSvg}
      alt="Vellum Browser"
      width={size}
      height={size}
      draggable={false}
      className={`shrink-0 select-none drop-shadow-[0_0_16px_rgba(255,94,91,0.38)] ${className}`}
    />
  );
};
