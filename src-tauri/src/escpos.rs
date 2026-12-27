use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use rusqlite::params;
use uuid::Uuid;

use crate::db::{now_iso, DbState};
use crate::errors::{AppError, AppResult};
use crate::models::{
    BusinessSettings, EscPosPayload, Invoice, PrinterProfile, UpsertPrinterProfileInput,
};

fn pad_lr(left: &str, right: &str, width: usize) -> String {
    let total = left.len() + right.len();
    if total >= width {
        let max_l = width.saturating_sub(right.len() + 1);
        let l: String = left.chars().take(max_l).collect();
        return format!("{l} {right}");
    }
    format!("{left}{}{right}", " ".repeat(width - total))
}

fn sanitize_ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{20B9}' => 'R',
            c if c.is_ascii() => c,
            _ => ' ',
        })
        .collect()
}

/// Generates raw ESC/POS byte commands for 58mm (32 cols) or 80mm (48 cols) thermal printers.
/// Zero intermediate PDF required.
pub fn build_escpos_receipt(
    invoice: &Invoice,
    settings: &BusinessSettings,
    paper_width_mm: i64,
) -> EscPosPayload {
    let cols: usize = if paper_width_mm <= 58 { 32 } else { 48 };
    let rule = format!("{}\n", "-".repeat(cols));
    let mut b: Vec<u8> = Vec::with_capacity(1024);

    // Initialize printer: ESC @
    b.extend_from_slice(&[0x1B, 0x40]);
    // Center align: ESC a 1
    b.extend_from_slice(&[0x1B, 0x61, 0x01]);
    // Bold on + double height
    b.extend_from_slice(&[0x1B, 0x45, 0x01, 0x1D, 0x21, 0x01]);
    b.extend_from_slice(format!("{}\n", sanitize_ascii(&settings.trade_name)).as_bytes());
    b.extend_from_slice(&[0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00]);
    if !settings.gstin.is_empty() {
        b.extend_from_slice(format!("GSTIN: {}\n", settings.gstin).as_bytes());
    }
    b.extend_from_slice(b"TAX INVOICE\n");

    // Left align: ESC a 0
    b.extend_from_slice(&[0x1B, 0x61, 0x00]);
    b.extend_from_slice(rule.as_bytes());
    b.extend_from_slice(format!("Inv: {}\n", invoice.invoice_number).as_bytes());
    b.extend_from_slice(
        format!(
            "Date: {}\n",
            invoice.created_at.get(0..16).unwrap_or(&invoice.created_at)
        )
        .as_bytes(),
    );
    b.extend_from_slice(format!("Cust: {}\n", sanitize_ascii(&invoice.customer_name)).as_bytes());
    b.extend_from_slice(format!("Pay: {} | POS: {}\n", invoice.payment_method, invoice.place_of_supply).as_bytes());
    b.extend_from_slice(rule.as_bytes());

    for line in &invoice.items {
        let name: String = sanitize_ascii(&line.product_name).chars().take(cols).collect();
        b.extend_from_slice(format!("{name}\n").as_bytes());
        let left = format!("{:.0}x{:.2} ({:.0}%)", line.qty, line.unit_price, line.gst_rate);
        let right = format!("{:.2}", line.line_total);
        b.extend_from_slice(format!("{}\n", pad_lr(&left, &right, cols)).as_bytes());
    }

    b.extend_from_slice(rule.as_bytes());
    b.extend_from_slice(
        format!("{}\n", pad_lr("Subtotal", &format!("{:.2}", invoice.subtotal), cols)).as_bytes(),
    );
    if invoice.discount_total > 0.0 {
        b.extend_from_slice(
            format!("{}\n", pad_lr("Discount", &format!("-{:.2}", invoice.discount_total), cols))
                .as_bytes(),
        );
    }
    if invoice.is_interstate == 1 {
        b.extend_from_slice(
            format!("{}\n", pad_lr("IGST", &format!("{:.2}", invoice.igst_total), cols)).as_bytes(),
        );
    } else {
        b.extend_from_slice(
            format!("{}\n", pad_lr("CGST", &format!("{:.2}", invoice.cgst_total), cols)).as_bytes(),
        );
        b.extend_from_slice(
            format!("{}\n", pad_lr("SGST", &format!("{:.2}", invoice.sgst_total), cols)).as_bytes(),
        );
    }

    b.extend_from_slice(&[0x1B, 0x45, 0x01]);
    b.extend_from_slice(
        format!(
            "{}\n",
            pad_lr("TOTAL (INR)", &format!("{:.2}", invoice.grand_total), cols)
        )
        .as_bytes(),
    );
    b.extend_from_slice(&[0x1B, 0x45, 0x00]);
    b.extend_from_slice(rule.as_bytes());

    b.extend_from_slice(&[0x1B, 0x61, 0x01]);
    if !settings.upi_vpa.is_empty() {
        b.extend_from_slice(format!("UPI: {}\n", settings.upi_vpa).as_bytes());
    }
    b.extend_from_slice(b"Thank you! Visit again.\n\n\n\n");
    // Partial cut: GS V 66 0
    b.extend_from_slice(&[0x1D, 0x56, 0x42, 0x00]);

    let byte_count = b.len();
    EscPosPayload {
        invoice_number: invoice.invoice_number.clone(),
        paper_width_mm: if paper_width_mm <= 58 { 58 } else { 80 },
        bytes: b,
        byte_count,
    }
}

/// Sends raw ESC/POS bytes to a networked thermal printer (e.g. `192.168.1.100:9100`)
/// with bounded retry and connect timeout.
pub fn send_raw_tcp_with_retry(address: &str, bytes: &[u8], retries: u32) -> AppResult<()> {
    let mut last_err = String::new();
    for attempt in 0..=retries {
        let addr = match address.to_socket_addrs().ok().and_then(|mut it| it.next()) {
            Some(a) => a,
            None => {
                return Err(AppError::Printer(format!(
                    "Invalid printer TCP address '{address}' (expected host:port)"
                )));
            }
        };

        match TcpStream::connect_timeout(&addr, Duration::from_secs(4)) {
            Ok(mut stream) => {
                let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                if let Err(e) = stream.write_all(bytes).and_then(|_| stream.flush()) {
                    last_err = e.to_string();
                } else {
                    return Ok(());
                }
            }
            Err(e) => last_err = e.to_string(),
        }

        if attempt < retries {
            std::thread::sleep(Duration::from_millis(250 * (attempt as u64 + 1)));
        }
    }

    Err(AppError::Printer(format!(
        "Failed to print after {} attempt(s): {last_err}",
        retries + 1
    )))
}

pub fn upsert_printer_profile(
    state: &DbState,
    input: UpsertPrinterProfileInput,
) -> AppResult<PrinterProfile> {
    if input.name.trim().is_empty() {
        return Err(AppError::Validation("Printer profile name is required".into()));
    }
    if input.paper_width_mm != 58 && input.paper_width_mm != 80 {
        return Err(AppError::Validation("Paper width must be 58 or 80 mm".into()));
    }
    if !["web_bt", "raw_tcp", "bluetooth_spp"].contains(&input.transport.as_str()) {
        return Err(AppError::Validation("Invalid printer transport".into()));
    }

    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let ts = now_iso();
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("prt-{}", Uuid::new_v4()));

    if input.is_default {
        conn.execute("UPDATE printer_profiles SET is_default = 0", [])?;
    }

    conn.execute(
        "INSERT INTO printer_profiles (
            id, name, transport, address, paper_width_mm, is_default, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
         ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            transport = excluded.transport,
            address = excluded.address,
            paper_width_mm = excluded.paper_width_mm,
            is_default = excluded.is_default,
            updated_at = excluded.updated_at",
        params![
            id,
            input.name.trim(),
            input.transport,
            input.address.trim(),
            input.paper_width_mm,
            if input.is_default { 1 } else { 0 },
            ts,
        ],
    )?;

    Ok(PrinterProfile {
        id,
        name: input.name.trim().to_string(),
        transport: input.transport,
        address: input.address.trim().to_string(),
        paper_width_mm: input.paper_width_mm,
        is_default: if input.is_default { 1 } else { 0 },
        created_at: ts.clone(),
        updated_at: ts,
    })
}

pub fn list_printer_profiles(state: &DbState) -> AppResult<Vec<PrinterProfile>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, transport, address, paper_width_mm, is_default, created_at, updated_at
         FROM printer_profiles ORDER BY is_default DESC, name ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PrinterProfile {
                id: r.get(0)?,
                name: r.get(1)?,
                transport: r.get(2)?,
                address: r.get(3)?,
                paper_width_mm: r.get(4)?,
                is_default: r.get(5)?,
                created_at: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn delete_printer_profile(state: &DbState, id: &str) -> AppResult<()> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    conn.execute("DELETE FROM printer_profiles WHERE id = ?1", params![id])?;
    Ok(())
}
