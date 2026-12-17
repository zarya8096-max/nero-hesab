import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig(({ mode }) => {
  const edition =
    mode === 'personal'
      ? 'personal'
      : mode === 'business'
      ? 'business'
      : mode === 'corporate'
      ? 'corporate'
      : 'freelance';
  const outDir =
    mode === 'personal'
      ? 'dist-personal'
      : mode === 'business'
      ? 'dist-business'
      : mode === 'corporate'
      ? 'dist-corporate'
      : mode === 'freelance'
      ? 'dist-freelance'
      : 'dist';
  const defaultPort =
    edition === 'personal' ? 4781 : edition === 'business' ? 4782 : edition === 'corporate' ? 4783 : 4780;
  const devPort =
    edition === 'personal' ? 5174 : edition === 'business' ? 5175 : edition === 'corporate' ? 5176 : 5173;
  const pageTitle =
    edition === 'personal'
      ? 'نِرو شخصی | Nero Personal — حسابداری شخصی، دقیق و هوشمند'
      : edition === 'business'
      ? 'نِرو بیزینس | Nero Business — حسابداری حرفه‌ای فروشگاه، انبارداری و POS'
      : edition === 'corporate'
      ? 'نِرو شرکتی | Nero Corporate — سامانه جامع حسابداری شرکتی، حقوق و دستمزد و مراکز هزینه'
      : 'نِرو فریلنس | Nero Freelance — حسابداری حرفه‌ای فریلنسری و دفتر دوطرفه';

  return {
    plugins: [
      react(),
      tailwindcss(),
      {
        name: 'nero-html-title',
        transformIndexHtml(html) {
          return html.replace(/<title>.*?<\/title>/, `<title>${pageTitle}</title>`);
        },
      },
    ],
    define: {
      __NERO_EDITION__: JSON.stringify(edition),
    },
    server: {
      port: devPort,
      strictPort: true,
      proxy: {
        '/api': { target: `http://127.0.0.1:${defaultPort}`, changeOrigin: true },
        '/mcp': { target: `http://127.0.0.1:${defaultPort}`, changeOrigin: true },
        '/docs': { target: `http://127.0.0.1:${defaultPort}`, changeOrigin: true },
      },
    },
    build: {
      outDir,
      emptyOutDir: true,
      rollupOptions: {
        output: {
          manualChunks: {
            'charts-vendor': ['recharts'],
            'icons-vendor': ['lucide-react'],
          },
        },
      },
    },
  };
});
