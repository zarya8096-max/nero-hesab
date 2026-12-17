<div dir="rtl" align="right">

# نِرو حساب | Nero Hesab

**برنامه حسابداری شخصی و فریلنسری مدرن، فارسی (RTL)، فوق‌سریع برای ویندوز — طراحی‌شده از روز اول برای هم‌زیستی ایده‌آل انسان و ایجنت‌های هوش مصنوعی**

[![Windows Build](https://github.com/zarya8096-max/nero-hesab/actions/workflows/ci-release.yml/badge.svg)](https://github.com/zarya8096-max/nero-hesab/actions/workflows/ci-release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-indigo.svg)](LICENSE)

---

## ✨ چرا نِرو حساب؟

نِرو حساب با هدف ارائه **بهترین رابط و تجربه کاربری (UI/UX)** برای فریلنسرها و مدیریت مالی شخصی در ایران ساخته شده و هم‌زمان یک **زیرساخت کامل Agent-First** برای اتصال مدل‌های متن‌باز (Ollama، LM Studio، vLLM، Qwen، DeepSeek، Llama) و ایجنت‌های خارجی (Claude Desktop، Cursor، Antigravity، Hermes، OpenClaw، ربات‌های تلگرام و n8n) فراهم می‌کند.

### 🎯 امکانات حسابداری انسانی (ساده، دقیق و دلنشین)
- **طراحی چشم‌نواز فارسی RTL**: فونت داخلی آفلاین `Vazirmatn`، تم **تیره مدرن (Obsidian)** و **روشن مینیمال (Warm Alabaster)**، ارقام فارسی/لاتین، سوئیچ تومان/ریال و **تقویم شمسی دقیق** در سراسر برنامه.
- **ثبت فوق‌سریع با زبان طبیعی فارسی**: در Command Palette (`Ctrl+K`) یا نوار ثبت سریع (`Alt+N`) به فارسی بنویسید:
  - `۲۵۰ هزار تومن قهوه از بلوبانک`
  - `دریافت ۱۵ میلیون از آرتا به ملت`
  - `انتقال ۵۰۰ تتر از کیف پول تتر به ملت`
- **کارت‌های بانکی ایران و چندارزی**: نمایش کارت‌های بانکی (بلوبانک، ملت، سامان، ملی و...) با کپی یک‌کلیکی شماره کارت و شبا، کیف‌پول تتر (`USDT`)، دلار (`USD`)، یورو (`EUR`) و درهم (`AED`) با محاسبه یکپارچه کل دارایی.
- **استودیو فریلنسری کامل**: مدیریت کارفرمایان، پروژه‌ها (با اسلایدر پیشرفت، مبلغ قرارداد، دریافتی و مانده طلب)، صدور **صورتحساب رسمی فارسی قابل چاپ / PDF** و تسویه یک‌کلیکی متصل به حساب بانکی.
- **بودجه‌بندی، اهداف مالی، بدهی/طلب و اشتراک‌ها**: بودجه ماهانه شمسی با هشدار سقف مصرف، اهداف پس‌انداز، پیگیری بدهی‌ها و طلب‌ها، و پرداخت‌های دوره‌ای (اجاره، سرور، اینترنت، قسط).
- **گزارش‌ها و تحلیل مالی**: نمودار روند ۶ ماهه شمسی، تفکیک هزینه‌ها، محاسبه **باند مالی (Runway)**، سودآوری کارفرمایان، خروجی اکسل فارسی (`CSV UTF-8 BOM`) و پشتیبان کامل `JSON`.

### 🤖 معماری Agent-First و هوش مصنوعی متن‌باز
- **پشتیبانی بومی از پروتکل MCP (Model Context Protocol)**:
  - **Streamable HTTP MCP** روی `POST http://127.0.0.1:4780/mcp`
  - باینری مستقل `nero-hesab-mcp.exe` (Stdio) برای **Claude Desktop / Cursor / Antigravity / Hermes**
  - ۲۴ ابزار استاندارد (Tools)، ۶ منبع زنده (Resources) و ۳ پرامپت تحلیلی آماده (Prompts)
- **دستیار هوشمند داخلی (BYOK و مدل‌های متن‌باز)**:
  - اتصال مستقیم به **Ollama محلی** (با شناسایی خودکار مدل‌های نصب‌شده)، **LM Studio**، **vLLM**، **OpenRouter**، **AvalAI / هر API سازگار با OpenAI**، **Anthropic Claude** و **Google Gemini**
  - مجهز به **Function Calling واقعی** روی دفتر حسابداری + حالت **هوشمند آفلاین** حتی بدون اینترنت!
- **امنیت Human-in-the-Loop و صندوق تایید ایجنت (Approval Queue)**:
  - ساخت کلید API اختصاصی (`nh_live_...`) برای هر ایجنت با ۴ سطح دسترسی:
    1. `read_only` (فقط خواندن)
    2. `propose_only` (ثبت پیشنهاد در صف تایید انسان — پیش‌فرض امن)
    3. `auto_under_limit` (اجرای خودکار زیر سقف مبلغ و صف تایید برای مبالغ بالا)
    4. `full_access` (دسترسی کامل با ثبت در لاگ ممیزی)
- **همگام‌سازی لحظه‌ای (SSE) + وب‌هوک + OpenAPI 3.1**:
  - هر اقدامی که ایجنت انجام دهد یا پیشنهاد دهد، در همان لحظه در رابط ویندوز با نوتیفیکیشن زنده نمایش داده می‌شود!

---

## 🏗️ معماری فنی

```text
nero-hesab/
├── crates/
│   ├── nero-core/     # هسته حسابداری Rust، دیتابیس SQLite (WAL)، تقویم شمسی، NLP فارسی، ۲۴ ابزار و موتور سیاست امنیتی
│   ├── nero-ai/       # کلاینت LLM چندسرویسه (Ollama، OpenAI-compat، OpenRouter، Claude، Gemini) + حلقه Function Calling
│   ├── nero-server/   # سرور Axum شامل REST API v1، OpenAPI 3.1، استریم زنده SSE، وب‌هوک و Streamable HTTP MCP (/mcp)
│   └── nero-mcp/      # سرور مستقل MCP روی stdio (nero-hesab-mcp.exe)
├── ui/                # رابط کاربری React 19 + TypeScript + Tailwind CSS v4 + Recharts + فونت آفلاین Vazirmatn
├── src-tauri/         # پوسته دسکتاپ بومی ویندوز (Tauri v2 + WebView2) با اجرای داخلی سرور API و MCP
└── sdk/python/        # SDK سبک و بدون وابستگی پایتون + نمونه اتصال ایجنت محلی Ollama
```

---

## 🚀 اجرا و توسعه

### ۱. اجرای سریع نسخه سرور + وب (ویندوز / لینوکس / مک)
```bash
# بیلد فرانت‌اند
cd ui && npm install && npm run build && cd ..

# اجرای سرور (رابط کاربری + REST API + MCP روی پورت ۴۷۸۰)
cargo run --release --bin nero-hesab-server
```
سپس مرورگر را روی `http://127.0.0.1:4780` باز کنید.

### ۲. ساخت نسخه دسکتاپ ویندوز (`.exe` / `.msi`)
```bash
cargo install tauri-cli --version "^2"
cd src-tauri && cargo tauri build --bundles nsis,msi
```
همچنین با هر Push روی شاخه `main`، فایل‌های نصبی ویندوز (`Nero Hesab Setup.exe`، `.msi` و `nero-hesab-mcp.exe`) به‌صورت خودکار در **GitHub Actions Artifacts** ساخته می‌شوند.

### ۳. اتصال Claude Desktop یا Cursor به نِرو حساب (MCP)
```json
{
  "mcpServers": {
    "nero-hesab": {
      "url": "http://127.0.0.1:4780/mcp",
      "headers": {
        "Authorization": "Bearer nh_live_YOUR_AGENT_KEY"
      }
    }
  }
}
```

### ۴. اتصال ایجنت پایتون + مدل متن‌باز Ollama
```bash
python3 sdk/python/ollama_agent_example.py "امروز ۲۸۰ هزار تومن کافه از بلوبانک خرج کردم ثبتش کن"
```

---

</div>

## English Summary

**Nero Hesab** is an open-source, AI-Native, Agent-First Personal & Freelance Accounting app for Windows (Persian RTL crafted with `Vazirmatn`, Jalali calendar, Iranian bank cards, multi-currency USDT/USD/EUR, printable Persian invoices, budgets, savings goals, and financial runway analytics).

Built with **Rust + SQLite (WAL) + Tauri v2 + React 19 + Tailwind v4**, featuring:
- **Native MCP Server** (both Streamable HTTP at `POST /mcp` and standalone stdio binary `nero-hesab-mcp`) with 24 typed tools, 6 live resources, and 3 prompts.
- **Full Local REST API + OpenAPI 3.1 + SSE Realtime Events + Webhooks**.
- **Built-in Open-Source & BYOK AI Copilot** supporting **Ollama**, **LM Studio**, **vLLM**, **OpenRouter**, **OpenAI-compatible**, **Anthropic**, and **Gemini**, with real multi-turn tool calling and offline Persian NLP fallback.
- **Human-in-the-Loop Agent Approval Queue** & scoped API keys (`read_only`, `propose_only`, `auto_under_limit`, `full_access`).
