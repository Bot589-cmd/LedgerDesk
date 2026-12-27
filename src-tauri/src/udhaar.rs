use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::db::{get_business_settings, is_valid_gstin, now_iso, queue_outbox_tx, round2, DbState};
use crate::errors::{AppError, AppResult};
use crate::models::{
    AgingBuckets, CreditLedgerEntry, Customer, RecordSettlementInput, SettlementResult,
    UpsertCustomerInput, WhatsappReminderPayload,
};

fn map_customer(r: &rusqlite::Row<'_>) -> rusqlite::Result<Customer> {
    Ok(Customer {
        id: r.get(0)?,
        name: r.get(1)?,
        phone: r.get(2)?,
        gstin: r.get(3)?,
        place_of_supply: r.get(4)?,
        credit_limit: r.get(5)?,
        outstanding_balance: r.get(6)?,
        version: r.get(7)?,
        device_id: r.get(8)?,
        deleted_at: r.get(9)?,
        created_at: r.get(10)?,
        updated_at: r.get(11)?,
        aging: None,
    })
}

const CUSTOMER_SELECT: &str = "SELECT id, name, phone, gstin, place_of_supply, credit_limit, outstanding_balance, version, device_id, deleted_at, created_at, updated_at FROM customers";

fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Validates a UPI Virtual Payment Address (`name@bank`).
pub fn is_valid_upi_vpa(vpa: &str) -> bool {
    let trimmed = vpa.trim();
    let Some((handle, provider)) = trimmed.split_once('@') else {
        return false;
    };
    if provider.contains('@') || handle.len() < 2 || provider.len() < 2 {
        return false;
    }
    handle
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        && provider.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// Builds a strictly validated NPCI `upi://pay` deep-link for INR collection.
pub fn build_upi_deep_link(
    vpa: &str,
    payee_name: &str,
    amount: f64,
    tx_ref: &str,
    note: &str,
) -> AppResult<String> {
    if !is_valid_upi_vpa(vpa) {
        return Err(AppError::Validation(format!(
            "Invalid UPI VPA '{vpa}'. Configure a valid VPA (e.g. store@upi) in Business Settings."
        )));
    }
    let clean_amt = round2(amount);
    if !clean_amt.is_finite() || clean_amt <= 0.0 {
        return Err(AppError::Validation(
            "UPI payment amount must be greater than zero".into(),
        ));
    }
    if tx_ref.trim().is_empty() {
        return Err(AppError::Validation("UPI transaction reference is required".into()));
    }
    Ok(format!(
        "upi://pay?pa={}&pn={}&am={:.2}&cu=INR&tr={}&tn={}",
        encode_uri_component(vpa.trim()),
        encode_uri_component(payee_name.trim()),
        clean_amt,
        encode_uri_component(tx_ref.trim()),
        encode_uri_component(note.trim()),
    ))
}

/// Computes FIFO-allocated aging buckets (0-14d, 15-29d, 30-59d, 60d+) from ledger entries.
pub fn compute_aging_buckets(entries: &[CreditLedgerEntry], now: DateTime<Utc>) -> AgingBuckets {
    let mut debits: Vec<(i64, f64)> = entries
        .iter()
        .filter(|e| e.entry_type == "DEBIT")
        .map(|e| {
            let age_days = DateTime::parse_from_rfc3339(&e.created_at)
                .map(|dt| (now - dt.with_timezone(&Utc)).num_days().max(0))
                .unwrap_or(0);
            (age_days, e.amount)
        })
        .collect();
    // Sort oldest debits first (largest age_days first) for deterministic FIFO credit allocation.
    debits.sort_by(|a, b| b.0.cmp(&a.0));

    let mut total_credits: f64 = entries
        .iter()
        .filter(|e| e.entry_type == "CREDIT")
        .map(|e| e.amount)
        .sum();

    let mut current_0_14 = 0.0;
    let mut days_15_29 = 0.0;
    let mut days_30_59 = 0.0;
    let mut days_60_plus = 0.0;

    for (age_days, amt) in debits {
        let settled = total_credits.min(amt);
        total_credits = round2(total_credits - settled);
        let remaining = round2(amt - settled);
        if remaining <= 0.0 {
            continue;
        }
        if age_days >= 60 {
            days_60_plus = round2(days_60_plus + remaining);
        } else if age_days >= 30 {
            days_30_59 = round2(days_30_59 + remaining);
        } else if age_days >= 15 {
            days_15_29 = round2(days_15_29 + remaining);
        } else {
            current_0_14 = round2(current_0_14 + remaining);
        }
    }

    AgingBuckets {
        current_0_14,
        days_15_29,
        days_30_59,
        days_60_plus,
    }
}

fn normalize_phone_digits(phone: &str) -> String {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 10 {
        format!("91{digits}")
    } else {
        digits
    }
}

pub fn upsert_customer(state: &DbState, input: UpsertCustomerInput) -> AppResult<Customer> {
    if input.name.trim().is_empty() || input.phone.trim().is_empty() {
        return Err(AppError::Validation(
            "Customer name and phone number are required".into(),
        ));
    }
    if input.credit_limit < 0.0 {
        return Err(AppError::Validation("Credit limit cannot be negative".into()));
    }
    let gstin = input
        .gstin
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());
    if let Some(ref g) = gstin {
        if !is_valid_gstin(g) {
            return Err(AppError::Validation(format!("Invalid customer GSTIN: {g}")));
        }
    }

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("cust-{}", Uuid::new_v4()));

    let existing_ver: Option<i64> = tx
        .query_row(
            "SELECT version FROM customers WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;

    let version = match existing_ver {
        Some(v) => {
            tx.execute(
                "UPDATE customers
                 SET name = ?1, phone = ?2, gstin = ?3, place_of_supply = ?4,
                     credit_limit = ?5, version = ?6, device_id = ?7,
                     deleted_at = NULL, updated_at = ?8
                 WHERE id = ?9",
                params![
                    input.name.trim(),
                    input.phone.trim(),
                    gstin,
                    input.place_of_supply.trim(),
                    round2(input.credit_limit),
                    v + 1,
                    state.device_id,
                    ts,
                    id,
                ],
            )?;
            v + 1
        }
        None => {
            tx.execute(
                "INSERT INTO customers (
                    id, name, phone, gstin, place_of_supply, credit_limit,
                    outstanding_balance, version, device_id, deleted_at, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 1, ?7, NULL, ?8, ?8)",
                params![
                    id,
                    input.name.trim(),
                    input.phone.trim(),
                    gstin,
                    input.place_of_supply.trim(),
                    round2(input.credit_limit),
                    state.device_id,
                    ts,
                ],
            )?;
            1
        }
    };

    let customer = tx.query_row(
        &format!("{CUSTOMER_SELECT} WHERE id = ?1"),
        params![id],
        map_customer,
    )?;

    let idem = format!("customer:{id}:v{version}:{}", state.device_id);
    queue_outbox_tx(
        &tx,
        "customer",
        &id,
        "UPSERT",
        &idem,
        &serde_json::to_string(&customer)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(customer)
}

pub fn list_customers(state: &DbState) -> AppResult<Vec<Customer>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(&format!(
        "{CUSTOMER_SELECT} WHERE deleted_at IS NULL ORDER BY outstanding_balance DESC, name ASC"
    ))?;
    let mut customers = stmt
        .query_map([], map_customer)?
        .collect::<Result<Vec<_>, _>>()?;

    let now = Utc::now();
    for cust in &mut customers {
        let entries = fetch_entries_conn(&conn, &cust.id)?;
        cust.aging = Some(compute_aging_buckets(&entries, now));
    }

    Ok(customers)
}

fn fetch_entries_conn(conn: &Connection, customer_id: &str) -> AppResult<Vec<CreditLedgerEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, customer_id, invoice_id, entry_type, amount, balance_after,
                payment_method, reference_note, device_id, created_at, updated_at
         FROM credit_ledger_entries
         WHERE customer_id = ?1
         ORDER BY created_at DESC",
    )?;
    let rows = stmt
        .query_map(params![customer_id], |r| {
            Ok(CreditLedgerEntry {
                id: r.get(0)?,
                customer_id: r.get(1)?,
                invoice_id: r.get(2)?,
                entry_type: r.get(3)?,
                amount: r.get(4)?,
                balance_after: r.get(5)?,
                payment_method: r.get(6)?,
                reference_note: r.get(7)?,
                device_id: r.get(8)?,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn list_customer_ledger(state: &DbState, customer_id: &str) -> AppResult<Vec<CreditLedgerEntry>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    fetch_entries_conn(&conn, customer_id)
}

/// Atomically debits a customer credit account inside an active invoice transaction.
pub fn debit_customer_tx(
    tx: &Connection,
    customer_id: &str,
    invoice_id: &str,
    amount: f64,
    note: &str,
    device_id: &str,
    ts: &str,
) -> AppResult<CreditLedgerEntry> {
    let customer = tx
        .query_row(
            &format!("{CUSTOMER_SELECT} WHERE id = ?1 AND deleted_at IS NULL"),
            params![customer_id],
            map_customer,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound {
            entity: "customer".into(),
            id: customer_id.into(),
        })?;

    let projected = round2(customer.outstanding_balance + amount);
    if customer.credit_limit > 0.0 && projected > customer.credit_limit {
        return Err(AppError::CreditLimitExceeded {
            customer: customer.name,
            limit: customer.credit_limit,
            projected,
        });
    }

    tx.execute(
        "UPDATE customers
         SET outstanding_balance = ?1, version = version + 1,
             device_id = ?2, updated_at = ?3
         WHERE id = ?4",
        params![projected, device_id, ts, customer_id],
    )?;

    let entry = CreditLedgerEntry {
        id: format!("led-{}", Uuid::new_v4()),
        customer_id: customer_id.to_string(),
        invoice_id: Some(invoice_id.to_string()),
        entry_type: "DEBIT".into(),
        amount: round2(amount),
        balance_after: projected,
        payment_method: Some("CREDIT".into()),
        reference_note: Some(note.to_string()),
        device_id: device_id.to_string(),
        created_at: ts.to_string(),
        updated_at: ts.to_string(),
    };

    tx.execute(
        "INSERT INTO credit_ledger_entries (
            id, customer_id, invoice_id, entry_type, amount, balance_after,
            payment_method, reference_note, device_id, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            entry.id,
            entry.customer_id,
            entry.invoice_id,
            entry.entry_type,
            entry.amount,
            entry.balance_after,
            entry.payment_method,
            entry.reference_note,
            entry.device_id,
            entry.created_at,
            entry.updated_at,
        ],
    )?;

    let updated_cust = tx.query_row(
        &format!("{CUSTOMER_SELECT} WHERE id = ?1"),
        params![customer_id],
        map_customer,
    )?;

    queue_outbox_tx(
        tx,
        "customer",
        &updated_cust.id,
        "UPSERT",
        &format!("customer:{}:v{}:{}", updated_cust.id, updated_cust.version, device_id),
        &serde_json::to_string(&updated_cust)?,
        device_id,
        ts,
    )?;
    queue_outbox_tx(
        tx,
        "credit_ledger_entry",
        &entry.id,
        "UPSERT",
        &format!("credit_ledger:{}:{}", entry.id, device_id),
        &serde_json::to_string(&entry)?,
        device_id,
        ts,
    )?;

    Ok(entry)
}

/// Atomic partial/full Udhaar settlement under `BEGIN IMMEDIATE`.
pub fn record_udhaar_settlement(
    state: &DbState,
    input: RecordSettlementInput,
) -> AppResult<SettlementResult> {
    let amount = round2(input.amount);
    if !amount.is_finite() || amount <= 0.0 {
        return Err(AppError::Validation(
            "Settlement amount must be greater than zero".into(),
        ));
    }

    let settings = get_business_settings(state)?;
    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let customer = tx
        .query_row(
            &format!("{CUSTOMER_SELECT} WHERE id = ?1 AND deleted_at IS NULL"),
            params![input.customer_id],
            map_customer,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound {
            entity: "customer".into(),
            id: input.customer_id.clone(),
        })?;

    if amount > round2(customer.outstanding_balance) {
        return Err(AppError::Validation(format!(
            "Settlement amount ₹{amount:.2} exceeds pending balance ₹{:.2}",
            customer.outstanding_balance
        )));
    }

    let new_balance = round2((customer.outstanding_balance - amount).max(0.0));
    let updated_rows = tx.execute(
        "UPDATE customers
         SET outstanding_balance = ?1, version = version + 1,
             device_id = ?2, updated_at = ?3
         WHERE id = ?4 AND outstanding_balance >= ?5",
        params![new_balance, state.device_id, ts, input.customer_id, amount - 0.001],
    )?;
    if updated_rows == 0 {
        return Err(AppError::Validation(
            "Concurrent update prevented settlement; please retry".into(),
        ));
    }

    if let Some(ref inv_id) = input.invoice_id {
        let inv_status = if new_balance <= 0.0 { "PAID" } else { "PARTIAL" };
        tx.execute(
            "UPDATE invoices SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![inv_status, ts, inv_id],
        )?;
    }

    let entry = CreditLedgerEntry {
        id: format!("led-{}", Uuid::new_v4()),
        customer_id: input.customer_id.clone(),
        invoice_id: input.invoice_id.clone(),
        entry_type: "CREDIT".into(),
        amount,
        balance_after: new_balance,
        payment_method: Some(input.payment_method.clone()),
        reference_note: input.reference_note.clone(),
        device_id: state.device_id.clone(),
        created_at: ts.clone(),
        updated_at: ts.clone(),
    };

    tx.execute(
        "INSERT INTO credit_ledger_entries (
            id, customer_id, invoice_id, entry_type, amount, balance_after,
            payment_method, reference_note, device_id, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            entry.id,
            entry.customer_id,
            entry.invoice_id,
            entry.entry_type,
            entry.amount,
            entry.balance_after,
            entry.payment_method,
            entry.reference_note,
            entry.device_id,
            entry.created_at,
            entry.updated_at,
        ],
    )?;

    let updated_customer = tx.query_row(
        &format!("{CUSTOMER_SELECT} WHERE id = ?1"),
        params![input.customer_id],
        map_customer,
    )?;

    queue_outbox_tx(
        &tx,
        "customer",
        &updated_customer.id,
        "UPSERT",
        &format!(
            "customer:{}:settle:v{}:{}",
            updated_customer.id, updated_customer.version, state.device_id
        ),
        &serde_json::to_string(&updated_customer)?,
        &state.device_id,
        &ts,
    )?;
    queue_outbox_tx(
        &tx,
        "credit_ledger_entry",
        &entry.id,
        "UPSERT",
        &format!("credit_ledger:{}:{}", entry.id, state.device_id),
        &serde_json::to_string(&entry)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;

    let receipt_message = format!(
        "Payment Received — {}\nDear {}, we received ₹{:.2} via {}.\nRemaining Udhaar balance: ₹{:.2}.\nRef: {}\nThank you!",
        settings.trade_name,
        updated_customer.name,
        amount,
        input.payment_method,
        new_balance,
        entry.id
    );
    let phone_digits = normalize_phone_digits(&updated_customer.phone);
    let whatsapp_url = format!(
        "https://wa.me/{phone_digits}?text={}",
        encode_uri_component(&receipt_message)
    );

    Ok(SettlementResult {
        entry,
        customer: updated_customer,
        receipt_message,
        whatsapp_url,
    })
}

pub fn build_whatsapp_reminder(
    state: &DbState,
    customer_id: &str,
    invoice_pdf_path: Option<String>,
) -> AppResult<WhatsappReminderPayload> {
    let settings = get_business_settings(state)?;
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;

    let customer = conn
        .query_row(
            &format!("{CUSTOMER_SELECT} WHERE id = ?1 AND deleted_at IS NULL"),
            params![customer_id],
            map_customer,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound {
            entity: "customer".into(),
            id: customer_id.into(),
        })?;

    if customer.outstanding_balance <= 0.0 {
        return Err(AppError::Validation(
            "This customer has no pending Udhaar balance".into(),
        ));
    }

    let latest_inv_num: Option<String> = conn
        .query_row(
            "SELECT invoice_number FROM invoices WHERE customer_id = ?1 AND payment_method = 'CREDIT' ORDER BY created_at DESC LIMIT 1",
            params![customer_id],
            |r| r.get(0),
        )
        .optional()?;

    let tx_ref = format!(
        "LD-{}-{}",
        &customer.id.replace("cust-", "")[..6.min(customer.id.replace("cust-", "").len())],
        chrono::Utc::now().format("%m%d%H%M")
    );

    let upi_deep_link = build_upi_deep_link(
        &settings.upi_vpa,
        &settings.upi_payee_name,
        customer.outstanding_balance,
        &tx_ref,
        &format!("Udhaar settlement {}", latest_inv_num.as_deref().unwrap_or(&customer.name)),
    )?;

    let pdf_line = invoice_pdf_path
        .as_deref()
        .map(|p| format!("\nInvoice PDF: {p}"))
        .unwrap_or_default();
    let inv_line = latest_inv_num
        .as_deref()
        .map(|n| format!(" (Latest invoice: {n})"))
        .unwrap_or_default();

    let message_text = format!(
        "Namaste {},\nThis is a friendly payment reminder from {}.\nPending Udhaar balance: ₹{:.2}{}\n\nPay directly via UPI:\n{}\nRef: {}{}\n\nThank you!",
        customer.name,
        settings.trade_name,
        customer.outstanding_balance,
        inv_line,
        upi_deep_link,
        tx_ref,
        pdf_line
    );

    let phone_digits = normalize_phone_digits(&customer.phone);
    let whatsapp_url = format!(
        "https://wa.me/{phone_digits}?text={}",
        encode_uri_component(&message_text)
    );

    Ok(WhatsappReminderPayload {
        customer_name: customer.name,
        customer_phone: customer.phone,
        pending_balance: customer.outstanding_balance,
        upi_deep_link,
        transaction_ref: tx_ref,
        invoice_pdf_path,
        message_text,
        whatsapp_url,
    })
}
