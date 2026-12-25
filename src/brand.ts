// Switch `tenant` to 'ares' and drop the overrides once Desy publishes the Ares tenant.
export const brand = {
  tenant: 'whitelabel',
  name: 'Ares AI',
  font: '-apple-system, BlinkMacSystemFont, sans-serif',
  radius: '0.375rem',
  light: { accent: '#5d3be0', onAccent: '#ffffff' },
  dark: { accent: '#9179ff', onAccent: '#0e0e12' },
} as const;
