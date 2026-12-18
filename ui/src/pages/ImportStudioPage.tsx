import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowDownLeft,
  ArrowLeftRight,
  ArrowUpRight,
  Check,
  CheckCircle2,
  ClipboardPaste,
  FileSpreadsheet,
  FolderInput,
  Hand,
  Image as ImageIcon,
  Loader2,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Upload,
  Wand2,
  X,
  ZoomIn,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { IS_FREELANCE_APP, IS_PERSONAL_APP } from '../lib/edition';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { AutoRule, ImportBatch, ImportItem } from '../lib/types';

const DEMO_PERSONAL_TEXT = `بانک ملی
واریز: 420,000,000 ریال
بابت: واریز حقوق ماهانه
1405/09/24

---

بلوبانک
خرید 1,280,000 تومان از سوپرمارکت هایپراستار
1405/09/25

---

بلوبانک
خرید 380,000 تومان از کافه لمیز
1405/09/25

---

بانک ملی
برداشت: 42,000,000 ریال
شرح: قسط ماهانه وام بانک ملی
1405/09/25

---

بلوبانک
پرداخت 260,000 تومان اسنپ رفت و برگشت
1405/09/26

---

بلوبانک
خرید 640,000 تومان از داروخانه دکتر راد
1405/09/26`;

const DEMO_FREELANCE_TEXT = `بانک ملت
برداشت: 18,500,000 ریال
شرح: خرید تجهیزات استودیو و کابل
حساب: 4456
مانده: 78,300,000 ریال
1405/09/24

---

بلوبانک
خرید 420,000 تومان از کافه لمیز
1405/09/24

---

بانک ملت
واریز: 220,000,000 ریال
بابت: پیش‌پرداخت فاز دوم پروژه استودیو آرتا
حساب: 4456
1405/09/25

---

بلوبانک
خرید 1,280,000 تومان از سوپرمارکت هایپراستار
1405/09/25

---

بانک سامان
برداشت: 9,800,000 ریال
شرح: تمدید سرور ابری و اشتراک اینترنت
1405/09/26

---

بلوبانک
پرداخت 310,000 تومان اسنپ رفت و برگشت جلسه کاری
1405/09/26`;

const DEMO_MIXED_TEXT = IS_PERSONAL_APP ? DEMO_PERSONAL_TEXT : DEMO_FREELANCE_TEXT;

async function prepareImage(file: File): Promise<{ ocrBase64: string; thumbDataUrl: string; mime: string }> {
  return new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => {
      const rawDataUrl = String(reader.result || '');
      const img = new Image();
      img.onload = () => {
        // 1. Readable OCR size (max 1280px)
        const maxOcr = 1280;
        const scale = Math.min(1, maxOcr / Math.max(img.width, img.height));
        const cw = Math.max(1, Math.round(img.width * scale));
        const ch = Math.max(1, Math.round(img.height * scale));
        const c1 = document.createElement('canvas');
        c1.width = cw;
        c1.height = ch;
        c1.getContext('2d')?.drawImage(img, 0, 0, cw, ch);
        const ocrUrl = c1.toDataURL('image/jpeg', 0.82);

        // 2. Crisp compact preview thumbnail (max 360px so zoom modal is readable too!)
        const maxThumb = 420;
        const tScale = Math.min(1, maxThumb / Math.max(img.width, img.height));
        const tw = Math.max(1, Math.round(img.width * tScale));
        const th = Math.max(1, Math.round(img.height * tScale));
        const c2 = document.createElement('canvas');
        c2.width = tw;
        c2.height = th;
        c2.getContext('2d')?.drawImage(img, 0, 0, tw, th);
        const thumbUrl = c2.toDataURL('image/jpeg', 0.72);

        resolve({
          ocrBase64: ocrUrl.split(',')[1] || '',
          thumbDataUrl: thumbUrl,
          mime: 'image/jpeg',
        });
      };
      img.onerror = () => {
        resolve({
          ocrBase64: rawDataUrl.split(',')[1] || '',
          thumbDataUrl: rawDataUrl,
          mime: file.type || 'image/jpeg',
        });
      };
      img.src = rawDataUrl;
    };
    reader.readAsDataURL(file);
  });
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result || '').split(',')[1] || '');
    r.onerror = () => reject(new Error('خطا در خواندن فایل'));
    r.readAsDataURL(file);
  });
}

export const ImportStudioPage: React.FC = () => {
  const { accounts, categories, projects, aiProviders, settings, refreshAll, pushToast } = useApp();

  const [batches, setBatches] = useState<ImportBatch[]>([]);
  const [activeBatchId, setActiveBatchId] = useState<string | null>(null);
  const [items, setItems] = useState<ImportItem[]>([]);
  const [dragOver, setDragOver] = useState(false);

  // Input mode & Vision settings
  const [imageMode, setImageMode] = useState<'ai_vision' | 'manual'>('ai_vision');
  const [providerId, setProviderId] = useState('');
  const [localWorkerOnline, setLocalWorkerOnline] = useState(false);
  const [pasteOpen, setPasteOpen] = useState(false);
  const [pasteText, setPasteText] = useState('');

  // Concurrent queue progress (supports 100+ photos smoothly!)
  const [queueProgress, setQueueProgress] = useState<{
    active: boolean;
    done: number;
    total: number;
    extracted: number;
    currentFile: string;
  }>({ active: false, done: 0, total: 0, extracted: 0, currentFile: '' });
  const cancelQueueRef = useRef(false);

  // Triage filters & search
  const [filter, setFilter] = useState<'all' | 'staged' | 'expense' | 'income' | 'transfer' | 'uncategorized' | 'duplicates' | 'committed'>('all');
  const [search, setSearch] = useState('');

  // Busy flags
  const [organizing, setOrganizing] = useState(false);
  const [committing, setCommitting] = useState(false);

  // Bulk edit dropdown values
  const [bulkAccountId, setBulkAccountId] = useState('');
  const [bulkCategoryId, setBulkCategoryId] = useState('');
  const [bulkKind, setBulkKind] = useState('');

  // Lightbox zoom preview for receipt/SMS image
  const [zoomImage, setZoomImage] = useState<{ url: string; title: string } | null>(null);

  // v4.1.0 Deterministic Auto-Rules Drawer (no AI needed)
  const [rulesOpen, setRulesOpen] = useState(false);
  const [autoRules, setAutoRules] = useState<AutoRule[]>([]);
  const [rulePattern, setRulePattern] = useState('');
  const [ruleCatId, setRuleCatId] = useState('');
  const [ruleAccId, setRuleAccId] = useState('');
  const [ruleTitle, setRuleTitle] = useState('');

  const fileInputRef = useRef<HTMLInputElement>(null);

  const loadRules = useCallback(async () => {
    try {
      setAutoRules(await api.listAutoRules());
    } catch {
      // ignore
    }
  }, []);

  const loadBatches = useCallback(async () => {
    const list = await api.listImportBatches();
    setBatches(list);
    return list;
  }, []);

  const loadItems = useCallback(async (batchId: string) => {
    const list = await api.listImportItems(batchId);
    setItems(list);
  }, []);

  useEffect(() => {
    api.getLocalWorkerStatus().then((st) => setLocalWorkerOnline(st.online)).catch(() => {});
    loadRules();
    loadBatches()
      .then((list) => {
        if (list.length > 0 && !activeBatchId) {
          setActiveBatchId(list[0].id);
          loadItems(list[0].id);
        }
      })
      .catch(() => {});
  }, [loadBatches, loadItems]);

  const ensureBatch = async (defaultName?: string, sourceType = 'mixed'): Promise<string> => {
    if (activeBatchId) return activeBatchId;
    const b = await api.createImportBatch(defaultName || '', sourceType);
    setBatches((prev) => [b, ...prev]);
    setActiveBatchId(b.id);
    return b.id;
  };

  const createNewBatch = async () => {
    const num = batches.length + 1;
    const b = await api.createImportBatch(`بسته ورود اسناد #${num}`, 'mixed');
    setBatches((prev) => [b, ...prev]);
    setActiveBatchId(b.id);
    setItems([]);
    pushToast('بسته جدید ساخته شد', b.name, 'success');
  };

  // Process any combination of 1..100+ images + XLSX/CSV/XML/TXT/HTML/JSON/ZIP files!
  const handleFiles = async (fileList: FileList | File[]) => {
    const files = Array.from(fileList);
    if (files.length === 0) return;

    const batchId = await ensureBatch(
      files.length === 1 ? `ورود ${files[0].name}` : `بسته انبوه (${files.length} فایل و عکس)`,
      'mixed'
    );

    const imageJobs: { filename: string; mime: string; ocrBase64: string; thumbDataUrl: string }[] = [];
    const docFiles: File[] = [];

    for (const f of files) {
      const ext = f.name.split('.').pop()?.toLowerCase() ?? '';
      if (f.type.startsWith('image/') || ['png', 'jpg', 'jpeg', 'webp'].includes(ext)) {
        const prep = await prepareImage(f);
        imageJobs.push({ filename: f.name, ...prep });
      } else {
        docFiles.push(f);
      }
    }

    // 1. Parse document files (XLSX, CSV, XML, TXT, JSON, HTML, ZIP) immediately
    let fileAddedTotal = 0;
    for (const df of docFiles) {
      try {
        const b64 = await fileToBase64(df);
        const res = await api.uploadFileToBatch(batchId, df.name, b64);
        fileAddedTotal += res.added_count;
        if (res.extracted_images && res.extracted_images.length > 0) {
          for (const zi of res.extracted_images) {
            imageJobs.push({
              filename: zi.filename,
              mime: zi.mime_type,
              ocrBase64: zi.image_base64,
              thumbDataUrl: `data:${zi.mime_type};base64,${zi.image_base64}`,
            });
          }
        }
      } catch (err) {
        pushToast(`خطا در خواندن ${df.name}`, err instanceof Error ? err.message : 'نامشخص', 'error');
      }
    }

    if (fileAddedTotal > 0) {
      pushToast(
        'فایل‌ها پردازش شدند',
        `${fmtDigits(fileAddedTotal, settings.persian_digits)} تراکنش از فایل‌ها استخراج شد`,
        'success'
      );
      await Promise.all([loadItems(batchId), loadBatches(), refreshAll()]);
    }

    // 2. Process images (either Fast Manual staging OR 3-worker concurrent AI Vision OCR queue!)
    if (imageJobs.length > 0) {
      if (imageMode === 'manual') {
        const defAcc = accounts.find((a) => a.is_default)?.id ?? accounts[0]?.id;
        const manualItems = imageJobs.map((img) => ({
          kind: 'expense',
          amount: 0,
          currency: 'IRT',
          original_unit: 'IRT',
          account_id: defAcc,
          title: img.filename.replace(/\.[^.]+$/, ''),
          source_file: img.filename,
          source_preview: img.thumbDataUrl,
          confidence: 0.5,
        }));
        await api.addImportItems(batchId, manualItems);
        pushToast(
          'عکس‌ها روی میز مرتب‌سازی قرار گرفتند',
          `${fmtDigits(imageJobs.length, settings.persian_digits)} تصویر برای مرتب‌سازی دستی اضافه شد`,
          'success'
        );
        await Promise.all([loadItems(batchId), loadBatches(), refreshAll()]);
        return;
      }

      // Concurrent 3-worker Vision OCR pipeline (smoothly handles 100+ screenshots!)
      cancelQueueRef.current = false;
      setQueueProgress({
        active: true,
        done: 0,
        total: imageJobs.length,
        extracted: 0,
        currentFile: imageJobs[0].filename,
      });

      let cursor = 0;
      let doneCount = 0;
      let extractedCount = 0;
      const concurrency = Math.min(3, imageJobs.length);

      const worker = async () => {
        while (!cancelQueueRef.current) {
          const idx = cursor++;
          if (idx >= imageJobs.length) break;
          const job = imageJobs[idx];
          setQueueProgress((p) => ({ ...p, currentFile: job.filename }));
          try {
            const res = await api.extractImageToBatch(batchId, {
              image_base64: job.ocrBase64,
              mime_type: job.mime,
              filename: job.filename,
              thumbnail_data_url: job.thumbDataUrl,
              provider_id: providerId || undefined,
            });
            extractedCount += res.added_count;
          } catch {
            // Even on network error, keep the thumbnail on workbench for manual entry
            await api.addImportItems(batchId, [
              {
                kind: 'expense',
                amount: 0,
                currency: 'IRT',
                original_unit: 'IRT',
                title: `تصویر ${job.filename} (آماده ورود دستی)`,
                source_file: job.filename,
                source_preview: job.thumbDataUrl,
                confidence: 0.2,
              },
            ]);
            extractedCount += 1;
          }
          doneCount += 1;
          setQueueProgress({
            active: true,
            done: doneCount,
            total: imageJobs.length,
            extracted: extractedCount,
            currentFile: job.filename,
          });
          if (doneCount % 3 === 0 || doneCount === imageJobs.length) {
            await loadItems(batchId);
          }
        }
      };

      await Promise.all(Array.from({ length: concurrency }, () => worker()));
      setQueueProgress((p) => ({ ...p, active: false }));
      await Promise.all([loadItems(batchId), loadBatches(), refreshAll()]);
      pushToast(
        'پردازش تصاویر کامل شد',
        `${fmtDigits(extractedCount, settings.persian_digits)} ردیف از ${fmtDigits(doneCount, settings.persian_digits)} تصویر آماده بررسی است`,
        'success'
      );
    }
  };

  const handlePasteSubmit = async (textOverride?: string) => {
    const txt = (textOverride ?? pasteText).trim();
    if (!txt) return;
    const batchId = await ensureBatch('ورود متنی پیامک‌ها و گردش حساب', 'sms');
    if (localWorkerOnline) {
      await api.ingestWithLocalWorker(txt, batchId).catch(() => null);
    }
    const b64 = btoa(unescape(encodeURIComponent(txt)));
    const res = await api.uploadFileToBatch(batchId, 'pasted_sms.txt', b64);
    setPasteText('');
    setPasteOpen(false);
    await Promise.all([loadItems(batchId), loadBatches(), refreshAll()]);
    pushToast(
      localWorkerOnline ? 'تحلیل سریع با Nero Local AI v5.0 انجام شد' : 'متن تحلیل شد',
      `${fmtDigits(res.added_count, settings.persian_digits)} تراکنش استخراج و تکراری‌ها بررسی شدند`,
      'success'
    );
  };

  const handleAiOrganize = async () => {
    if (!activeBatchId || organizing) return;
    setOrganizing(true);
    try {
      const res = await api.aiOrganizeBatch(activeBatchId, providerId || undefined);
      await Promise.all([loadItems(activeBatchId), loadBatches()]);
      pushToast('مرتب‌سازی هوشمند انجام شد', res.message, 'agent');
    } catch (err) {
      pushToast('خطا در مرتب‌سازی AI', err instanceof Error ? err.message : 'نامشخص', 'error');
    } finally {
      setOrganizing(false);
    }
  };

  const handleAddManualRow = async () => {
    const batchId = await ensureBatch('ثبت و مرتب‌سازی دستی', 'manual');
    const defAcc = accounts.find((a) => a.is_default)?.id ?? accounts[0]?.id;
    await api.addImportItems(batchId, [
      {
        kind: 'expense',
        amount: 0,
        currency: 'IRT',
        original_unit: 'IRT',
        account_id: defAcc,
        title: 'ردیف جدید',
        confidence: 1.0,
      },
    ]);
    await Promise.all([loadItems(batchId), loadBatches(), refreshAll()]);
  };

  const patchItem = async (itemId: string, patch: Record<string, unknown>) => {
    // Optimistic UI update for ultra-snappy spreadsheet feel!
    setItems((prev) => prev.map((it) => (it.id === itemId ? { ...it, ...patch } as ImportItem : it)));
    try {
      const updated = await api.updateImportItem(itemId, patch);
      setItems((prev) => prev.map((it) => (it.id === itemId ? updated : it)));
      loadBatches().catch(() => {});
    } catch (err) {
      pushToast('خطا در ذخیره ردیف', err instanceof Error ? err.message : 'نامشخص', 'error');
      if (activeBatchId) loadItems(activeBatchId);
    }
  };

  const stagedItems = useMemo(() => items.filter((i) => i.status === 'staged'), [items]);
  const selectedStaged = useMemo(() => stagedItems.filter((i) => i.is_selected), [stagedItems]);
  const duplicateCount = useMemo(() => stagedItems.filter((i) => i.is_duplicate).length, [stagedItems]);

  const filteredItems = useMemo(() => {
    const q = search.trim().toLowerCase();
    return items.filter((it) => {
      if (filter === 'staged' && it.status !== 'staged') return false;
      if (filter === 'committed' && it.status !== 'committed') return false;
      if (filter === 'expense' && it.kind !== 'expense') return false;
      if (filter === 'income' && it.kind !== 'income') return false;
      if (filter === 'transfer' && it.kind !== 'transfer') return false;
      if (filter === 'uncategorized' && (it.category_id || it.status !== 'staged')) return false;
      if (filter === 'duplicates' && !it.is_duplicate) return false;
      if (q) {
        const hay = `${it.title} ${it.notes || ''} ${it.source_file || ''} ${it.jalali_date}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [items, filter, search]);

  const runBulkEdit = async (body: Record<string, unknown>, toastMsg: string) => {
    if (!activeBatchId || selectedStaged.length === 0) return;
    await api.bulkEditImportItems(activeBatchId, {
      item_ids: selectedStaged.map((i) => i.id),
      ...body,
    });
    await Promise.all([loadItems(activeBatchId), loadBatches()]);
    pushToast('ویرایش گروهی اعمال شد', toastMsg, 'success');
  };

  const handleCommit = async () => {
    if (!activeBatchId || committing) return;
    const validSelected = selectedStaged.filter((i) => i.amount > 0);
    if (validSelected.length === 0) {
      pushToast('ردیف معتبری انتخاب نشده', 'مطمئن شوید ردیف‌های انتخاب‌شده مبلغ بیشتر از صفر دارند', 'error');
      return;
    }
    setCommitting(true);
    try {
      const res = await api.commitImportBatch(
        activeBatchId,
        validSelected.map((i) => i.id)
      );
      pushToast(
        'تراکنش‌ها با موفقیت ثبت شدند!',
        `${fmtDigits(res.committed, settings.persian_digits)} تراکنش در بخش هزینه و درآمد لحاظ و موجودی حساب‌ها بروزرسانی شد`,
        'success'
      );
      await Promise.all([loadItems(activeBatchId), loadBatches(), refreshAll()]);
    } catch (err) {
      pushToast('خطا در ثبت نهایی', err instanceof Error ? err.message : 'نامشخص', 'error');
    } finally {
      setCommitting(false);
    }
  };

  const selectedIncome = selectedStaged
    .filter((i) => i.kind === 'income')
    .reduce((s, i) => s + i.amount, 0);
  const selectedExpense = selectedStaged
    .filter((i) => i.kind === 'expense')
    .reduce((s, i) => s + i.amount, 0);

  return (
    <div className="animate-in space-y-5 pb-24">
      {/* 1. Batch Switcher & AI Provider Bar */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex flex-wrap items-center gap-2">
          <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
            <FolderInput className="h-4.5 w-4.5" />
          </div>
          <select
            value={activeBatchId ?? ''}
            onChange={(e) => {
              const id = e.target.value;
              setActiveBatchId(id || null);
              if (id) loadItems(id);
              else setItems([]);
            }}
            className="input-field !w-auto min-w-[240px] !py-2 !text-xs font-bold"
          >
            {batches.length === 0 && <option value="">هنوز بسته‌ای ساخته نشده — فایل یا عکس بیندازید</option>}
            {batches.map((b) => (
              <option key={b.id} value={b.id}>
                {b.name} ({fmtDigits(b.staged_items, settings.persian_digits)} آماده / {fmtDigits(b.committed_items, settings.persian_digits)} ثبت‌شده)
              </option>
            ))}
          </select>
          <button onClick={createNewBatch} className="btn-ghost !py-2 !text-xs">
            <Plus className="h-3.5 w-3.5 text-indigo-400" />
            بسته جدید
          </button>
          {activeBatchId && (
            <button
              onClick={async () => {
                if (!confirm('این بسته ورود و ردیف‌های موقتش حذف شود؟ (تراکنش‌های ثبت‌شده در دفتر اصلی دست نمی‌خورند)')) return;
                await api.deleteImportBatch(activeBatchId);
                const next = await loadBatches();
                if (next.length > 0) {
                  setActiveBatchId(next[0].id);
                  loadItems(next[0].id);
                } else {
                  setActiveBatchId(null);
                  setItems([]);
                }
                await refreshAll();
              }}
              title="حذف بسته موقت"
              className="flex h-9 w-9 items-center justify-center rounded-xl border border-[var(--border-subtle)] text-[var(--text-muted)] hover:bg-rose-500/15 hover:text-rose-400 cursor-pointer"
            >
              <Trash2 className="h-4 w-4" />
            </button>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <span
            className={`rounded-lg border px-2.5 py-1 text-[11px] font-semibold ${
              localWorkerOnline
                ? 'border-emerald-500/35 bg-emerald-500/12 text-emerald-500'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--text-muted)]'
            }`}
            title="پل محلی 127.0.0.1:4790 با موتور Nero Local AI v5.0"
          >
            {localWorkerOnline ? '● Nero Local AI v5.0 متصل' : '● پارسر آفلاین داخلی'}
          </span>
          <select
            value={providerId}
            onChange={(e) => setProviderId(e.target.value)}
            className="input-field !w-auto !py-2 !text-xs"
            title="مدل هوش مصنوعی برای Vision OCR و مرتب‌سازی هوشمند"
          >
            <option value="">مدل AI پیش‌فرض (Ollama / آفلاین هوشمند)</option>
            {aiProviders.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} ({p.model})
              </option>
            ))}
          </select>
          <button
            onClick={() => handlePasteSubmit(DEMO_MIXED_TEXT)}
            className="btn-ghost !py-2 !text-xs text-emerald-400"
          >
            <Sparkles className="h-3.5 w-3.5" />
            تست سریع با بسته نمونه
          </button>
          <button
            onClick={() => setRulesOpen((v) => !v)}
            className={`btn-ghost !py-2 !text-xs ${rulesOpen ? 'border-indigo-400 text-indigo-400' : ''}`}
          >
            <Wand2 className="h-3.5 w-3.5 text-indigo-400" />
            قوانین آفلاین ({fmtDigits(autoRules.length, settings.persian_digits)})
          </button>
        </div>
      </div>

      {/* Collapsible v4.1.0 Deterministic Auto-Rules Drawer (100% Offline, Zero AI) */}
      {rulesOpen && (
        <div className="surface-card animate-in p-4 space-y-3">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-xs font-black">قوانین هوشمند یادگیری‌شده (آفلاین و ۱۰۰٪ دقیق بدون AI)</h3>
              <p className="text-[11px] text-[var(--text-muted)]">
                هر کلمه یا نام فروشگاهی تعریف کنید، در تمام پیامک‌ها، فایل‌های اکسل و ورودی‌های بعدی به‌صورت قطعی دسته‌بندی می‌شود.
              </p>
            </div>
            <button onClick={() => setRulesOpen(false)} className="text-[var(--text-muted)] cursor-pointer">
              <X className="h-4 w-4" />
            </button>
          </div>

          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!rulePattern.trim()) return;
              try {
                await api.upsertAutoRule({
                  pattern: rulePattern.trim(),
                  category_id: ruleCatId || undefined,
                  account_id: ruleAccId || undefined,
                  clean_title: ruleTitle.trim() || undefined,
                });
                setRulePattern('');
                setRuleTitle('');
                await loadRules();
                pushToast('قانون آفلاین ذخیره شد', 'در تحلیل‌های بعدی اعمال می‌شود', 'success');
              } catch (err) {
                pushToast('خطا', err instanceof Error ? err.message : 'ثبت ناموفق', 'error');
              }
            }}
            className="grid grid-cols-1 gap-2 sm:grid-cols-5"
          >
            <input
              required
              value={rulePattern}
              onChange={(e) => setRulePattern(e.target.value)}
              placeholder="الگوی متن (مثلاً اسنپ‌فود) *"
              className="input-field !py-1.5 !text-xs"
            />
            <input
              value={ruleTitle}
              onChange={(e) => setRuleTitle(e.target.value)}
              placeholder="عنوان تمیز (اختیاری)"
              className="input-field !py-1.5 !text-xs"
            />
            <select
              value={ruleCatId}
              onChange={(e) => setRuleCatId(e.target.value)}
              className="input-field !py-1.5 !text-xs"
            >
              <option value="">دسته‌بندی (اختیاری)</option>
              {categories.map((c) => (
                <option key={c.id} value={c.id}>{c.name}</option>
              ))}
            </select>
            <select
              value={ruleAccId}
              onChange={(e) => setRuleAccId(e.target.value)}
              className="input-field !py-1.5 !text-xs"
            >
              <option value="">حساب پیش‌فرض (اختیاری)</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>{a.name}</option>
              ))}
            </select>
            <button type="submit" className="btn-primary justify-center !py-1.5 !text-xs">
              <Plus className="h-3.5 w-3.5" />
              افزودن قانون
            </button>
          </form>

          {autoRules.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {autoRules.map((r) => (
                <div
                  key={r.id}
                  className="surface-inset flex items-center gap-2 rounded-xl px-3 py-1.5 text-[11px]"
                >
                  <span className="font-bold text-indigo-300">«{r.pattern}»</span>
                  {r.clean_title && <span>← {r.clean_title}</span>}
                  {r.category_name && <span className="text-emerald-400">({r.category_name})</span>}
                  <span className="tnum text-[10px] text-[var(--text-muted)]">
                    [{fmtDigits(r.hit_count, settings.persian_digits)}]
                  </span>
                  <button
                    type="button"
                    onClick={async () => {
                      await api.deleteAutoRule(r.id);
                      await loadRules();
                    }}
                    className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* 2. Universal Multi-Photo & Multi-File Dropzone */}
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setDragOver(true);
        }}
        onDragLeave={() => setDragOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragOver(false);
          if (e.dataTransfer.files.length > 0) handleFiles(e.dataTransfer.files);
        }}
        className={`rounded-2xl border-2 border-dashed p-6 transition-all ${
          dragOver
            ? 'border-indigo-400 bg-indigo-500/12 scale-[1.005]'
            : 'border-[var(--border-strong)] bg-[var(--bg-surface)] hover:border-indigo-500/45'
        }`}
      >
        <input
          ref={fileInputRef}
          type="file"
          multiple
          accept="image/*,.xlsx,.csv,.tsv,.txt,.xml,.json,.html,.htm,.zip"
          className="hidden"
          onChange={(e) => {
            if (e.target.files && e.target.files.length > 0) {
              handleFiles(e.target.files);
            }
            e.target.value = '';
          }}
        />

        <div className="flex flex-col items-center justify-between gap-4 lg:flex-row">
          <div className="flex items-center gap-4">
            <div className="ai-gradient flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl text-white shadow-lg shadow-indigo-500/30">
              <Upload className="h-6 w-6" />
            </div>
            <div>
              <h2 className="text-sm font-black">
                ده‌ها عکس پیامک و رسید، فایل اکسل (`.xlsx`)، گردش حساب (`.csv`)، بکاپ پیامک (`.xml`) یا فایل `.zip` را اینجا رها کنید!
              </h2>
              <p className="mt-1 text-xs text-[var(--text-secondary)]">
                حتی اگر ۱۰۰ عکس اسکرین‌شات پیامک بریزید، با صف موازی سریع پردازش و تبدیل به ردیف‌های مرتب و آماده بررسی می‌شوند — هم با هوش مصنوعی و هم کاملاً دستی.
              </p>
              <div className="mt-2.5 flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => setImageMode('ai_vision')}
                  className={`flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-bold transition cursor-pointer ${
                    imageMode === 'ai_vision'
                      ? 'bg-indigo-500 text-white'
                      : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'
                  }`}
                >
                  <Sparkles className="h-3 w-3" />
                  خواندن خودکار عکس‌ها با AI Vision
                </button>
                <button
                  type="button"
                  onClick={() => setImageMode('manual')}
                  className={`flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-bold transition cursor-pointer ${
                    imageMode === 'manual'
                      ? 'bg-emerald-500 text-white'
                      : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'
                  }`}
                >
                  <Hand className="h-3 w-3" />
                  چیدمان دستی سریع عکس‌ها (بدون مصرف AI)
                </button>
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2 shrink-0">
            <button onClick={() => fileInputRef.current?.click()} className="btn-primary !text-xs">
              <ImageIcon className="h-4 w-4" />
              انتخاب عکس‌ها / فایل‌ها
            </button>
            <button onClick={() => setPasteOpen((v) => !v)} className="btn-ghost !text-xs">
              <ClipboardPaste className="h-4 w-4 text-emerald-400" />
              Paste متن / پیامک
            </button>
          </div>
        </div>

        {/* Optional Paste Box */}
        {pasteOpen && (
          <div className="mt-4 space-y-2 border-t border-[var(--border-subtle)] pt-4">
            <textarea
              value={pasteText}
              onChange={(e) => setPasteText(e.target.value)}
              rows={4}
              placeholder="متن ۱ تا ۱۰۰ پیامک واریز و برداشت بانکی یا ردیف‌های کپی‌شده از اکسل را اینجا Paste کنید..."
              className="input-field text-xs leading-6"
            />
            <div className="flex justify-end gap-2">
              <button onClick={() => setPasteOpen(false)} className="btn-ghost !py-1.5 !text-xs">بستن</button>
              <button onClick={() => handlePasteSubmit()} disabled={!pasteText.trim()} className="btn-primary !py-1.5 !text-xs">
                <FileSpreadsheet className="h-3.5 w-3.5" />
                استخراج و افزودن به میز مرتب‌سازی
              </button>
            </div>
          </div>
        )}

        {/* Concurrent Image Queue Progress Bar */}
        {queueProgress.active && (
          <div className="mt-4 rounded-xl border border-indigo-500/35 bg-indigo-500/10 p-3.5 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <div className="flex items-center gap-2 font-bold text-indigo-300">
                <Loader2 className="h-4 w-4 animate-spin" />
                <span>
                  در حال پردازش موازی عکس {fmtDigits(queueProgress.done, settings.persian_digits)} از{' '}
                  {fmtDigits(queueProgress.total, settings.persian_digits)} ({queueProgress.currentFile}) —{' '}
                  {fmtDigits(queueProgress.extracted, settings.persian_digits)} تراکنش استخراج شده
                </span>
              </div>
              <button
                onClick={() => {
                  cancelQueueRef.current = true;
                }}
                className="rounded-lg bg-rose-500/20 px-2.5 py-1 text-[11px] font-bold text-rose-300 hover:bg-rose-500/30 cursor-pointer"
              >
                توقف صف
              </button>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-black/30">
              <div
                className="ai-gradient h-full transition-all duration-300"
                style={{ width: `${Math.round((queueProgress.done / Math.max(1, queueProgress.total)) * 100)}%` }}
              />
            </div>
          </div>
        )}
      </div>

      {/* 3. Interactive Triage Workbench (AI Auto-Organize + Manual Bulk Controls) */}
      <div className="surface-card p-4 space-y-4">
        {/* Top Magic AI & Filter Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
            {[
              { id: 'all' as const, label: 'همه', count: items.length },
              { id: 'staged' as const, label: 'آماده ثبت', count: stagedItems.length },
              { id: 'expense' as const, label: 'هزینه‌ها', count: items.filter((i) => i.kind === 'expense').length },
              { id: 'income' as const, label: 'درآمدها', count: items.filter((i) => i.kind === 'income').length },
              { id: 'uncategorized' as const, label: 'بدون دسته', count: stagedItems.filter((i) => !i.category_id).length },
              { id: 'duplicates' as const, label: 'تکراری احتمالی', count: duplicateCount },
              { id: 'committed' as const, label: 'ثبت‌شده', count: items.filter((i) => i.status === 'committed').length },
            ].map((t) => (
              <button
                key={t.id}
                onClick={() => setFilter(t.id)}
                className={`flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[11px] font-semibold transition cursor-pointer ${
                  filter === t.id
                    ? 'bg-indigo-500 text-white'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                <span>{t.label}</span>
                {t.count > 0 && (
                  <span className="tnum rounded-full bg-black/20 px-1.5 text-[10px]">
                    {fmtDigits(t.count, settings.persian_digits)}
                  </span>
                )}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="relative">
              <Search className="pointer-events-none absolute top-1/2 right-3 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="جستجو در ردیف‌ها..."
                className="input-field !w-44 !py-1.5 !pr-8 !text-xs"
              />
            </div>

            <button
              onClick={handleAiOrganize}
              disabled={organizing || stagedItems.length === 0}
              className="ai-gradient flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-bold text-white shadow-md shadow-indigo-500/30 hover:brightness-110 transition cursor-pointer disabled:opacity-45"
            >
              {organizing ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Wand2 className="h-3.5 w-3.5" />}
              {organizing ? 'در حال مرتب‌سازی...' : 'مرتب‌سازی هوشمند با AI'}
            </button>

            <button onClick={handleAddManualRow} className="btn-ghost !py-2 !text-xs">
              <Plus className="h-3.5 w-3.5" />
              ردیف دستی
            </button>
          </div>
        </div>

        {/* Manual Bulk Edit Bar (for fast triage of 100 items!) */}
        {stagedItems.length > 0 && (
          <div className="flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/70 px-3.5 py-2.5 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              <span className="tnum font-bold text-indigo-400">
                {fmtDigits(selectedStaged.length, settings.persian_digits)} ردیف انتخاب‌شده:
              </span>
              <button
                onClick={async () => {
                  if (!activeBatchId) return;
                  const nonDupIds = stagedItems.filter((i) => !i.is_duplicate).map((i) => i.id);
                  const dupIds = stagedItems.filter((i) => i.is_duplicate).map((i) => i.id);
                  if (nonDupIds.length > 0) await api.bulkEditImportItems(activeBatchId, { item_ids: nonDupIds, is_selected: true });
                  if (dupIds.length > 0) await api.bulkEditImportItems(activeBatchId, { item_ids: dupIds, is_selected: false });
                  await loadItems(activeBatchId);
                }}
                className="rounded-lg bg-[var(--bg-surface)] px-2.5 py-1 text-[11px] font-semibold hover:text-indigo-400 cursor-pointer"
              >
                انتخاب غیرتکراری‌ها
              </button>
              <button
                onClick={() => runBulkEdit({ divide_amount_by_10: true }, 'مبالغ انتخاب‌شده از ریال به تومان (÷۱۰) تبدیل شدند')}
                disabled={selectedStaged.length === 0}
                title="اگر فایل بانکی به ریال بوده با یک کلیک تقسیم بر ۱۰ کنید"
                className="rounded-lg bg-amber-500/15 px-2.5 py-1 text-[11px] font-bold text-amber-400 hover:bg-amber-500/25 disabled:opacity-40 cursor-pointer"
              >
                ÷۱۰ (ریال←تومان)
              </button>
              <button
                onClick={() => runBulkEdit({ multiply_amount_by_10: true }, 'مبالغ انتخاب‌شده ×۱۰ شدند')}
                disabled={selectedStaged.length === 0}
                className="rounded-lg bg-[var(--bg-surface)] px-2 py-1 text-[11px] font-semibold hover:text-indigo-400 disabled:opacity-40 cursor-pointer"
              >
                ×۱۰
              </button>
            </div>

            {selectedStaged.length > 0 && (
              <div className="flex flex-wrap items-center gap-2">
                <select
                  value={bulkKind}
                  onChange={(e) => {
                    const v = e.target.value;
                    setBulkKind('');
                    if (v) runBulkEdit({ kind: v }, 'نوع ردیف‌های انتخاب‌شده تغییر کرد');
                  }}
                  className="input-field !w-auto !py-1 !text-[11px]"
                >
                  <option value="">تغییر گروهی نوع...</option>
                  <option value="expense">همه: هزینه</option>
                  <option value="income">همه: درآمد</option>
                  <option value="transfer">همه: انتقال</option>
                </select>

                <select
                  value={bulkAccountId}
                  onChange={(e) => {
                    const v = e.target.value;
                    setBulkAccountId('');
                    if (v) runBulkEdit({ account_id: v }, 'حساب ردیف‌های انتخاب‌شده تنظیم شد');
                  }}
                  className="input-field !w-auto !py-1 !text-[11px]"
                >
                  <option value="">تغییر گروهی حساب...</option>
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.name}</option>
                  ))}
                </select>

                <select
                  value={bulkCategoryId}
                  onChange={(e) => {
                    const v = e.target.value;
                    setBulkCategoryId('');
                    if (v) runBulkEdit({ category_id: v }, 'دسته‌بندی ردیف‌های انتخاب‌شده اعمال شد');
                  }}
                  className="input-field !w-auto !py-1 !text-[11px]"
                >
                  <option value="">تغییر گروهی دسته‌بندی...</option>
                  {categories.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.kind === 'income' ? '↑ ' : '↓ '}
                      {c.name}
                    </option>
                  ))}
                </select>
              </div>
            )}
          </div>
        )}

        {/* Editable Triage Rows */}
        {filteredItems.length === 0 ? (
          <div className="py-14 text-center space-y-2 text-xs text-[var(--text-muted)]">
            <FolderInput className="mx-auto h-10 w-10 opacity-40" />
            <div className="text-sm font-bold text-[var(--text-secondary)]">میز مرتب‌سازی خالی است</div>
            <p>عکس‌های رسید/پیامک یا فایل اکسل/CSV خود را بالا رها کنید، یا روی «تست سریع با بسته نمونه» کلیک کنید!</p>
          </div>
        ) : (
          <div className="space-y-2.5">
            {filteredItems.map((it) => {
              const isDone = it.status === 'committed';
              const matchingCats = categories.filter((c) => it.kind === 'transfer' || c.kind === it.kind);
              return (
                <div
                  key={it.id}
                  className={`rounded-2xl border p-3.5 transition ${
                    isDone
                      ? 'border-emerald-500/25 bg-emerald-500/[0.04] opacity-75'
                      : it.is_duplicate
                        ? 'border-amber-500/35 bg-amber-500/[0.05]'
                        : it.is_selected
                          ? 'border-[var(--border-strong)] bg-[var(--bg-surface-2)]/55'
                          : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/25 opacity-65'
                  }`}
                >
                  <div className="flex flex-wrap items-center gap-3">
                    {/* Checkbox */}
                    {isDone ? (
                      <CheckCircle2 className="h-5 w-5 shrink-0 text-emerald-400" />
                    ) : (
                      <input
                        type="checkbox"
                        checked={it.is_selected}
                        onChange={(e) => patchItem(it.id, { is_selected: e.target.checked })}
                        className="h-4 w-4 shrink-0 accent-indigo-500 cursor-pointer"
                      />
                    )}

                    {/* Optional Zoomable Receipt Thumbnail */}
                    {it.source_preview && (
                      <button
                        type="button"
                        onClick={() => setZoomImage({ url: it.source_preview!, title: it.source_file || it.title })}
                        className="group relative h-12 w-12 shrink-0 overflow-hidden rounded-xl border border-[var(--border-strong)] cursor-pointer"
                        title="کلیک برای بزرگ‌نمایی عکس اصلی"
                      >
                        <img src={it.source_preview} alt="" className="h-full w-full object-cover" />
                        <div className="absolute inset-0 flex items-center justify-center bg-black/50 opacity-0 group-hover:opacity-100 transition">
                          <ZoomIn className="h-4 w-4 text-white" />
                        </div>
                      </button>
                    )}

                    {/* Kind Toggle Pill */}
                    <button
                      type="button"
                      disabled={isDone}
                      onClick={() => {
                        const next = it.kind === 'expense' ? 'income' : it.kind === 'income' ? 'transfer' : 'expense';
                        const firstCat = categories.find((c) => c.kind === next)?.id;
                        patchItem(it.id, { kind: next, category_id: next === 'transfer' ? undefined : firstCat });
                      }}
                      title="کلیک برای تغییر نوع (هزینه / درآمد / انتقال)"
                      className={`flex shrink-0 items-center gap-1 rounded-xl px-2.5 py-1.5 text-[11px] font-bold transition cursor-pointer ${
                        it.kind === 'income'
                          ? 'bg-emerald-500/15 text-emerald-400'
                          : it.kind === 'transfer'
                            ? 'bg-indigo-500/15 text-indigo-400'
                            : 'bg-rose-500/15 text-rose-400'
                      }`}
                    >
                      {it.kind === 'income' ? (
                        <ArrowDownLeft className="h-3.5 w-3.5" />
                      ) : it.kind === 'transfer' ? (
                        <ArrowLeftRight className="h-3.5 w-3.5" />
                      ) : (
                        <ArrowUpRight className="h-3.5 w-3.5" />
                      )}
                      {it.kind === 'income' ? 'درآمد' : it.kind === 'transfer' ? 'انتقال' : 'هزینه'}
                    </button>

                    {/* Editable Title */}
                    <input
                      disabled={isDone}
                      defaultValue={it.title}
                      onBlur={(e) => {
                        if (e.target.value.trim() && e.target.value.trim() !== it.title) {
                          patchItem(it.id, { title: e.target.value.trim() });
                        }
                      }}
                      className="input-field !py-1.5 !text-xs font-semibold min-w-[170px] flex-1"
                    />

                    {/* Editable Amount */}
                    <div className="flex items-center gap-1">
                      <input
                        disabled={isDone}
                        defaultValue={String(it.amount)}
                        key={`${it.id}_${it.amount}`}
                        onBlur={(e) => {
                          const v = Number(toLatinDigits(e.target.value).replace(/,/g, ''));
                          if (Number.isFinite(v) && v >= 0 && v !== it.amount) {
                            patchItem(it.id, { amount: v });
                          }
                        }}
                        className="input-field tnum !w-32 !py-1.5 !text-xs font-extrabold"
                        dir="ltr"
                      />
                      {it.original_unit === 'IRR' && (
                        <span className="rounded-md bg-amber-500/15 px-1.5 py-1 text-[10px] font-bold text-amber-400" title="تبدیل‌شده از ریال به تومان">
                          تومان
                        </span>
                      )}
                    </div>

                    {/* Account Selector */}
                    <select
                      disabled={isDone}
                      value={it.account_id ?? ''}
                      onChange={(e) => patchItem(it.id, { account_id: e.target.value })}
                      className="input-field !w-36 !py-1.5 !text-xs"
                    >
                      {accounts.map((a) => (
                        <option key={a.id} value={a.id}>{a.name}</option>
                      ))}
                    </select>

                    {/* Category or Destination Account */}
                    {it.kind === 'transfer' ? (
                      <select
                        disabled={isDone}
                        value={it.to_account_id ?? ''}
                        onChange={(e) => patchItem(it.id, { to_account_id: e.target.value })}
                        className="input-field !w-36 !py-1.5 !text-xs"
                      >
                        <option value="">حساب مقصد...</option>
                        {accounts
                          .filter((a) => a.id !== it.account_id)
                          .map((a) => (
                            <option key={a.id} value={a.id}>← {a.name}</option>
                          ))}
                      </select>
                    ) : (
                      <select
                        disabled={isDone}
                        value={it.category_id ?? ''}
                        onChange={(e) => patchItem(it.id, { category_id: e.target.value })}
                        className="input-field !w-36 !py-1.5 !text-xs"
                      >
                        <option value="">انتخاب دسته‌بندی...</option>
                        {matchingCats.map((c) => (
                          <option key={c.id} value={c.id}>{c.name}</option>
                        ))}
                      </select>
                    )}

                    {/* Optional Project Link (Freelance app only) */}
                    {IS_FREELANCE_APP && it.kind !== 'transfer' && projects.length > 0 && (
                      <select
                        disabled={isDone}
                        value={it.project_id ?? ''}
                        onChange={(e) => patchItem(it.id, { project_id: e.target.value || undefined })}
                        className="hidden 2xl:block input-field !w-32 !py-1.5 !text-[11px]"
                      >
                        <option value="">پروژه...</option>
                        {projects.map((p) => (
                          <option key={p.id} value={p.id}>{p.title}</option>
                        ))}
                      </select>
                    )}

                    {/* Jalali Date */}
                    <input
                      disabled={isDone}
                      defaultValue={it.jalali_date}
                      onBlur={(e) => {
                        if (e.target.value.trim() && e.target.value.trim() !== it.jalali_date) {
                          patchItem(it.id, { occurred_at: e.target.value.trim() });
                        }
                      }}
                      className="input-field tnum !w-24 !py-1.5 !text-[11px] text-center"
                      dir="ltr"
                    />

                    {/* Delete */}
                    {!isDone && (
                      <button
                        onClick={async () => {
                          await api.deleteImportItem(it.id);
                          setItems((prev) => prev.filter((x) => x.id !== it.id));
                          loadBatches().catch(() => {});
                        }}
                        className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-rose-500/15 hover:text-rose-400 cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>

                  {/* Metadata / Duplicate Warning Footer */}
                  {(it.is_duplicate || it.source_file || isDone) && (
                    <div className="mt-2 flex flex-wrap items-center gap-3 pr-7 text-[11px]">
                      {it.is_duplicate && !isDone && (
                        <span className="inline-flex items-center gap-1 rounded-md bg-amber-500/15 px-2 py-0.5 font-bold text-amber-400">
                          <AlertTriangle className="h-3 w-3" />
                          تکراری احتمالی: {it.duplicate_reason}
                        </span>
                      )}
                      {isDone && (
                        <span className="rounded-md bg-emerald-500/15 px-2 py-0.5 font-bold text-emerald-400">
                          ✓ در دفتر اصلی ثبت شد
                        </span>
                      )}
                      {it.source_file && (
                        <span className="text-[var(--text-muted)]">منبع: {it.source_file}</span>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* 4. Sticky Bottom Commit Bar (aligned inside content area — zero RTL sidebar overlap!) */}
      {stagedItems.length > 0 && (
        <div className="sticky bottom-3 z-30">
          <div className="surface-card ai-glow-border flex flex-wrap items-center justify-between gap-4 px-5 py-3.5 backdrop-blur-xl">
            <div className="flex flex-wrap items-center gap-5 text-xs">
              <div>
                <span className="text-[var(--text-muted)]">انتخاب‌شده: </span>
                <b className="tnum text-sm">{fmtDigits(selectedStaged.length, settings.persian_digits)} ردیف</b>
              </div>
              <div>
                <span className="text-[var(--text-muted)]">جمع درآمد: </span>
                <b className="tnum text-emerald-400">+{fmtMoney(selectedIncome, 'IRT', settings)}</b>
              </div>
              <div>
                <span className="text-[var(--text-muted)]">جمع هزینه: </span>
                <b className="tnum text-rose-400">-{fmtMoney(selectedExpense, 'IRT', settings)}</b>
              </div>
            </div>

            <button
              onClick={handleCommit}
              disabled={committing || selectedStaged.length === 0}
              className="btn-primary !px-6 !py-2.5 !text-xs"
            >
              {committing ? <Loader2 className="h-4 w-4 animate-spin" /> : <Check className="h-4 w-4" />}
              {committing
                ? 'در حال ثبت در دفتر...'
                : `ثبت نهایی ${fmtDigits(selectedStaged.length, settings.persian_digits)} تراکنش در هزینه و درآمد`}
            </button>
          </div>
        </div>
      )}

      {/* Lightbox Image Zoom Modal */}
      {zoomImage && (
        <div
          className="fixed inset-0 z-[70] flex items-center justify-center bg-black/80 p-6 backdrop-blur-md"
          onClick={() => setZoomImage(null)}
        >
          <div className="relative max-h-[90vh] max-w-2xl space-y-2" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between text-xs text-white">
              <span className="font-bold">{zoomImage.title}</span>
              <button onClick={() => setZoomImage(null)} className="rounded-lg bg-white/15 p-1.5 hover:bg-white/25 cursor-pointer">
                <X className="h-4 w-4" />
              </button>
            </div>
            <img src={zoomImage.url} alt={zoomImage.title} className="max-h-[82vh] rounded-2xl border border-white/15 shadow-2xl" />
          </div>
        </div>
      )}
    </div>
  );
};
