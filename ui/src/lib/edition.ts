declare const __NERO_EDITION__: 'personal' | 'freelance' | 'business' | 'corporate' | undefined;

export type AppEditionSlug = 'personal' | 'freelance' | 'business' | 'corporate';

export const APP_EDITION: AppEditionSlug =
  typeof __NERO_EDITION__ !== 'undefined' && __NERO_EDITION__ === 'personal'
    ? 'personal'
    : typeof __NERO_EDITION__ !== 'undefined' && __NERO_EDITION__ === 'business'
    ? 'business'
    : typeof __NERO_EDITION__ !== 'undefined' && __NERO_EDITION__ === 'corporate'
    ? 'corporate'
    : 'freelance';

export const IS_PERSONAL_APP = APP_EDITION === 'personal';
export const IS_FREELANCE_APP = APP_EDITION === 'freelance';
export const IS_BUSINESS_APP = APP_EDITION === 'business';
export const IS_CORPORATE_APP = APP_EDITION === 'corporate';

export const APP_VERSION = 'v4.1';

export const APP_META = IS_PERSONAL_APP
  ? {
      edition: 'personal' as const,
      version: APP_VERSION,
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
      version: APP_VERSION,
      nameFa: 'نِرو بیزینس',
      nameEn: 'Nero Business',
      taglineFa: 'حسابداری فروشگاه، صندوق POS، انبارداری و سود و زیان',
      badgeFa: 'کسب‌وکار',
      defaultPort: 4782,
      mcpServerName: 'nero-business',
      mcpBinaryExe: 'nero-business-mcp.exe',
      installDirWin: '%LOCALAPPDATA%\\Nero Business',
    }
  : IS_CORPORATE_APP
  ? {
      edition: 'corporate' as const,
      version: APP_VERSION,
      nameFa: 'نِرو شرکتی',
      nameEn: 'Nero Corporate',
      taglineFa: 'حسابداری شرکتی، حقوق و دستمزد، مراکز هزینه، اموال و تنخواه',
      badgeFa: 'شرکتی',
      defaultPort: 4783,
      mcpServerName: 'nero-corporate',
      mcpBinaryExe: 'nero-corporate-mcp.exe',
      installDirWin: '%LOCALAPPDATA%\\Nero Corporate',
    }
  : {
      edition: 'freelance' as const,
      version: APP_VERSION,
      nameFa: 'نِرو فریلنس',
      nameEn: 'Nero Freelance',
      taglineFa: 'حسابداری حرفه‌ای فریلنسری، پروژه‌ها و دفتر دوطرفه',
      badgeFa: 'فریلنس',
      defaultPort: 4780,
      mcpServerName: 'nero-freelance',
      mcpBinaryExe: 'nero-freelance-mcp.exe',
      installDirWin: '%LOCALAPPDATA%\\Nero Freelance',
    };
