use crate::jalali::{jalali_str_to_iso, normalize_digits, today_iso};
use crate::models::{Account, Category, NewImportItemInput};
use crate::persian_nlp::parse_persian_transaction;
use crate::sms_parser::parse_iranian_bank_sms_bulk;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Cursor, Read};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileImportResult {
    pub filename: String,
    pub detected_format: String,
    pub items: Vec<NewImportItemInput>,
    pub extracted_images: Vec<ExtractedZipImage>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedZipImage {
    pub filename: String,
    pub mime_type: String,
    pub image_base64: String,
}

/// Parses ANY uploaded bank/SMS/accounting file:
/// - `.xlsx` (Excel bank statements — pure Rust ZIP + XML!)
/// - `.csv` / `.tsv` (Iranian & international bank CSVs with auto column detection & Rial->Toman ÷10)
/// - `.xml` (Android SMS Backup & Restore XML dumps)
/// - `.txt` (Plain bank SMS dumps or Persian natural-language lines)
/// - `.json` (Nero Hesab exports or generic JSON arrays)
/// - `.html` / `.htm` (Iranian internet-bank HTML statement exports)
/// - `.zip` (Archive containing multiple files AND/OR up to 100 receipt/SMS screenshots!)
pub fn parse_uploaded_file(
    filename: &str,
    bytes: &[u8],
    accounts: &[Account],
    categories: &[Category],
) -> FileImportResult {
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "xlsx" => parse_xlsx(filename, bytes, accounts, categories),
        "zip" => parse_zip_archive(filename, bytes, accounts, categories),
        "csv" | "tsv" => {
            let text = decode_text(bytes);
            let items = parse_delimited_table(&text, filename, accounts, categories);
            FileImportResult {
                filename: filename.to_string(),
                detected_format: ext.to_uppercase(),
                items,
                extracted_images: vec![],
                warnings: vec![],
            }
        }
        "xml" => {
            let text = decode_text(bytes);
            let items = parse_sms_xml(&text, filename, accounts, categories);
            FileImportResult {
                filename: filename.to_string(),
                detected_format: "SMS_XML".to_string(),
                items,
                extracted_images: vec![],
                warnings: vec![],
            }
        }
        "json" => {
            let text = decode_text(bytes);
            let items = parse_json_transactions(&text, filename, accounts, categories);
            FileImportResult {
                filename: filename.to_string(),
                detected_format: "JSON".to_string(),
                items,
                extracted_images: vec![],
                warnings: vec![],
            }
        }
        "html" | "htm" => {
            let text = decode_text(bytes);
            let rows = extract_html_table_rows(&text);
            let items = rows_to_import_items(&rows, filename, accounts, categories);
            FileImportResult {
                filename: filename.to_string(),
                detected_format: "HTML_TABLE".to_string(),
                items,
                extracted_images: vec![],
                warnings: vec![],
            }
        }
        _ => {
            let text = decode_text(bytes);
            // Try delimited table first if it clearly has tabs or multiple commas per line with headers
            let table_items = if looks_like_delimited_table(&text) {
                parse_delimited_table(&text, filename, accounts, categories)
            } else {
                vec![]
            };
            let items = if !table_items.is_empty() {
                table_items
            } else {
                parse_text_sms_or_lines(&text, filename, accounts, categories)
            };
            FileImportResult {
                filename: filename.to_string(),
                detected_format: "TEXT_SMS".to_string(),
                items,
                extracted_images: vec![],
                warnings: vec![],
            }
        }
    }
}

fn decode_text(bytes: &[u8]) -> String {
    // Strip UTF-8 BOM if present
    let slice = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };
    String::from_utf8_lossy(slice).to_string()
}

fn looks_like_delimited_table(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(5).collect();
    if lines.len() < 2 {
        return false;
    }
    let first = lines[0];
    let has_header_kw = ["تاریخ", "مبلغ", "بدهکار", "بستانکار", "شرح", "date", "amount", "debit", "credit"]
        .iter()
        .any(|k| first.to_lowercase().contains(k));
    let commas = first.matches(',').count();
    let tabs = first.matches('\t').count();
    let semis = first.matches(';').count();
    has_header_kw && (commas >= 2 || tabs >= 2 || semis >= 2)
}

pub fn parse_text_sms_or_lines(
    text: &str,
    source_file: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Vec<NewImportItemInput> {
    let sms_items = parse_iranian_bank_sms_bulk(text, accounts, categories);
    if !sms_items.is_empty() {
        return sms_items
            .into_iter()
            .map(|s| NewImportItemInput {
                kind: s.kind,
                amount: s.amount_irt,
                currency: "IRT".into(),
                original_unit: s.original_unit,
                account_id: s.matched_account_id,
                to_account_id: s.matched_to_account_id,
                category_id: s.matched_category_id,
                project_id: None,
                title: s.title,
                notes: s.bank_detected.map(|b| format!("استخراج از پیامک {}", b)),
                occurred_at: Some(s.occurred_at),
                source_file: Some(source_file.to_string()),
                source_preview: None,
                raw_excerpt: Some(s.raw_block.chars().take(240).collect()),
                confidence: s.confidence,
            })
            .collect();
    }

    // Fallback: parse each non-empty line via Persian NLP ("۲۵۰ هزار تومن کافه از بلو")
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.len() < 4 {
            continue;
        }
        let p = parse_persian_transaction(l, accounts, categories);
        if let Some(amt) = p.amount {
            if amt > 0.0 {
                out.push(NewImportItemInput {
                    kind: p.kind,
                    amount: amt,
                    currency: p.currency.clone(),
                    original_unit: p.currency,
                    account_id: p.matched_account_id,
                    to_account_id: p.matched_to_account_id,
                    category_id: p.matched_category_id,
                    project_id: None,
                    title: p.title,
                    notes: None,
                    occurred_at: Some(today_iso()),
                    source_file: Some(source_file.to_string()),
                    source_preview: None,
                    raw_excerpt: Some(l.chars().take(200).collect()),
                    confidence: p.confidence,
                });
            }
        }
    }
    out
}

fn parse_sms_xml(
    xml: &str,
    source_file: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Vec<NewImportItemInput> {
    // Extract body="..." attributes from Android SMS Backup & Restore XML (<sms ... body="..." .../>)
    let mut blocks = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find("body=\"") {
        let after = &rest[pos + 6..];
        if let Some(end) = after.find('"') {
            let raw_body = &after[..end];
            let unescaped = raw_body
                .replace("&#10;", "\n")
                .replace("&#13;", "")
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"");
            if !unescaped.trim().is_empty() {
                blocks.push(unescaped);
            }
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    if blocks.is_empty() {
        return parse_text_sms_or_lines(xml, source_file, accounts, categories);
    }
    let joined = blocks.join("\n---\n");
    parse_text_sms_or_lines(&joined, source_file, accounts, categories)
}

fn parse_json_transactions(
    text: &str,
    source_file: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Vec<NewImportItemInput> {
    let val: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    let arr = if let Some(a) = val.as_array() {
        a.clone()
    } else if let Some(a) = val.get("transactions").and_then(|v| v.as_array()) {
        a.clone()
    } else if let Some(a) = val.get("items").and_then(|v| v.as_array()) {
        a.clone()
    } else {
        return vec![];
    };

    let def_acc = accounts
        .iter()
        .find(|a| !a.is_archived && a.is_default)
        .or_else(|| accounts.first())
        .map(|a| a.id.clone());

    let mut out = Vec::new();
    for obj in arr {
        let amount = obj
            .get("amount")
            .or_else(|| obj.get("amount_irt"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if amount <= 0.0 {
            continue;
        }
        let kind = obj
            .get("kind")
            .or_else(|| obj.get("type"))
            .and_then(|v| v.as_str())
            .unwrap_or("expense")
            .to_string();
        let title = obj
            .get("title")
            .or_else(|| obj.get("description"))
            .and_then(|v| v.as_str())
            .unwrap_or("تراکنش JSON")
            .to_string();
        let cur = obj
            .get("currency")
            .and_then(|v| v.as_str())
            .unwrap_or("IRT")
            .to_string();
        let dt = obj
            .get("occurred_at")
            .or_else(|| obj.get("date"))
            .or_else(|| obj.get("jalali_date"))
            .and_then(|v| v.as_str())
            .map(resolve_any_date)
            .unwrap_or_else(today_iso);

        let nlp = parse_persian_transaction(&title, accounts, categories);
        out.push(NewImportItemInput {
            kind: if kind == "income" || kind == "transfer" { kind } else { "expense".into() },
            amount,
            currency: cur.clone(),
            original_unit: cur,
            account_id: obj
                .get("account_id")
                .and_then(|v| v.as_str())
                .filter(|id| accounts.iter().any(|a| a.id == *id))
                .map(String::from)
                .or_else(|| def_acc.clone()),
            to_account_id: None,
            category_id: obj
                .get("category_id")
                .and_then(|v| v.as_str())
                .filter(|id| categories.iter().any(|c| c.id == *id))
                .map(String::from)
                .or(nlp.matched_category_id),
            project_id: None,
            title,
            notes: obj.get("notes").and_then(|v| v.as_str()).map(String::from),
            occurred_at: Some(dt),
            source_file: Some(source_file.to_string()),
            source_preview: None,
            raw_excerpt: None,
            confidence: 0.92,
        });
    }
    out
}

fn parse_delimited_table(
    text: &str,
    source_file: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Vec<NewImportItemInput> {
    let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let delim = if first_line.matches('\t').count() >= 2 {
        '\t'
    } else if first_line.matches(';').count() >= 2 && first_line.matches(',').count() == 0 {
        ';'
    } else {
        ','
    };

    let rows: Vec<Vec<String>> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| split_csv_line(l, delim))
        .collect();

    rows_to_import_items(&rows, source_file, accounts, categories)
}

fn split_csv_line(line: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == delim && !in_quotes {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn parse_xlsx(
    filename: &str,
    bytes: &[u8],
    accounts: &[Account],
    categories: &[Category],
) -> FileImportResult {
    let mut warnings = Vec::new();
    let cursor = Cursor::new(bytes);
    let mut archive = match zip::ZipArchive::new(cursor) {
        Ok(a) => a,
        Err(e) => {
            warnings.push(format!("فایل اکسل معتبر نیست: {}", e));
            return FileImportResult {
                filename: filename.into(),
                detected_format: "XLSX".into(),
                items: vec![],
                extracted_images: vec![],
                warnings,
            };
        }
    };

    // 1. Read shared strings (`xl/sharedStrings.xml`)
    let mut shared_strings: Vec<String> = Vec::new();
    if let Ok(mut ss_file) = archive.by_name("xl/sharedStrings.xml") {
        let mut xml = String::new();
        let _ = ss_file.read_to_string(&mut xml);
        shared_strings = extract_xlsx_shared_strings(&xml);
    }

    // 2. Find first worksheet (`xl/worksheets/sheet1.xml`)
    let mut sheet_xml = String::new();
    let sheet_names = ["xl/worksheets/sheet1.xml", "xl/worksheets/Sheet1.xml"];
    for name in sheet_names {
        if let Ok(mut f) = archive.by_name(name) {
            let _ = f.read_to_string(&mut sheet_xml);
            break;
        }
    }
    if sheet_xml.is_empty() {
        for i in 0..archive.len() {
            if let Ok(mut f) = archive.by_index(i) {
                if f.name().starts_with("xl/worksheets/sheet") && f.name().ends_with(".xml") {
                    let _ = f.read_to_string(&mut sheet_xml);
                    break;
                }
            }
        }
    }

    if sheet_xml.is_empty() {
        warnings.push("هیچ شیتی در فایل اکسل یافت نشد".into());
        return FileImportResult {
            filename: filename.into(),
            detected_format: "XLSX".into(),
            items: vec![],
            extracted_images: vec![],
            warnings,
        };
    }

    let rows = extract_xlsx_rows(&sheet_xml, &shared_strings);
    let items = rows_to_import_items(&rows, filename, accounts, categories);
    FileImportResult {
        filename: filename.into(),
        detected_format: "XLSX".into(),
        items,
        extracted_images: vec![],
        warnings,
    }
}

fn extract_xlsx_shared_strings(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(si_start) = rest.find("<si") {
        let after_si = &rest[si_start..];
        let Some(si_end) = after_si.find("</si>") else {
            break;
        };
        let block = &after_si[..si_end];
        let mut cell_text = String::new();
        let mut b_rest = block;
        while let Some(t_pos) = b_rest.find("<t") {
            let after_t = &b_rest[t_pos..];
            let Some(gt) = after_t.find('>') else { break };
            let content_start = &after_t[gt + 1..];
            let Some(t_end) = content_start.find("</t>") else { break };
            cell_text.push_str(&unescape_xml(&content_start[..t_end]));
            b_rest = &content_start[t_end + 4..];
        }
        out.push(cell_text.trim().to_string());
        rest = &after_si[si_end + 5..];
    }
    out
}

fn extract_xlsx_rows(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut rest = xml;
    while let Some(r_start) = rest.find("<row") {
        let after_r = &rest[r_start..];
        let Some(r_end) = after_r.find("</row>") else { break };
        let r_block = &after_r[..r_end];
        let mut row_cells: Vec<(usize, String)> = Vec::new();

        let mut c_rest = r_block;
        while let Some(c_pos) = c_rest.find("<c ") {
            let after_c = &c_rest[c_pos..];
            let Some(tag_end) = after_c.find('>') else { break };
            let open_tag = &after_c[..tag_end];
            let self_closing = open_tag.ends_with('/');
            let col_idx = extract_attr(open_tag, "r")
                .map(|r| col_letters_to_index(&r))
                .unwrap_or(row_cells.len());
            let cell_type = extract_attr(open_tag, "t").unwrap_or_default();

            let (val, advance) = if self_closing {
                (String::new(), tag_end + 1)
            } else if let Some(c_end) = after_c.find("</c>") {
                let inner = &after_c[tag_end + 1..c_end];
                let text = if cell_type == "inlineStr" {
                    extract_tag_text(inner, "t").unwrap_or_default()
                } else if let Some(v_raw) = extract_tag_text(inner, "v") {
                    if cell_type == "s" {
                        v_raw
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .and_then(|idx| shared.get(idx).cloned())
                            .unwrap_or_default()
                    } else {
                        v_raw
                    }
                } else {
                    String::new()
                };
                (text.trim().to_string(), c_end + 4)
            } else {
                break;
            };
            row_cells.push((col_idx, val));
            c_rest = &after_c[advance..];
        }

        if !row_cells.is_empty() {
            let max_col = row_cells.iter().map(|(i, _)| *i).max().unwrap_or(0);
            let mut dense = vec![String::new(); max_col + 1];
            for (idx, val) in row_cells {
                if idx < dense.len() {
                    dense[idx] = val;
                }
            }
            if dense.iter().any(|s| !s.is_empty()) {
                rows.push(dense);
            }
        }
        rest = &after_r[r_end + 6..];
    }
    rows
}

fn col_letters_to_index(cell_ref: &str) -> usize {
    let mut idx = 0usize;
    for ch in cell_ref.chars() {
        if ch.is_ascii_alphabetic() {
            idx = idx * 26 + ((ch.to_ascii_uppercase() as u8 - b'A') as usize + 1);
        } else {
            break;
        }
    }
    idx.saturating_sub(1)
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let pos = tag.find(&needle)?;
    let after = &tag[pos + needle.len()..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let close = format!("</{}>", tag);
    let pos = xml.find(&open)?;
    let after = &xml[pos..];
    let gt = after.find('>')?;
    let content = &after[gt + 1..];
    let end = content.find(&close)?;
    Some(unescape_xml(&content[..end]))
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn extract_html_table_rows(html: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let lower = html.to_lowercase();
    let mut idx = 0;
    while let Some(tr_pos) = lower[idx..].find("<tr") {
        let abs_start = idx + tr_pos;
        let Some(tr_end_rel) = lower[abs_start..].find("</tr>") else { break };
        let row_html = &html[abs_start..abs_start + tr_end_rel];
        let row_lower = &lower[abs_start..abs_start + tr_end_rel];
        let mut cells = Vec::new();
        let mut c_idx = 0;
        while let Some(cell_pos) = row_lower[c_idx..].find("<td").or_else(|| row_lower[c_idx..].find("<th")) {
            let abs_c = c_idx + cell_pos;
            let Some(gt) = row_html[abs_c..].find('>') else { break };
            let after_gt = abs_c + gt + 1;
            let end_rel = row_lower[after_gt..]
                .find("</td>")
                .or_else(|| row_lower[after_gt..].find("</th>"))
                .unwrap_or(row_html.len() - after_gt);
            let clean = strip_html_tags(&row_html[after_gt..after_gt + end_rel]);
            cells.push(clean.trim().to_string());
            c_idx = after_gt + end_rel + 5;
            if c_idx >= row_html.len() {
                break;
            }
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        idx = abs_start + tr_end_rel + 5;
    }
    rows
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&zwnj;", " ")
}

fn parse_zip_archive(
    filename: &str,
    bytes: &[u8],
    accounts: &[Account],
    categories: &[Category],
) -> FileImportResult {
    let mut items = Vec::new();
    let mut extracted_images = Vec::new();
    let mut warnings = Vec::new();

    let cursor = Cursor::new(bytes);
    let mut archive = match zip::ZipArchive::new(cursor) {
        Ok(a) => a,
        Err(e) => {
            warnings.push(format!("خطا در باز کردن فایل ZIP: {}", e));
            return FileImportResult {
                filename: filename.into(),
                detected_format: "ZIP".into(),
                items,
                extracted_images,
                warnings,
            };
        }
    };

    for i in 0..archive.len().min(150) {
        let Ok(mut entry) = archive.by_index(i) else { continue };
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        if name.starts_with("__MACOSX/") || name.contains("/._") {
            continue;
        }
        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        let mut buf = Vec::new();
        if entry.read_to_end(&mut buf).is_err() {
            continue;
        }
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            if extracted_images.len() < 100 && buf.len() <= 8 * 1024 * 1024 {
                let mime = match ext.as_str() {
                    "png" => "image/png",
                    "webp" => "image/webp",
                    _ => "image/jpeg",
                };
                let b64 = base64::engine::general_purpose::STANDARD.encode(&buf);
                extracted_images.push(ExtractedZipImage {
                    filename: name,
                    mime_type: mime.into(),
                    image_base64: b64,
                });
            }
        } else if matches!(ext.as_str(), "csv" | "tsv" | "xlsx" | "txt" | "xml" | "json" | "html" | "htm") {
            let sub = parse_uploaded_file(&name, &buf, accounts, categories);
            items.extend(sub.items);
            warnings.extend(sub.warnings);
        }
    }

    FileImportResult {
        filename: filename.into(),
        detected_format: "ZIP".into(),
        items,
        extracted_images,
        warnings,
    }
}

/// Intelligent Iranian & International bank table mapper (auto-detects Debit/Credit/Amount/Date/Title/Rial vs Toman!)
fn rows_to_import_items(
    rows: &[Vec<String>],
    source_file: &str,
    accounts: &[Account],
    categories: &[Category],
) -> Vec<NewImportItemInput> {
    if rows.is_empty() {
        return vec![];
    }

    // Locate header row within first 8 rows (Iranian bank exports often have 2-4 metadata lines on top!)
    let mut header_idx = 0usize;
    let mut date_col: Option<usize> = None;
    let mut title_col: Option<usize> = None;
    let mut debit_col: Option<usize> = None;
    let mut credit_col: Option<usize> = None;
    let mut amount_col: Option<usize> = None;
    let mut kind_col: Option<usize> = None;
    let mut is_rial_sheet = false;

    for (r_idx, row) in rows.iter().take(10).enumerate() {
        let joined = row.join(" ").to_lowercase();
        if joined.contains("ریال") || joined.contains("irr") {
            is_rial_sheet = true;
        }
        let mut found = 0;
        let mut d_c = None;
        let mut t_c = None;
        let mut deb_c = None;
        let mut cre_c = None;
        let mut amt_c = None;
        let mut k_c = None;

        for (c_idx, cell) in row.iter().enumerate() {
            let cl = cell.trim().to_lowercase().replace('ي', "ی").replace('ك', "ک");
            if cl.contains("تاریخ") || cl == "date" || cl.contains("occurred") {
                d_c = Some(c_idx);
                found += 1;
            } else if cl.contains("شرح") || cl.contains("عنوان") || cl.contains("توضیح") || cl.contains("بابت") || cl.contains("title") || cl.contains("desc") {
                t_c = Some(c_idx);
                found += 1;
            } else if cl.contains("بدهکار") || cl.contains("برداشت") || cl.contains("خروجی") || cl == "debit" || cl.contains("withdraw") {
                deb_c = Some(c_idx);
                found += 1;
            } else if cl.contains("بستانکار") || cl.contains("واریز") || cl.contains("ورودی") || cl == "credit" || cl.contains("deposit") {
                cre_c = Some(c_idx);
                found += 1;
            } else if cl.contains("مبلغ") || cl == "amount" {
                amt_c = Some(c_idx);
                found += 1;
            } else if cl == "نوع" || cl == "kind" || cl == "type" {
                k_c = Some(c_idx);
                found += 1;
            }
        }

        if found >= 2 && (deb_c.is_some() || cre_c.is_some() || amt_c.is_some()) {
            header_idx = r_idx;
            date_col = d_c;
            title_col = t_c;
            debit_col = deb_c;
            credit_col = cre_c;
            amount_col = amt_c;
            kind_col = k_c;
            break;
        }
    }

    // Check if header explicitly mentions "تومان" -> override Rial assumption
    if let Some(hrow) = rows.get(header_idx) {
        let hj = hrow.join(" ");
        if hj.contains("تومان") || hj.contains("تومن") {
            is_rial_sheet = false;
        } else if hj.contains("ریال") || debit_col.is_some() && credit_col.is_some() && !hj.contains("تومان") && (hj.contains("بدهکار") || hj.contains("بستانکار")) {
            // Classic Iranian bank CSV/Excel with بدهکار/بستانکار columns is almost always in Rial
            is_rial_sheet = true;
        }
    }

    // Match account from filename or top metadata rows
    let meta_text = format!(
        "{} {}",
        source_file,
        rows.iter().take(header_idx + 1).map(|r| r.join(" ")).collect::<Vec<_>>().join(" ")
    );
    let meta_nlp = parse_persian_transaction(&meta_text, accounts, categories);
    let default_acc_id = meta_nlp.matched_account_id.or_else(|| {
        accounts
            .iter()
            .find(|a| !a.is_archived && a.is_default)
            .or_else(|| accounts.first())
            .map(|a| a.id.clone())
    });

    let mut items = Vec::new();
    let start_row = if debit_col.is_some() || credit_col.is_some() || amount_col.is_some() {
        header_idx + 1
    } else {
        0
    };

    for row in rows.iter().skip(start_row) {
        let mut kind = "expense".to_string();
        let mut raw_amt = 0.0_f64;

        if let (Some(dc), Some(cc)) = (debit_col, credit_col) {
            let deb = row.get(dc).map(|s| parse_money_cell(s)).unwrap_or(0.0);
            let cre = row.get(cc).map(|s| parse_money_cell(s)).unwrap_or(0.0);
            if cre > 0.0 && deb <= 0.0 {
                kind = "income".into();
                raw_amt = cre;
            } else if deb > 0.0 {
                kind = "expense".into();
                raw_amt = deb;
            }
        } else if let Some(ac) = amount_col {
            let raw_str = row.get(ac).map(String::as_str).unwrap_or("");
            let signed = parse_signed_money_cell(raw_str);
            if signed > 0.0 {
                raw_amt = signed;
                kind = "income".into();
            } else if signed < 0.0 {
                raw_amt = signed.abs();
                kind = "expense".into();
            }
            if let Some(kc) = kind_col {
                let ks = row.get(kc).map(|s| s.to_lowercase()).unwrap_or_default();
                if ks.contains("درآمد") || ks.contains("واریز") || ks.contains("income") || ks.contains("credit") {
                    kind = "income".into();
                } else if ks.contains("هزینه") || ks.contains("برداشت") || ks.contains("expense") || ks.contains("debit") {
                    kind = "expense".into();
                } else if ks.contains("انتقال") || ks.contains("transfer") {
                    kind = "transfer".into();
                }
            }
        } else {
            // Headerless row: try NLP on joined row
            let joined = row.join(" ");
            let p = parse_persian_transaction(&joined, accounts, categories);
            if let Some(a) = p.amount {
                raw_amt = a;
                kind = p.kind;
            }
        }

        if raw_amt <= 0.0 {
            continue;
        }

        let amount_irt = if is_rial_sheet {
            (raw_amt / 10.0).round()
        } else {
            raw_amt.round()
        };
        if amount_irt <= 0.0 {
            continue;
        }

        let title = title_col
            .and_then(|tc| row.get(tc))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if kind == "income" {
                    "واریز بانکی".into()
                } else {
                    "برداشت بانکی".into()
                }
            });

        let occurred_at = date_col
            .and_then(|dc| row.get(dc))
            .map(|s| resolve_any_date(s))
            .unwrap_or_else(today_iso);

        let cat_nlp = parse_persian_transaction(&format!("{} {}", if kind == "income" { "درآمد" } else { "خرید" }, title), accounts, categories);
        let category_id = cat_nlp.matched_category_id.or_else(|| {
            categories.iter().find(|c| c.kind == kind).map(|c| c.id.clone())
        });

        items.push(NewImportItemInput {
            kind,
            amount: amount_irt,
            currency: "IRT".into(),
            original_unit: if is_rial_sheet { "IRR".into() } else { "IRT".into() },
            account_id: default_acc_id.clone(),
            to_account_id: None,
            category_id,
            project_id: None,
            title: title.chars().take(100).collect(),
            notes: Some(format!("وارد شده از فایل {}", source_file)),
            occurred_at: Some(occurred_at),
            source_file: Some(source_file.to_string()),
            source_preview: None,
            raw_excerpt: Some(row.join(" | ").chars().take(220).collect()),
            confidence: 0.9,
        });
    }

    items
}

fn parse_money_cell(s: &str) -> f64 {
    let norm = normalize_digits(s)
        .replace(',', "")
        .replace('٬', "")
        .replace(' ', "")
        .replace("ریال", "")
        .replace("تومان", "")
        .replace("تومن", "");
    let digits: String = norm
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse::<f64>().unwrap_or(0.0)
}

fn parse_signed_money_cell(s: &str) -> f64 {
    let trimmed = s.trim();
    let is_neg = trimmed.starts_with('-') || trimmed.ends_with('-') || (trimmed.starts_with('(') && trimmed.ends_with(')'));
    let val = parse_money_cell(trimmed);
    if is_neg { -val } else { val }
}

fn resolve_any_date(raw: &str) -> String {
    let norm = normalize_digits(raw).trim().to_string();
    let date_token = norm.split_whitespace().next().unwrap_or(&norm);
    if date_token.contains('/') {
        let parts: Vec<&str> = date_token.split('/').collect();
        if parts.len() == 3 {
            if let Ok(y) = parts[0].parse::<i32>() {
                let full_y = if (0..=99).contains(&y) { 1400 + y } else { y };
                if (1380..=1450).contains(&full_y) {
                    if let Some(iso) = jalali_str_to_iso(&format!("{:04}/{}/{}", full_y, parts[1], parts[2])) {
                        return iso;
                    }
                }
            }
        }
    }
    if date_token.len() >= 10 && date_token.chars().nth(4) == Some('-') {
        let candidate = &date_token[..10];
        if chrono::NaiveDate::parse_from_str(candidate, "%Y-%m-%d").is_ok() {
            return candidate.to_string();
        }
    }
    today_iso()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csv_iranian_bank_statement_rial_to_toman() {
        let csv = "\u{FEFF}تاریخ,شرح,بدهکار (ریال),بستانکار (ریال),مانده\n1405/09/20,خرید قهوه کافه لمیز,3500000,0,90000000\n1405/09/21,واریز پروژه طراحی سایت,0,150000000,240000000\n";
        let res = parse_uploaded_file("mellat_statement.csv", csv.as_bytes(), &[], &[]);
        assert_eq!(res.detected_format, "CSV");
        assert_eq!(res.items.len(), 2);
        assert_eq!(res.items[0].kind, "expense");
        assert_eq!(res.items[0].amount, 350_000.0); // 3,500,000 IRR -> 350,000 IRT!
        assert_eq!(res.items[1].kind, "income");
        assert_eq!(res.items[1].amount, 15_000_000.0); // 150,000,000 IRR -> 15,000,000 IRT!
    }

    #[test]
    fn test_android_sms_xml_import() {
        let xml = r#"<smses count="1"><sms address="BluBank" body="بلوبانک&#10;خرید 420,000 تومان از رستوران شاندیز&#10;مانده: 12,000,000 تومان" /></smses>"#;
        let res = parse_uploaded_file("sms-backup.xml", xml.as_bytes(), &[], &[]);
        assert_eq!(res.detected_format, "SMS_XML");
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].amount, 420_000.0);
        assert_eq!(res.items[0].kind, "expense");
    }
}
