declare const __NERO_EDITION__: 'personal' | 'freelance' | 'business' | undefined;

export type AppEditionSlug = 'personal' | 'freelance' | 'business';

export const APP_EDITION: AppEditionSlug =
  typeof __NERO_EDITION__ !== 'undefined' && __NERO_EDITION__ === 'personal'
    ? 'personal'
    : typeof __NERO_EDITION__ !== 'undefined' && __NERO_EDITION__ === 'business'
    ? 'business'
    : 'freelance';

export const IS_PERSONAL_APP = APP_EDITION === 'personal';
export const IS_FREELANCE_APP = APP_EDITION === 'freelance';
export const IS_BUSINESS_APP = APP_EDITION === 'business';

export const APP_META = IS_PERSONAL_APP
  ? {
      edition: 'personal' as const,
      nameFa: 'نِرو شخصی',
      nameEn: 'Nero Personal',
      taglineFa: 'حسابداری شخصی و خانواده — دقیق، آفلاین و هوشمند',
      badgeFa: 'شخصی',
      defaultPort: 4781,
      mcpServerName: 'nero-personal',
      mcpBinaryExe: 'nero-personal-mcp.exe',
      installDirWin: '%LOCALAPPDATA%\\Nero Personal',
    }
  : IS_BUSINESS_APP
  ? {
      edition: 'business' as const,
      nameFa: 'نِرو بیزینس',
      nameEn: 'Nero Business',
      taglineFa: 'حسابداری فروشگاه، صندوق POS، انبارداری و سود و زیان',
      badgeFa: 'کسب‌وکار',
      defaultPort: 4782,
      mcpServerName: 'nero-business',
      mcpBinaryExe: 'nero-business-mcp.exe',
      installDirWin: '%LOCALAPPDATA%\\Nero Business',
    }
  : {
      edition: 'freelance' as const,
      nameFa: 'نِرو فریلنس',
      nameEn: 'Nero Freelance',
      taglineFa: 'حسابداری حرفه‌ای فریلنسری، پروژه‌ها و دفتر دوطرفه',
      badgeFa: 'فریلنس',
      defaultPort: 4780,
      mcpServerName: 'nero-freelance',
      mcpBinaryExe: 'nero-freelance-mcp.exe',
      installDirWin: '%LOCALAPPDATA%\\Nero Freelance',
    };
