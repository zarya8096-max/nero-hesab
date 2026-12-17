use crate::edition::AppEdition;
use crate::error::CoreResult;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

pub fn default_db_path() -> PathBuf {
    AppEdition::Freelance.default_db_path()
}

pub fn default_db_path_for(edition: AppEdition) -> PathBuf {
    edition.default_db_path()
}

pub fn open_connection(path: &Path) -> CoreResult<Connection> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).ok();
        }
    }
    let conn = Connection::open(path)?;
    configure_connection(&conn)?;
    run_migrations(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> CoreResult<Connection> {
    let conn = Connection::open_in_memory()?;
    configure_connection(&conn)?;
    run_migrations(&conn)?;
    Ok(conn)
}

fn configure_connection(conn: &Connection) -> CoreResult<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        PRAGMA cache_size = -16000;
        PRAGMA temp_store = MEMORY;
        PRAGMA mmap_size = 67108864;
        ",
    )?;
    Ok(())
}

pub fn run_migrations(conn: &Connection) -> CoreResult<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS exchange_rates (
            currency TEXT PRIMARY KEY,
            rate_to_irt REAL NOT NULL,
            updated_at TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'manual'
        );

        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            account_type TEXT NOT NULL DEFAULT 'bank_card',
            currency TEXT NOT NULL DEFAULT 'IRT',
            balance REAL NOT NULL DEFAULT 0,
            bank_name TEXT,
            card_number TEXT,
            sheba TEXT,
            color TEXT NOT NULL DEFAULT 'indigo',
            icon TEXT NOT NULL DEFAULT 'credit-card',
            is_default INTEGER NOT NULL DEFAULT 0,
            is_archived INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS categories (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            icon TEXT NOT NULL DEFAULT 'tag',
            color TEXT NOT NULL DEFAULT '#6366F1',
            is_system INTEGER NOT NULL DEFAULT 0,
            sort_order INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS clients (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            company TEXT,
            email TEXT,
            phone TEXT,
            telegram TEXT,
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            client_id TEXT NOT NULL REFERENCES clients(id) ON DELETE RESTRICT,
            title TEXT NOT NULL,
            description TEXT,
            pricing_type TEXT NOT NULL DEFAULT 'fixed',
            contract_amount REAL NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'IRT',
            hourly_rate REAL,
            logged_hours REAL NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'active',
            progress INTEGER NOT NULL DEFAULT 0,
            start_date TEXT NOT NULL,
            due_date TEXT,
            tags_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS invoices (
            id TEXT PRIMARY KEY,
            invoice_number TEXT NOT NULL UNIQUE,
            client_id TEXT NOT NULL REFERENCES clients(id) ON DELETE RESTRICT,
            project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
            title TEXT NOT NULL,
            currency TEXT NOT NULL DEFAULT 'IRT',
            items_json TEXT NOT NULL DEFAULT '[]',
            subtotal REAL NOT NULL DEFAULT 0,
            discount REAL NOT NULL DEFAULT 0,
            tax_percent REAL NOT NULL DEFAULT 0,
            tax_amount REAL NOT NULL DEFAULT 0,
            total REAL NOT NULL DEFAULT 0,
            paid_amount REAL NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'sent',
            issue_date TEXT NOT NULL,
            due_date TEXT NOT NULL,
            notes TEXT,
            payment_info TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS debts (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            person_name TEXT NOT NULL,
            title TEXT NOT NULL,
            total_amount REAL NOT NULL,
            paid_amount REAL NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'IRT',
            due_date TEXT,
            status TEXT NOT NULL DEFAULT 'open',
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS transactions (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            amount REAL NOT NULL,
            currency TEXT NOT NULL DEFAULT 'IRT',
            account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
            to_account_id TEXT REFERENCES accounts(id) ON DELETE RESTRICT,
            to_amount REAL,
            exchange_rate REAL NOT NULL DEFAULT 1,
            category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
            project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
            client_id TEXT REFERENCES clients(id) ON DELETE SET NULL,
            invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
            debt_id TEXT REFERENCES debts(id) ON DELETE SET NULL,
            title TEXT NOT NULL,
            notes TEXT,
            tags_json TEXT NOT NULL DEFAULT '[]',
            occurred_at TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'human_ui',
            actor_name TEXT NOT NULL DEFAULT 'کاربر',
            idempotency_key TEXT UNIQUE,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_tx_occurred ON transactions(occurred_at DESC);
        CREATE INDEX IF NOT EXISTS idx_tx_account ON transactions(account_id);
        CREATE INDEX IF NOT EXISTS idx_tx_category ON transactions(category_id);
        CREATE INDEX IF NOT EXISTS idx_tx_project ON transactions(project_id);

        CREATE TABLE IF NOT EXISTS budgets (
            id TEXT PRIMARY KEY,
            category_id TEXT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
            jalali_month TEXT NOT NULL,
            limit_amount REAL NOT NULL,
            currency TEXT NOT NULL DEFAULT 'IRT',
            UNIQUE(category_id, jalali_month)
        );

        CREATE TABLE IF NOT EXISTS savings_goals (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            target_amount REAL NOT NULL,
            current_amount REAL NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'IRT',
            target_date TEXT,
            color TEXT NOT NULL DEFAULT '#10B981',
            icon TEXT NOT NULL DEFAULT 'target',
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS recurring_bills (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'expense',
            amount REAL NOT NULL,
            currency TEXT NOT NULL DEFAULT 'IRT',
            account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
            category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
            frequency TEXT NOT NULL DEFAULT 'monthly',
            day_of_month INTEGER NOT NULL DEFAULT 1,
            next_due_date TEXT NOT NULL,
            is_active INTEGER NOT NULL DEFAULT 1,
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS agent_keys (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            key_hash TEXT NOT NULL UNIQUE,
            key_prefix TEXT NOT NULL,
            policy TEXT NOT NULL DEFAULT 'propose_only',
            auto_limit_irt REAL NOT NULL DEFAULT 2000000,
            is_active INTEGER NOT NULL DEFAULT 1,
            last_used_at TEXT,
            request_count INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS agent_proposals (
            id TEXT PRIMARY KEY,
            agent_key_id TEXT,
            agent_name TEXT NOT NULL,
            source TEXT NOT NULL,
            action_type TEXT NOT NULL,
            summary_fa TEXT NOT NULL,
            reason TEXT,
            payload_json TEXT NOT NULL,
            estimated_amount_irt REAL NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'pending',
            executed_result_json TEXT,
            reviewed_at TEXT,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_proposals_status ON agent_proposals(status, created_at DESC);

        CREATE TABLE IF NOT EXISTS webhooks (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            events_json TEXT NOT NULL DEFAULT '[]',
            secret TEXT,
            is_active INTEGER NOT NULL DEFAULT 1,
            last_status TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS audit_logs (
            id TEXT PRIMARY KEY,
            actor_type TEXT NOT NULL,
            actor_name TEXT NOT NULL,
            action TEXT NOT NULL,
            entity_type TEXT NOT NULL,
            entity_id TEXT,
            summary TEXT NOT NULL,
            details_json TEXT,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_logs(created_at DESC);

        CREATE TABLE IF NOT EXISTS ai_providers (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            provider_type TEXT NOT NULL,
            base_url TEXT NOT NULL,
            api_key TEXT,
            model TEXT NOT NULL,
            is_default INTEGER NOT NULL DEFAULT 0,
            temperature REAL NOT NULL DEFAULT 0.2,
            max_tokens INTEGER NOT NULL DEFAULT 2048,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS ai_threads (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            provider_id TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS ai_messages (
            id TEXT PRIMARY KEY,
            thread_id TEXT NOT NULL REFERENCES ai_threads(id) ON DELETE CASCADE,
            role TEXT NOT NULL,
            content TEXT NOT NULL,
            model TEXT,
            provider_name TEXT,
            used_fallback INTEGER NOT NULL DEFAULT 0,
            tool_traces_json TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS import_batches (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            source_type TEXT NOT NULL DEFAULT 'mixed',
            status TEXT NOT NULL DEFAULT 'staging',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS import_items (
            id TEXT PRIMARY KEY,
            batch_id TEXT NOT NULL REFERENCES import_batches(id) ON DELETE CASCADE,
            kind TEXT NOT NULL DEFAULT 'expense',
            amount REAL NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'IRT',
            original_unit TEXT NOT NULL DEFAULT 'IRT',
            account_id TEXT,
            to_account_id TEXT,
            category_id TEXT,
            project_id TEXT,
            title TEXT NOT NULL,
            notes TEXT,
            occurred_at TEXT NOT NULL,
            source_file TEXT,
            source_preview TEXT,
            raw_excerpt TEXT,
            confidence REAL NOT NULL DEFAULT 0.8,
            is_duplicate INTEGER NOT NULL DEFAULT 0,
            duplicate_reason TEXT,
            is_selected INTEGER NOT NULL DEFAULT 1,
            status TEXT NOT NULL DEFAULT 'staged',
            committed_tx_id TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS cheques (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL DEFAULT 'payable',
            sayad_id TEXT,
            bank_name TEXT NOT NULL DEFAULT '',
            party_name TEXT NOT NULL,
            amount REAL NOT NULL,
            currency TEXT NOT NULL DEFAULT 'IRT',
            due_date TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
            notes TEXT,
            cleared_tx_id TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS project_milestones (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            amount REAL NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'IRT',
            due_date TEXT,
            status TEXT NOT NULL DEFAULT 'pending',
            sort_order INTEGER NOT NULL DEFAULT 0,
            invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
            tx_id TEXT REFERENCES transactions(id) ON DELETE SET NULL,
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_tx_kind_occurred ON transactions(kind, occurred_at DESC);
        CREATE INDEX IF NOT EXISTS idx_tx_cat_occurred ON transactions(category_id, occurred_at DESC);
        CREATE INDEX IF NOT EXISTS idx_inv_client_status ON invoices(client_id, status);
        CREATE INDEX IF NOT EXISTS idx_ai_msg_thread ON ai_messages(thread_id, created_at ASC);
        CREATE INDEX IF NOT EXISTS idx_imp_items_batch ON import_items(batch_id, created_at ASC);
        CREATE INDEX IF NOT EXISTS idx_cheques_status_due ON cheques(status, due_date ASC);
        CREATE INDEX IF NOT EXISTS idx_milestones_project ON project_milestones(project_id, sort_order ASC);

        -- =====================================================================
        -- v2.0.0 PROFESSIONAL DOUBLE-ENTRY ACCOUNTING (CHART OF ACCOUNTS, GL, RECONCILE)
        -- =====================================================================
        CREATE TABLE IF NOT EXISTS gl_accounts (
            code TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            account_class TEXT NOT NULL, -- asset, liability, equity, revenue, cogs, expense
            normal_side TEXT NOT NULL,   -- debit, credit
            is_system INTEGER NOT NULL DEFAULT 1
        );

        CREATE TABLE IF NOT EXISTS journal_entries (
            id TEXT PRIMARY KEY,
            entry_number INTEGER NOT NULL UNIQUE,
            entry_date TEXT NOT NULL,
            description TEXT NOT NULL,
            source_type TEXT NOT NULL DEFAULT 'tx', -- tx, sale, purchase, sale_return, manual, reconcile, opening
            source_id TEXT,
            total_debit_irt REAL NOT NULL DEFAULT 0,
            total_credit_irt REAL NOT NULL DEFAULT 0,
            actor_name TEXT NOT NULL DEFAULT 'سیستم',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS journal_lines (
            id TEXT PRIMARY KEY,
            entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
            gl_code TEXT NOT NULL REFERENCES gl_accounts(code) ON DELETE RESTRICT,
            account_id TEXT,
            party_id TEXT,
            description TEXT NOT NULL DEFAULT '',
            debit_irt REAL NOT NULL DEFAULT 0,
            credit_irt REAL NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS reconciliations (
            id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
            statement_date TEXT NOT NULL,
            statement_balance REAL NOT NULL,
            book_balance REAL NOT NULL,
            difference REAL NOT NULL,
            reconciled_tx_count INTEGER NOT NULL DEFAULT 0,
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_journal_date ON journal_entries(entry_date DESC, entry_number DESC);
        CREATE INDEX IF NOT EXISTS idx_journal_source ON journal_entries(source_type, source_id);
        CREATE INDEX IF NOT EXISTS idx_jlines_entry ON journal_lines(entry_id);
        CREATE INDEX IF NOT EXISTS idx_jlines_gl ON journal_lines(gl_code);
        CREATE INDEX IF NOT EXISTS idx_reconcile_acc ON reconciliations(account_id, statement_date DESC);

        -- =====================================================================
        -- v2.0.0 NERO BUSINESS ERP (INVENTORY, STOCK CARD, PARTIES, POS & COMMERCIAL INVOICES)
        -- =====================================================================
        CREATE TABLE IF NOT EXISTS products (
            id TEXT PRIMARY KEY,
            sku TEXT NOT NULL UNIQUE,
            barcode TEXT,
            name TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'عمومی',
            unit TEXT NOT NULL DEFAULT 'عدد',
            buy_price REAL NOT NULL DEFAULT 0,
            avg_cost REAL NOT NULL DEFAULT 0,
            sell_price REAL NOT NULL DEFAULT 0,
            stock_qty REAL NOT NULL DEFAULT 0,
            min_stock_alert REAL NOT NULL DEFAULT 5,
            vat_exempt INTEGER NOT NULL DEFAULT 0,
            is_service INTEGER NOT NULL DEFAULT 0,
            is_active INTEGER NOT NULL DEFAULT 1,
            notes TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS stock_movements (
            id TEXT PRIMARY KEY,
            product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
            kind TEXT NOT NULL, -- in_purchase, out_sale, return_in, return_out, adjustment, opening
            qty_delta REAL NOT NULL,
            unit_cost REAL NOT NULL DEFAULT 0,
            balance_after REAL NOT NULL DEFAULT 0,
            ref_type TEXT,
            ref_id TEXT,
            notes TEXT,
            occurred_at TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS parties (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL DEFAULT 'customer', -- customer, supplier, both
            name TEXT NOT NULL,
            company TEXT,
            phone TEXT,
            national_id TEXT,
            economic_code TEXT,
            address TEXT,
            credit_limit_irt REAL NOT NULL DEFAULT 0,
            balance_irt REAL NOT NULL DEFAULT 0, -- >0: customer owes us (receivable), <0: we owe supplier (payable)
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS business_invoices (
            id TEXT PRIMARY KEY,
            invoice_number TEXT NOT NULL UNIQUE,
            kind TEXT NOT NULL DEFAULT 'sale', -- sale, purchase, sale_return, purchase_return
            party_id TEXT REFERENCES parties(id) ON DELETE SET NULL,
            party_name TEXT NOT NULL DEFAULT 'مشتری نقدی',
            items_json TEXT NOT NULL DEFAULT '[]',
            subtotal REAL NOT NULL DEFAULT 0,
            discount REAL NOT NULL DEFAULT 0,
            vat_percent REAL NOT NULL DEFAULT 10,
            vat_amount REAL NOT NULL DEFAULT 0,
            total REAL NOT NULL DEFAULT 0,
            paid_amount REAL NOT NULL DEFAULT 0,
            cogs_total REAL NOT NULL DEFAULT 0,
            gross_profit REAL NOT NULL DEFAULT 0,
            payment_method TEXT NOT NULL DEFAULT 'pos_card', -- pos_card, cash, transfer, credit, split
            account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
            status TEXT NOT NULL DEFAULT 'paid', -- paid, partial, unpaid, returned
            issue_date TEXT NOT NULL,
            due_date TEXT,
            notes TEXT,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_products_barcode ON products(barcode);
        CREATE INDEX IF NOT EXISTS idx_products_active ON products(is_active, stock_qty);
        CREATE INDEX IF NOT EXISTS idx_stock_prod_date ON stock_movements(product_id, occurred_at DESC);
        CREATE INDEX IF NOT EXISTS idx_parties_kind ON parties(kind, name);
        CREATE INDEX IF NOT EXISTS idx_biz_inv_kind_date ON business_invoices(kind, issue_date DESC);
        CREATE INDEX IF NOT EXISTS idx_biz_inv_party ON business_invoices(party_id);
        ",
    )?;

    // Backwards-compatible column migration for v1.x -> v2.0.0 bank reconciliation
    let has_reconciled: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(transactions)")?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        cols.iter().any(|c| c == "is_reconciled")
    };
    if !has_reconciled {
        conn.execute_batch("ALTER TABLE transactions ADD COLUMN is_reconciled INTEGER NOT NULL DEFAULT 0;")?;
    }

    Ok(())
}
