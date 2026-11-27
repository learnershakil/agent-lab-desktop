export const Theme = {
  colors: {
    background: '#0A0A0D',
    surface: '#141418',
    surfaceElevated: '#1E1A18',
    border: '#2C221E',
    borderActive: '#F97316',
    primary: '#F97316',
    primaryHover: '#EA580C',
    primaryLight: '#FB923C',
    primaryBg: 'rgba(249, 115, 22, 0.14)',
    primaryBorder: 'rgba(249, 115, 22, 0.35)',
    text: '#FFFFFF',
    textSecondary: '#A1A1AA',
    textMuted: '#71717A',
    success: '#22C55E',
    warning: '#F59E0B',
    danger: '#EF4444',
  },
  heroGradient: 'linear-gradient(135deg, #0D0605 0%, #5C1B09 40%, #BD3D0E 76%, #EA580C 100%)',
} as const;

export const AVATAR_COLORS = [
  { bg: 'rgba(249, 115, 22, 0.18)', text: '#FB923C', border: 'rgba(249, 115, 22, 0.45)' },
  { bg: 'rgba(234, 88, 12, 0.18)', text: '#FDBA74', border: 'rgba(234, 88, 12, 0.45)' },
  { bg: 'rgba(245, 158, 11, 0.18)', text: '#FCD34D', border: 'rgba(245, 158, 11, 0.45)' },
  { bg: 'rgba(239, 68, 68, 0.16)', text: '#FCA5A5', border: 'rgba(239, 68, 68, 0.4)' },
  { bg: 'rgba(255, 255, 255, 0.1)', text: '#F4F4F5', border: 'rgba(255, 255, 255, 0.25)' },
] as const;

export const CATEGORY_COLOR_SWATCHES = [
  '#F97316',
  '#3B82F6',
  '#10B981',
  '#8B5CF6',
  '#EC4899',
  '#F59E0B',
  '#06B6D4',
  '#EF4444',
] as const;

export const COMMON_OAUTH_PRESETS = [
  { label: 'Google Auth', domains: ['accounts.google.com', 'accounts.youtube.com'] },
  { label: 'OpenAI Auth', domains: ['openai.com', 'auth.openai.com', 'auth0.openai.com'] },
  { label: 'Meta / FB / IG', domains: ['auth.meta.com', 'meta.com', 'meta.ai', 'facebook.com', 'instagram.com'] },
  { label: 'GitHub', domains: ['github.com'] },
  { label: 'Apple ID', domains: ['appleid.apple.com'] },
  { label: 'Microsoft', domains: ['login.microsoftonline.com'] },
] as const;

/**
 * Deterministic avatar color derived from immutable agent UUID so renaming never shifts color.
 */
export function getAvatarColor(id: string) {
  let hash = 0;
  for (let i = 0; i < id.length; i++) {
    hash = (hash << 5) - hash + id.charCodeAt(i);
    hash |= 0;
  }
  return AVATAR_COLORS[Math.abs(hash) % AVATAR_COLORS.length];
}
