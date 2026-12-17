import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig(({ mode }) => {
  const edition = mode === 'personal' ? 'personal' : 'freelance';
  const outDir =
    mode === 'personal' ? 'dist-personal' : mode === 'freelance' ? 'dist-freelance' : 'dist';
  const defaultPort = edition === 'personal' ? 4781 : 4780;
  const pageTitle =
    edition === 'personal'
      ? 'نِرو شخصی | Nero Personal — مدیریت مالی شخصی و خانواده'
      : 'نِرو فریلنس | Nero Freelance — حسابداری حرفه‌ای فریلنسری و MCP';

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
      port: edition === 'personal' ? 5174 : 5173,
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
