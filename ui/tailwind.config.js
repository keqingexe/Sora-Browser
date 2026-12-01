/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {
      colors: {
        obsidian: '#0F0D0C',
        espresso: '#181412',
        parchment: '#F5EFE6',
        cream: '#E6DCCD',
        burgundy: {
          DEFAULT: '#5C1A24',
          light: '#7A2330',
          deep: '#3D1017',
        },
        mahogany: '#3B281E',
        brass: {
          DEFAULT: '#C5A059',
          bright: '#DFBE78',
          muted: '#8F723B',
        },
      },
      fontFamily: {
        serif: ['"Cormorant Garamond"', '"Playfair Display"', 'Georgia', 'serif'],
        sans: ['"Plus Jakarta Sans"', 'Inter', 'system-ui', 'sans-serif'],
        mono: ['"JetBrains Mono"', 'ui-monospace', 'SFMono-Regular', 'monospace'],
      },
      boxShadow: {
        brass: '0 0 0 1px rgba(197, 160, 89, 0.22), 0 16px 40px -12px rgba(0, 0, 0, 0.75)',
        burgundy: '0 0 24px -4px rgba(122, 35, 48, 0.55)',
      },
    },
  },
  plugins: [],
};
