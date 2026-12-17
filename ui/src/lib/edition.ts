declare const __NERO_EDITION__: 'personal' | 'freelance' | undefined;

export type AppEditionSlug = 'personal' | 'freelance';

export const APP_EDITION: AppEditionSlug =
  typeof __NERO_EDITION__ !== 'undefined' && __NERO_EDITION__ === 'personal'
    ? 'personal'
    : 'freelance';

export const IS_PERSONAL_APP = APP_EDITION === 'personal';
export const IS_FREELANCE_APP = APP_EDITION === 'freelance';

export const APP_META = IS_PERSONAL_APP
  ? {
      edition: 'personal' as const,
      nameFa: 'نِرو شخصی',
      nameEn: 'Nero Personal',
      taglineFa: 'مدیریت مالی شخصی و خانواده — آفلاین و هوشمند',
      badgeFa: 'شخصی',
      defaultPort: 4781,
      mcpServerName: 'nero-personal',
      mcpBinaryExe: 'nero-personal-mcp.exe',
      installDirWin: 'C:\\Program Files\\Nero Personal',
    }
  : {
      edition: 'freelance' as const,
      nameFa: 'نِرو فریلنس',
      nameEn: 'Nero Freelance',
      taglineFa: 'حسابداری حرفه‌ای فریلنسری، پروژه‌ها و MCP محلی',
      badgeFa: 'فریلنس',
      defaultPort: 4780,
      mcpServerName: 'nero-freelance',
      mcpBinaryExe: 'nero-freelance-mcp.exe',
      installDirWin: 'C:\\Program Files\\Nero Freelance',
    };
