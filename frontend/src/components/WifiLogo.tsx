import React from 'react';

interface WifiLogoProps {
  bars?: number;
  connected?: boolean;
  className?: string;
}

/**
 * Clean Git-style dynamic WiFi signal emblem (0..4 bars).
 */
export const WifiLogo: React.FC<WifiLogoProps> = ({
  bars = 4,
  connected = true,
  className = 'h-5 w-5',
}) => {
  const activeColor = !connected || bars <= 0
    ? 'text-[#cf222e]'
    : bars >= 3
      ? 'text-[#1a7f37]'
      : 'text-[#9a6700]';

  const level = connected ? Math.max(0, Math.min(4, bars)) : 0;

  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={`${className} ${activeColor}`}
      aria-hidden="true"
    >
      {/* Outer wave (bar 4) */}
      <path
        d="M2.5 8.8a14.5 14.5 0 0 1 19 0"
        className={level >= 4 ? 'opacity-100' : 'opacity-20'}
      />
      {/* Mid-outer wave (bar 3) */}
      <path
        d="M5.7 12.2a9.8 9.8 0 0 1 12.6 0"
        className={level >= 3 ? 'opacity-100' : 'opacity-20'}
      />
      {/* Inner wave (bar 2) */}
      <path
        d="M8.9 15.6a5.1 5.1 0 0 1 6.2 0"
        className={level >= 2 ? 'opacity-100' : 'opacity-20'}
      />
      {/* Base dot (bar 1+) */}
      <circle
        cx="12"
        cy="19"
        r="1.35"
        fill="currentColor"
        stroke="none"
        className={level >= 1 ? 'opacity-100' : 'opacity-30'}
      />
      {/* Slash when disconnected */}
      {!connected && <line x1="3" y1="3" x2="21" y2="21" strokeWidth={2} />}
    </svg>
  );
};
