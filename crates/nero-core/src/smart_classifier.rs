use crate::engine::LedgerEngine;
use crate::error::CoreResult;
use crate::models::Category;
use crate::reconcile_algo::{damerau_levenshtein, normalize_fuzzy_text, persian_dice_similarity};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySuggestion {
    pub category_id: String,
    pub category_name: String,
    pub score_pct: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartClassifyResult {
    pub best_category_id: Option<String>,
    pub best_category_name: Option<String>,
    pub confidence: f32,
    pub tier: String, // auto_rule, fuzzy_merchant, naive_bayes, keyword_fallback
    pub reason_fa: String,
    pub suggestions: Vec<CategorySuggestion>,
}

/// Extracts word tokens, character 3-grams, and log10 amount bucket features for Multinomial Naive Bayes.
pub fn extract_nb_features(text: &str, amount_irt: Option<f64>) -> Vec<String> {
    const STOP: &[&str] = &[
        "از", "به", "در", "با", "برای", "بابت", "شرح", "تومان", "تومن", "ریال", "بانک", "کارت",
        "حساب", "خرید", "واریز", "برداشت", "پرداخت", "مبلغ", "مانده", "موجودی", "و", "یا",
    ];
    let norm = normalize_fuzzy_text(text);
    let mut feats = Vec::new();
    for tok in norm.split_whitespace() {
        let char_len = tok.chars().count();
        if char_len < 2 || STOP.contains(&tok) || tok.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        feats.push(format!("w:{}", tok));
        let chars: Vec<char> = tok.chars().collect();
        if chars.len() >= 3 {
            for win in chars.windows(3) {
                let tri: String = win.iter().collect();
                feats.push(format!("g3:{}", tri));
            }
        }
    }
    if let Some(amt) = amount_irt.filter(|a| *a >= 1_000.0) {
        let bucket = amt.log10().floor() as i32;
        feats.push(format!("amt:e{}", bucket));
    }
    feats
}

const MERCHANT_CATALOG: &[(&str, &[&str], &[&str], &str)] = &[
    // (canonical_name, aliases, category_keywords, kind)
    ("اسنپ‌فود", &["اسنپ فود", "اسنپفود", "snappfood"], &["خوراک", "غذا", "رستوران", "کافه"], "expense"),
    ("اسنپ", &["اسنپ", "snapp"], &["حمل", "تاکسی", "اسنپ", "رفت"], "expense"),
    ("تپسی", &["تپسی", "tapsi"], &["حمل", "تاکسی", "اسنپ", "رفت"], "expense"),
    ("دیجی‌کالا", &["دیجی کالا", "دیجیکالا", "digikala"], &["خرید", "تجهیزات", "سخت", "شخصی"], "expense"),
    ("باسلام", &["باسلام", "basalam"], &["خرید", "سوپرمارکت", "شخصی"], "expense"),
    ("ترب", &["ترب", "torob"], &["خرید", "تجهیزات", "شخصی"], "expense"),
    ("هایپراستار", &["هایپراستار", "hyperstar"], &["خوراک", "سوپرمارکت", "خرید", "خانه"], "expense"),
    ("افق کوروش", &["افق کوروش", "okcs"], &["خوراک", "سوپرمارکت", "خرید", "خانه"], "expense"),
    ("فروشگاه شهروند", &["شهروند", "فروشگاه رفاه", "جانبو", "هایپرمی"], &["خوراک", "سوپرمارکت", "خرید"], "expense"),
    ("کافه لمیز", &["کافه لمیز", "کافه ویونا", "کافه رئیس", "ویونا", "لمیز"], &["خوراک", "کافه", "رستوران"], "expense"),
    ("داروخانه", &["داروخانه", "بیمارستان", "کلینیک", "آزمایشگاه", "دندانپزشک"], &["درمان", "پزشکی", "سلامت", "دارو"], "expense"),
    ("ایرانسل", &["ایرانسل", "همراه اول", "رایتل", "شاتل", "آسیاتک", "پارس آنلاین"], &["اشتراک", "اینترنت", "قبض", "ارتباط"], "expense"),
    ("ابر آروان", &["ابر آروان", "آروان", "لیارا", "پارس پک", "ایران سرور", "کلودفلر", "هتزنر"], &["نرم", "سرور", "ابزار", "اشتراک", "فناوری"], "expense"),
    ("علی‌بابا", &["علی بابا", "فلایتیو", "اسنپ تریپ", "مستر بلیط"], &["سفر", "تفریح", "حمل", "رفت"], "expense"),
    ("فیلیمو", &["فیلیمو", "نماوا", "طاقچه", "فیدیبو"], &["سرگرمی", "اشتراک", "تفریح"], "expense"),
    ("جایگاه سوخت", &["پمپ بنزین", "جایگاه سوخت", "کارت سوخت"], &["حمل", "بنزین", "خودرو"], "expense"),
    ("قبض انرژی", &["قبض برق", "قبض آب", "قبض گاز", "برق منطقه", "شرکت گاز"], &["قبض", "اجاره", "خانه", "دفتر"], "expense"),
    ("تأمین اجتماعی / مالیات", &["تامین اجتماعی", "امور مالیاتی", "دارایی", "مالیات", "عوارض شهرداری"], &["مالیات", "بیمه", "حقوق", "اداری"], "expense"),
];

fn match_category_by_keywords<'a>(
    categories: &'a [Category],
    kind: &str,
    kws: &[&str],
) -> Option<&'a Category> {
    for kw in kws {
        let kn = normalize_fuzzy_text(kw);
        if let Some(cat) = categories
            .iter()
            .filter(|c| c.kind == kind)
            .find(|c| normalize_fuzzy_text(&c.name).contains(&kn))
        {
            return Some(cat);
        }
    }
    None
}

/// Fuzzy merchant catalog lookup combining exact contains, Damerau-Levenshtein (<=2), and character-bigram Dice (>=0.72).
pub fn match_fuzzy_merchant<'a>(
    text: &str,
    kind: &str,
    categories: &'a [Category],
) -> Option<(&'static str, &'a Category, f32)> {
    let norm = normalize_fuzzy_text(text);
    if norm.is_empty() {
        return None;
    }
    let words: Vec<&str> = norm.split_whitespace().collect();

    let mut best: Option<(&'static str, &'a Category, f32)> = None;

    for &(canonical, aliases, cat_kws, expected_kind) in MERCHANT_CATALOG {
        if !kind.is_empty() && kind != expected_kind {
            continue;
        }
        let mut score = 0.0_f32;
        for &alias in aliases {
            let na = normalize_fuzzy_text(alias);
            let alias_len = na.chars().count();
            if words.iter().any(|&w| w == na) || (na.contains(' ') && norm.contains(&na)) {
                score = score.max(0.96 + (alias_len.min(12) as f32) * 0.001);
                continue;
            }
            if norm.contains(&na) {
                score = score.max(0.87 + (alias_len.min(12) as f32) * 0.001);
            }
            for &w in &words {
                let wl = w.chars().count();
                if wl >= 3 && alias_len >= 4 {
                    let dist = damerau_levenshtein(w, &na);
                    let max_edit = if alias_len >= 7 { 2 } else { 1 };
                    if dist <= max_edit {
                        score = score.max(0.94 - (dist as f32) * 0.02 + (alias_len.min(12) as f32) * 0.001);
                    } else {
                        let dice = persian_dice_similarity(w, &na) as f32;
                        if dice >= 0.72 {
                            score = score.max(0.85 + (dice - 0.72) * 0.3);
                        }
                    }
                }
            }
            // Multi-word alias window check
            if na.contains(' ') && words.len() >= 2 {
                for pair in words.windows(2) {
                    let joined = format!("{} {}", pair[0], pair[1]);
                    let dice = persian_dice_similarity(&joined, &na) as f32;
                    if dice >= 0.76 {
                        score = score.max(0.89);
                    }
                }
            }
        }

        if score >= 0.84 {
            if let Some(cat) = match_category_by_keywords(categories, expected_kind, cat_kws) {
                if best.map(|b| score > b.2).unwrap_or(true) {
                    best = Some((canonical, cat, score));
                }
            }
        }
    }

    best
}

impl LedgerEngine {
    /// Deterministic 4-Tier Adaptive Classifier (zero neural network weights, zero hallucination):
    /// 1. Persistent `auto_rules` (exact/starts_with/contains) -> 0.99
    /// 2. Fuzzy Iranian Merchant Catalog (Damerau-Levenshtein <=2 + Dice) -> 0.85..0.95
    /// 3. Live Laplace-Smoothed Multinomial Naive Bayes trained in <1ms over user's SQLite history
    /// 4. Semantic Persian Category Keyword Fallback
    pub fn classify_transaction_smart(
        &self,
        text: &str,
        kind: &str,
        amount_irt: Option<f64>,
    ) -> CoreResult<SmartClassifyResult> {
        let categories = self.list_categories(Some(kind))?;
        let cat_map: HashMap<String, String> = categories
            .iter()
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();

        // Tier 1: Auto-Rules
        if let Ok(rules) = self.list_auto_rules() {
            if let Some(rule) = Self::match_auto_rule(text, &rules) {
                if let Some(ref cid) = rule.category_id {
                    if let Some(cname) = cat_map.get(cid) {
                        return Ok(SmartClassifyResult {
                            best_category_id: Some(cid.clone()),
                            best_category_name: Some(cname.clone()),
                            confidence: 0.99,
                            tier: "auto_rule".into(),
                            reason_fa: format!("تطبیق قطعی با قانون ذخیره‌شده «{}»", rule.pattern),
                            suggestions: vec![CategorySuggestion {
                                category_id: cid.clone(),
                                category_name: cname.clone(),
                                score_pct: 99.0,
                                source: "auto_rule".into(),
                            }],
                        });
                    }
                }
            }
        }

        // Tier 2: Fuzzy Iranian Merchant Catalog
        let fuzzy_hit = match_fuzzy_merchant(text, kind, &categories);

        // Tier 3: Live Multinomial Naive Bayes on SQLite categorized transaction history
        let nb_suggestions = self.train_and_score_naive_bayes(text, kind, amount_irt, &cat_map)?;

        if let Some((merchant_name, m_cat, m_conf)) = fuzzy_hit {
            if m_conf >= 0.92 || nb_suggestions.first().map(|s| s.score_pct < 65.0).unwrap_or(true) {
                let mut sugs = vec![CategorySuggestion {
                    category_id: m_cat.id.clone(),
                    category_name: m_cat.name.clone(),
                    score_pct: (m_conf * 100.0).round() as f64,
                    source: "fuzzy_merchant".into(),
                }];
                for s in nb_suggestions {
                    if s.category_id != m_cat.id && sugs.len() < 3 {
                        sugs.push(s);
                    }
                }
                return Ok(SmartClassifyResult {
                    best_category_id: Some(m_cat.id.clone()),
                    best_category_name: Some(m_cat.name.clone()),
                    confidence: m_conf,
                    tier: "fuzzy_merchant".into(),
                    reason_fa: format!("تشخیص پذیرنده/فروشگاه «{}» با تطبیق فازی", merchant_name),
                    suggestions: sugs,
                });
            }
        }

        if let Some(top) = nb_suggestions.first() {
            if top.score_pct >= 38.0 {
                return Ok(SmartClassifyResult {
                    best_category_id: Some(top.category_id.clone()),
                    best_category_name: Some(top.category_name.clone()),
                    confidence: ((top.score_pct / 100.0) as f32).clamp(0.4, 0.96),
                    tier: "naive_bayes".into(),
                    reason_fa: format!(
                        "آموزش آماری نایو بیز روی سابقه تراکنش‌های شما (احتمال {:.0}٪)",
                        top.score_pct
                    ),
                    suggestions: nb_suggestions,
                });
            }
        }

        // Tier 4: Keyword fallback via persian_nlp
        let accs = self.list_accounts(false)?;
        let nlp = crate::persian_nlp::parse_persian_transaction(text, &accs, &categories);
        let fallback_id = nlp
            .matched_category_id
            .or_else(|| categories.first().map(|c| c.id.clone()));
        let fallback_name = fallback_id.as_ref().and_then(|id| cat_map.get(id).cloned());
        let mut sugs = Vec::new();
        if let (Some(fid), Some(fname)) = (&fallback_id, &fallback_name) {
            sugs.push(CategorySuggestion {
                category_id: fid.clone(),
                category_name: fname.clone(),
                score_pct: 60.0,
                source: "keyword_fallback".into(),
            });
        }
        Ok(SmartClassifyResult {
            best_category_id: fallback_id,
            best_category_name: fallback_name,
            confidence: 0.62,
            tier: "keyword_fallback".into(),
            reason_fa: "تطبیق با کلمات کلیدی و نام دسته‌بندی".into(),
            suggestions: sugs,
        })
    }

    fn train_and_score_naive_bayes(
        &self,
        text: &str,
        kind: &str,
        amount_irt: Option<f64>,
        cat_map: &HashMap<String, String>,
    ) -> CoreResult<Vec<CategorySuggestion>> {
        let query_feats = extract_nb_features(text, amount_irt);
        if query_feats.is_empty() || cat_map.is_empty() {
            return Ok(vec![]);
        }

        let rows: Vec<(String, String, f64)> = {
            let conn = self.lock_conn()?;
            let rates = Self::rates_map_pub(&conn)?;
            let mut stmt = conn.prepare(
                "SELECT category_id, title, amount, currency
                 FROM transactions
                 WHERE kind = ?1
                   AND category_id IS NOT NULL
                   AND COALESCE(notes, '') NOT LIKE '%__corp_internal__%'
                 ORDER BY occurred_at DESC
                 LIMIT 2000",
            )?;
            let mapped = stmt.query_map([kind], |r| {
                let cid: String = r.get(0)?;
                let title: String = r.get(1)?;
                let amt: f64 = r.get(2)?;
                let cur: String = r.get(3)?;
                Ok((cid, title, Self::to_irt_pub(amt, &cur, &rates)))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };

        if rows.len() < 3 {
            return Ok(vec![]);
        }

        let mut class_docs: HashMap<String, usize> = HashMap::new();
        let mut class_feat_counts: HashMap<String, HashMap<String, usize>> = HashMap::new();
        let mut class_total_feats: HashMap<String, usize> = HashMap::new();
        let mut vocab: HashSet<String> = HashSet::new();
        let mut total_docs = 0usize;

        for (cid, title, amt_irt) in rows {
            if !cat_map.contains_key(&cid) {
                continue;
            }
            let feats = extract_nb_features(&title, Some(amt_irt));
            if feats.is_empty() {
                continue;
            }
            total_docs += 1;
            *class_docs.entry(cid.clone()).or_insert(0) += 1;
            let fc = class_feat_counts.entry(cid.clone()).or_default();
            for f in feats {
                vocab.insert(f.clone());
                *fc.entry(f).or_insert(0) += 1;
                *class_total_feats.entry(cid.clone()).or_insert(0) += 1;
            }
        }

        if total_docs < 3 || class_docs.len() < 2 || vocab.is_empty() {
            return Ok(vec![]);
        }

        let alpha = 0.5_f64;
        let v_size = vocab.len() as f64;
        let num_classes = class_docs.len() as f64;
        let mut log_scores: Vec<(String, f64)> = Vec::with_capacity(class_docs.len());

        for (cid, &docs_c) in &class_docs {
            let prior = ((docs_c as f64 + 1.0) / (total_docs as f64 + num_classes)).ln();
            let total_fc = *class_total_feats.get(cid).unwrap_or(&0) as f64;
            let denom = total_fc + alpha * v_size;
            let counts = &class_feat_counts[cid];

            let mut ll = prior;
            let mut matched_terms = 0usize;
            for f in &query_feats {
                if vocab.contains(f) {
                    let c = *counts.get(f).unwrap_or(&0) as f64;
                    if c > 0.0 && f.starts_with("w:") {
                        matched_terms += 1;
                    }
                    ll += ((c + alpha) / denom).ln();
                }
            }
            // Extra gentle boost if exact vocabulary word occurred in this class
            if matched_terms > 0 {
                ll += (matched_terms as f64) * 0.35;
            }
            log_scores.push((cid.clone(), ll));
        }

        let max_ll = log_scores
            .iter()
            .map(|(_, s)| *s)
            .fold(f64::NEG_INFINITY, f64::max);
        let exp_sum: f64 = log_scores.iter().map(|(_, s)| (s - max_ll).exp()).sum();
        if exp_sum <= 0.0 {
            return Ok(vec![]);
        }

        let mut ranked: Vec<CategorySuggestion> = log_scores
            .into_iter()
            .filter_map(|(cid, ll)| {
                let prob = ((ll - max_ll).exp() / exp_sum) * 100.0;
                cat_map.get(&cid).map(|name| CategorySuggestion {
                    category_id: cid,
                    category_name: name.clone(),
                    score_pct: (prob * 10.0).round() / 10.0,
                    source: "naive_bayes".into(),
                })
            })
            .collect();

        ranked.sort_by(|a, b| {
            b.score_pct
                .partial_cmp(&a.score_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked.truncate(3);
        Ok(ranked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edition::AppEdition;
    use crate::models::{ActorContext, CreateTransactionInput};

    #[test]
    fn test_naive_bayes_and_fuzzy_merchant_classification() {
        let human = ActorContext::human();
        let eng = LedgerEngine::open_in_memory_for_edition(true, AppEdition::Personal).unwrap();
        let acc = eng.list_accounts(false).unwrap().into_iter().next().unwrap();
        let exp_cats = eng.list_categories(Some("expense")).unwrap();
        let food_cat = exp_cats
            .iter()
            .find(|c| c.name.contains("خوراک"))
            .unwrap_or(&exp_cats[0])
            .clone();
        let housing_cat = exp_cats
            .iter()
            .find(|c| c.name.contains("مسکن") || c.name.contains("قبض") || c.name.contains("اجاره"))
            .unwrap_or(&exp_cats[exp_cats.len() - 1])
            .clone();

        // Seed custom local history ("نانوایی سنگکی محله" & "کرایه واحد نیاوران")
        for i in 0..6 {
            eng.create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 85_000.0 + (i as f64) * 5_000.0,
                    account_id: acc.id.clone(),
                    category_id: Some(food_cat.id.clone()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: format!("نانوایی سنگکی محله نوبت {}", i + 1),
                    notes: None,
                    tags: vec![],
                    occurred_at: Some("2026-12-01".into()),
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();

            eng.create_transaction(
                CreateTransactionInput {
                    kind: "expense".into(),
                    amount: 18_000_000.0,
                    account_id: acc.id.clone(),
                    category_id: Some(housing_cat.id.clone()),
                    project_id: None,
                    client_id: None,
                    invoice_id: None,
                    debt_id: None,
                    cost_center_id: None,
                    title: format!("شارژ و کرایه ساختمان نیاوران ماه {}", i + 1),
                    notes: None,
                    tags: vec![],
                    occurred_at: Some("2026-12-01".into()),
                    idempotency_key: None,
                },
                &human,
            )
            .unwrap();
        }

        // Unseen phrase from learned Naive Bayes vocabulary
        let nb_res = eng
            .classify_transaction_smart("خرید نان سنگکی محله", "expense", Some(90_000.0))
            .unwrap();
        assert_eq!(nb_res.best_category_id.as_deref(), Some(food_cat.id.as_str()));

        // Fuzzy typo matching ("اسنپفد" -> "اسنپ‌فود" -> food_cat)
        let fuzzy_res = eng
            .classify_transaction_smart("سفارش اسنپفد شام", "expense", Some(450_000.0))
            .unwrap();
        assert_eq!(fuzzy_res.tier, "fuzzy_merchant");
        assert_eq!(fuzzy_res.best_category_id.as_deref(), Some(food_cat.id.as_str()));
    }
}
