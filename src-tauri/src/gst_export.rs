use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::Utc;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde_json::json;
use uuid::Uuid;

use crate::db::{
    compute_gst_line, get_business_settings, get_invoice_with_items, is_valid_gstin, now_iso,
    queue_outbox_tx, round2, DbState,
};
use crate::errors::{AppError, AppResult};
use crate::models::{
    CreateGstNoteInput, GstExportResult, GstNote, GstValidationIssue, GstValidationReport,
    Gstr3bSummary, Invoice,
};

fn state_code_prefix(place_of_supply: &str) -> &str {
    place_of_supply
        .split('-')
        .next()
        .unwrap_or("")
        .trim()
}

pub fn create_gst_note(state: &DbState, input: CreateGstNoteInput) -> AppResult<GstNote> {
    let note_type = input.note_type.trim().to_uppercase();
    if note_type != "CREDIT" && note_type != "DEBIT" {
        return Err(AppError::Validation(
            "Note type must be 'CREDIT' or 'DEBIT'".into(),
        ));
    }
    if input.taxable_value <= 0.0 || input.gst_rate < 0.0 || input.gst_rate > 28.0 {
        return Err(AppError::Validation("Invalid note taxable value or GST rate".into()));
    }

    let invoice = get_invoice_with_items(state, &input.invoice_id)?;
    let (taxable, cgst, sgst, igst, total) = compute_gst_line(
        input.taxable_value,
        1.0,
        0.0,
        input.gst_rate,
        invoice.is_interstate == 1,
    );

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();
    let seq: i64 = tx.query_row("SELECT COUNT(*) FROM gst_notes", [], |r| r.get(0))?;
    let prefix = if note_type == "CREDIT" { "CN" } else { "DN" };
    let year = Utc::now().format("%y").to_string();
    let note_number = format!("{prefix}/{year}/{:04}", seq + 1);
    let note_id = format!("note-{}", Uuid::new_v4());

    let note = GstNote {
        id: note_id.clone(),
        note_number,
        note_type,
        invoice_id: invoice.id,
        invoice_number: invoice.invoice_number,
        customer_gstin: invoice.customer_gstin,
        place_of_supply: invoice.place_of_supply,
        is_interstate: invoice.is_interstate,
        reason: input.reason.trim().to_string(),
        taxable_value: taxable,
        gst_rate: round2(input.gst_rate),
        cgst_amount: cgst,
        sgst_amount: sgst,
        igst_amount: igst,
        total_amount: total,
        device_id: state.device_id.clone(),
        created_at: ts.clone(),
        updated_at: ts.clone(),
    };

    tx.execute(
        "INSERT INTO gst_notes (
            id, note_number, note_type, invoice_id, invoice_number, customer_gstin,
            place_of_supply, is_interstate, reason, taxable_value, gst_rate,
            cgst_amount, sgst_amount, igst_amount, total_amount, device_id, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17)",
        params![
            note.id,
            note.note_number,
            note.note_type,
            note.invoice_id,
            note.invoice_number,
            note.customer_gstin,
            note.place_of_supply,
            note.is_interstate,
            note.reason,
            note.taxable_value,
            note.gst_rate,
            note.cgst_amount,
            note.sgst_amount,
            note.igst_amount,
            note.total_amount,
            note.device_id,
            note.created_at,
        ],
    )?;

    queue_outbox_tx(
        &tx,
        "gst_note",
        &note.id,
        "UPSERT",
        &format!("gst_note:{}:{}", note.id, state.device_id),
        &serde_json::to_string(&note)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(note)
}

fn load_period_data(state: &DbState, period: &str) -> AppResult<(Vec<Invoice>, Vec<GstNote>, usize)> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let prefix = format!("{period}%");

    let mut inv_stmt = conn.prepare(
        "SELECT id, invoice_number, customer_id, customer_name, customer_gstin, customer_phone,
                place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
                igst_total, discount_total, grand_total, payment_method, status,
                device_id, deleted_at, created_at, updated_at
         FROM invoices
         WHERE deleted_at IS NULL AND created_at LIKE ?1
         ORDER BY created_at ASC",
    )?;
    let mut invoices = inv_stmt
        .query_map(params![prefix], |r| {
            Ok(Invoice {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                customer_id: r.get(2)?,
                customer_name: r.get(3)?,
                customer_gstin: r.get(4)?,
                customer_phone: r.get(5)?,
                place_of_supply: r.get(6)?,
                is_interstate: r.get(7)?,
                subtotal: r.get(8)?,
                cgst_total: r.get(9)?,
                sgst_total: r.get(10)?,
                igst_total: r.get(11)?,
                discount_total: r.get(12)?,
                grand_total: r.get(13)?,
                payment_method: r.get(14)?,
                status: r.get(15)?,
                device_id: r.get(16)?,
                deleted_at: r.get(17)?,
                created_at: r.get(18)?,
                updated_at: r.get(19)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    for inv in &mut invoices {
        let mut item_stmt = conn.prepare(
            "SELECT id, invoice_id, product_id, product_name, sku, hsn_code,
                    qty, unit, unit_price, discount, taxable_value, gst_rate,
                    cgst_amount, sgst_amount, igst_amount, line_total
             FROM invoice_items WHERE invoice_id = ?1",
        )?;
        inv.items = item_stmt
            .query_map(params![inv.id], |r| {
                Ok(crate::models::InvoiceLineItem {
                    id: r.get(0)?,
                    invoice_id: r.get(1)?,
                    product_id: r.get(2)?,
                    product_name: r.get(3)?,
                    sku: r.get(4)?,
                    hsn_code: r.get(5)?,
                    qty: r.get(6)?,
                    unit: r.get(7)?,
                    unit_price: r.get(8)?,
                    discount: r.get(9)?,
                    taxable_value: r.get(10)?,
                    gst_rate: r.get(11)?,
                    cgst_amount: r.get(12)?,
                    sgst_amount: r.get(13)?,
                    igst_amount: r.get(14)?,
                    line_total: r.get(15)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    let mut note_stmt = conn.prepare(
        "SELECT id, note_number, note_type, invoice_id, invoice_number, customer_gstin,
                place_of_supply, is_interstate, reason, taxable_value, gst_rate,
                cgst_amount, sgst_amount, igst_amount, total_amount, device_id, created_at, updated_at
         FROM gst_notes WHERE created_at LIKE ?1 ORDER BY created_at ASC",
    )?;
    let notes = note_stmt
        .query_map(params![prefix], |r| {
            Ok(GstNote {
                id: r.get(0)?,
                note_number: r.get(1)?,
                note_type: r.get(2)?,
                invoice_id: r.get(3)?,
                invoice_number: r.get(4)?,
                customer_gstin: r.get(5)?,
                place_of_supply: r.get(6)?,
                is_interstate: r.get(7)?,
                reason: r.get(8)?,
                taxable_value: r.get(9)?,
                gst_rate: r.get(10)?,
                cgst_amount: r.get(11)?,
                sgst_amount: r.get(12)?,
                igst_amount: r.get(13)?,
                total_amount: r.get(14)?,
                device_id: r.get(15)?,
                created_at: r.get(16)?,
                updated_at: r.get(17)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let unsynced: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE status != 'SYNCED'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);

    Ok((invoices, notes, unsynced as usize))
}

pub fn list_gst_notes(state: &DbState) -> AppResult<Vec<GstNote>> {
    let (_, notes, _) = load_period_data(state, "")?;
    Ok(notes)
}

pub fn validate_gst_period(state: &DbState, period: &str) -> AppResult<GstValidationReport> {
    let settings = get_business_settings(state)?;
    let (invoices, notes, unsynced) = load_period_data(state, period)?;
    let mut issues = Vec::new();

    if !settings.gstin.is_empty() && !is_valid_gstin(&settings.gstin) {
        issues.push(GstValidationIssue {
            severity: "ERROR",
            code: "INVALID_SELLER_GSTIN",
            entity_id: "business_settings".into(),
            message: format!("Seller GSTIN '{}' is malformed.", settings.gstin),
        });
    } else if settings.gstin.is_empty() {
        issues.push(GstValidationIssue {
            severity: "WARNING",
            code: "MISSING_SELLER_GSTIN",
            entity_id: "business_settings".into(),
            message: "Configure your business GSTIN in Settings before filing GSTR-1.".into(),
        });
    }

    let seller_state = state_code_prefix(&settings.state_code);
    for inv in &invoices {
        if let Some(ref g) = inv.customer_gstin {
            if !g.is_empty() && !is_valid_gstin(g) {
                issues.push(GstValidationIssue {
                    severity: "ERROR",
                    code: "MALFORMED_BUYER_GSTIN",
                    entity_id: inv.invoice_number.clone(),
                    message: format!("Invalid buyer GSTIN '{g}' on {}", inv.invoice_number),
                });
            }
        }
        let pos_state = state_code_prefix(&inv.place_of_supply);
        if !seller_state.is_empty() && !pos_state.is_empty() {
            let expected_interstate = pos_state != seller_state;
            if (inv.is_interstate == 1) != expected_interstate {
                issues.push(GstValidationIssue {
                    severity: "ERROR",
                    code: "POS_TAX_MISMATCH",
                    entity_id: inv.invoice_number.clone(),
                    message: format!(
                        "Place of supply ({pos_state}) vs seller state ({seller_state}) mismatches tax mode on {}.",
                        inv.invoice_number
                    ),
                });
            }
        }
        for line in &inv.items {
            if line.hsn_code.trim().is_empty() {
                issues.push(GstValidationIssue {
                    severity: "WARNING",
                    code: "MISSING_HSN",
                    entity_id: inv.invoice_number.clone(),
                    message: format!(
                        "Missing HSN code on '{}' ({})",
                        line.product_name, inv.invoice_number
                    ),
                });
            }
        }
    }

    if unsynced > 0 {
        issues.push(GstValidationIssue {
            severity: "WARNING",
            code: "UNSYNCED_OUTBOX",
            entity_id: "sync_outbox".into(),
            message: format!(
                "{unsynced} local outbox mutation(s) are not yet synced to cloud."
            ),
        });
    }

    let has_errors = issues.iter().any(|i| i.severity == "ERROR");
    Ok(GstValidationReport {
        period: period.to_string(),
        ready_for_filing: !has_errors,
        invoice_count: invoices.len(),
        note_count: notes.len(),
        unsynced_outbox_count: unsynced,
        issues,
    })
}

fn fp_from_period(period: &str) -> String {
    // Converts "2026-12" -> "122026" (official GST portal MMYYYY format).
    let parts: Vec<&str> = period.split('-').collect();
    if parts.len() >= 2 {
        format!("{}{}", parts[1], parts[0])
    } else {
        Utc::now().format("%m%Y").to_string()
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Pure aggregation helper exposed for unit testing.
pub fn aggregate_gstr(
    seller_gstin: &str,
    period: &str,
    invoices: &[Invoice],
    notes: &[GstNote],
) -> (serde_json::Value, Gstr3bSummary) {
    let mut b2b = Vec::new();
    let mut b2cl = Vec::new();
    let mut b2cs_map: BTreeMap<(String, String, String), (f64, f64, f64, f64)> = BTreeMap::new();
    let mut hsn_map: BTreeMap<(String, String, String), (f64, f64, f64, f64, f64, f64)> = BTreeMap::new();
    let mut cdnr = Vec::new();

    let mut outward_taxable = 0.0;
    let mut outward_igst = 0.0;
    let mut outward_cgst = 0.0;
    let mut outward_sgst = 0.0;

    for inv in invoices {
        let taxable_inv = round2(inv.subtotal - inv.discount_total);
        outward_taxable = round2(outward_taxable + taxable_inv);
        outward_igst = round2(outward_igst + inv.igst_total);
        outward_cgst = round2(outward_cgst + inv.cgst_total);
        outward_sgst = round2(outward_sgst + inv.sgst_total);

        let pos = state_code_prefix(&inv.place_of_supply).to_string();
        let inv_date = inv.created_at.get(0..10).unwrap_or("");

        if let Some(ref ctin) = inv.customer_gstin.as_ref().filter(|g| !g.trim().is_empty()) {
            let itms: Vec<_> = inv
                .items
                .iter()
                .enumerate()
                .map(|(idx, l)| {
                    json!({
                        "num": idx + 1,
                        "itm_det": {
                            "txval": l.taxable_value,
                            "rt": l.gst_rate,
                            "iamt": l.igst_amount,
                            "camt": l.cgst_amount,
                            "samt": l.sgst_amount,
                            "csamt": 0
                        }
                    })
                })
                .collect();
            b2b.push(json!({
                "ctin": ctin,
                "inv": [{
                    "inum": inv.invoice_number,
                    "idt": inv_date,
                    "val": inv.grand_total,
                    "pos": pos,
                    "rchrg": "N",
                    "inv_typ": "R",
                    "itms": itms
                }]
            }));
        } else if inv.is_interstate == 1 && inv.grand_total > 250_000.0 {
            b2cl.push(json!({
                "pos": pos,
                "inv": [{
                    "inum": inv.invoice_number,
                    "idt": inv_date,
                    "val": inv.grand_total,
                    "txval": taxable_inv,
                    "iamt": inv.igst_total
                }]
            }));
        } else {
            let sply_ty = if inv.is_interstate == 1 { "INTER" } else { "INTRA" };
            for l in &inv.items {
                let key = (pos.clone(), sply_ty.to_string(), format!("{:.2}", l.gst_rate));
                let entry = b2cs_map.entry(key).or_insert((0.0, 0.0, 0.0, 0.0));
                entry.0 = round2(entry.0 + l.taxable_value);
                entry.1 = round2(entry.1 + l.igst_amount);
                entry.2 = round2(entry.2 + l.cgst_amount);
                entry.3 = round2(entry.3 + l.sgst_amount);
            }
        }

        for l in &inv.items {
            let key = (
                if l.hsn_code.is_empty() { "NA".into() } else { l.hsn_code.clone() },
                l.unit.to_uppercase(),
                format!("{:.2}", l.gst_rate),
            );
            let e = hsn_map.entry(key).or_insert((0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
            e.0 = round2(e.0 + l.qty);
            e.1 = round2(e.1 + l.line_total);
            e.2 = round2(e.2 + l.taxable_value);
            e.3 = round2(e.3 + l.igst_amount);
            e.4 = round2(e.4 + l.cgst_amount);
            e.5 = round2(e.5 + l.sgst_amount);
        }
    }

    let mut credit_taxable = 0.0;
    let mut debit_taxable = 0.0;
    let mut net_taxable = outward_taxable;
    let mut net_igst = outward_igst;
    let mut net_cgst = outward_cgst;
    let mut net_sgst = outward_sgst;

    for n in notes {
        let sign = if n.note_type == "CREDIT" {
            credit_taxable = round2(credit_taxable + n.taxable_value);
            -1.0
        } else {
            debit_taxable = round2(debit_taxable + n.taxable_value);
            1.0
        };
        net_taxable = round2(net_taxable + sign * n.taxable_value);
        net_igst = round2(net_igst + sign * n.igst_amount);
        net_cgst = round2(net_cgst + sign * n.cgst_amount);
        net_sgst = round2(net_sgst + sign * n.sgst_amount);

        cdnr.push(json!({
            "ctin": n.customer_gstin.clone().unwrap_or_default(),
            "nt": [{
                "ntty": if n.note_type == "CREDIT" { "C" } else { "D" },
                "nt_num": n.note_number,
                "nt_dt": n.created_at.get(0..10).unwrap_or(""),
                "inum": n.invoice_number,
                "pos": state_code_prefix(&n.place_of_supply),
                "val": n.total_amount,
                "txval": n.taxable_value,
                "rt": n.gst_rate,
                "iamt": n.igst_amount,
                "camt": n.cgst_amount,
                "samt": n.sgst_amount
            }]
        }));
    }

    let b2cs: Vec<_> = b2cs_map
        .into_iter()
        .map(|((pos, sply_ty, rt), (txval, iamt, camt, samt))| {
            json!({
                "sply_ty": sply_ty,
                "pos": pos,
                "typ": "OE",
                "rt": rt.parse::<f64>().unwrap_or(0.0),
                "txval": txval,
                "iamt": iamt,
                "camt": camt,
                "samt": samt,
                "csamt": 0
            })
        })
        .collect();

    let hsn_data: Vec<_> = hsn_map
        .into_iter()
        .enumerate()
        .map(|(idx, ((hsn, uqc, rt), (qty, val, txval, iamt, camt, samt)))| {
            json!({
                "num": idx + 1,
                "hsn_sc": hsn,
                "uqc": uqc,
                "qty": qty,
                "rt": rt.parse::<f64>().unwrap_or(0.0),
                "val": val,
                "txval": txval,
                "iamt": iamt,
                "camt": camt,
                "samt": samt,
                "csamt": 0
            })
        })
        .collect();

    let docs_issued = json!({
        "doc_det": [{
            "doc_num": 1,
            "docs": [{
                "num": 1,
                "from": invoices.first().map(|i| i.invoice_number.as_str()).unwrap_or(""),
                "to": invoices.last().map(|i| i.invoice_number.as_str()).unwrap_or(""),
                "totnum": invoices.len(),
                "cancel": 0,
                "net_issue": invoices.len()
            }]
        }]
    });

    let gstr1 = json!({
        "gstin": seller_gstin,
        "fp": fp_from_period(period),
        "b2b": b2b,
        "b2cl": b2cl,
        "b2cs": b2cs,
        "cdnr": cdnr,
        "hsn": { "data": hsn_data },
        "doc_issue": docs_issued
    });

    let total_tax_payable = round2(net_igst + net_cgst + net_sgst);
    let gstr3b = Gstr3bSummary {
        period: period.to_string(),
        taxable_outward_supplies: outward_taxable,
        igst_payable: outward_igst,
        cgst_payable: outward_cgst,
        sgst_payable: outward_sgst,
        total_tax_payable,
        credit_notes_taxable: credit_taxable,
        debit_notes_taxable: debit_taxable,
        net_taxable_value: net_taxable,
        net_igst,
        net_cgst,
        net_sgst,
    };

    (gstr1, gstr3b)
}

fn build_excel_xml_workbook(gstr3b: &Gstr3bSummary, invoices: &[Invoice], notes: &[GstNote]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\"?>\n<?mso-application progid=\"Excel.Sheet\"?>\n<Workbook xmlns=\"urn:schemas-microsoft-com:office:spreadsheet\" xmlns:ss=\"urn:schemas-microsoft-com:office:spreadsheet\">\n",
    );

    // Sheet 1: GSTR-3B Summary
    xml.push_str("<Worksheet ss:Name=\"GSTR-3B Summary\"><Table>\n");
    let summary_rows = [
        ("Period", gstr3b.period.clone()),
        ("Outward Taxable Supplies", format!("{:.2}", gstr3b.taxable_outward_supplies)),
        ("Credit Notes (Taxable)", format!("{:.2}", gstr3b.credit_notes_taxable)),
        ("Debit Notes (Taxable)", format!("{:.2}", gstr3b.debit_notes_taxable)),
        ("Net Taxable Value", format!("{:.2}", gstr3b.net_taxable_value)),
        ("Net IGST Payable", format!("{:.2}", gstr3b.net_igst)),
        ("Net CGST Payable", format!("{:.2}", gstr3b.net_cgst)),
        ("Net SGST Payable", format!("{:.2}", gstr3b.net_sgst)),
        ("Total Tax Payable", format!("{:.2}", gstr3b.total_tax_payable)),
    ];
    for (k, v) in summary_rows {
        xml.push_str(&format!(
            "<Row><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell></Row>\n",
            xml_escape(k),
            xml_escape(&v)
        ));
    }
    xml.push_str("</Table></Worksheet>\n");

    // Sheet 2: Invoices (GSTR-1 Detail)
    xml.push_str("<Worksheet ss:Name=\"GSTR-1 Invoices\"><Table>\n");
    xml.push_str("<Row><Cell><Data ss:Type=\"String\">Invoice No</Data></Cell><Cell><Data ss:Type=\"String\">Date</Data></Cell><Cell><Data ss:Type=\"String\">Customer</Data></Cell><Cell><Data ss:Type=\"String\">GSTIN</Data></Cell><Cell><Data ss:Type=\"String\">Place of Supply</Data></Cell><Cell><Data ss:Type=\"String\">Taxable</Data></Cell><Cell><Data ss:Type=\"String\">CGST</Data></Cell><Cell><Data ss:Type=\"String\">SGST</Data></Cell><Cell><Data ss:Type=\"String\">IGST</Data></Cell><Cell><Data ss:Type=\"String\">Grand Total</Data></Cell></Row>\n");
    for inv in invoices {
        let taxable = round2(inv.subtotal - inv.discount_total);
        xml.push_str(&format!(
            "<Row><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell></Row>\n",
            xml_escape(&inv.invoice_number),
            xml_escape(inv.created_at.get(0..10).unwrap_or("")),
            xml_escape(&inv.customer_name),
            xml_escape(inv.customer_gstin.as_deref().unwrap_or("B2C")),
            xml_escape(&inv.place_of_supply),
            taxable,
            inv.cgst_total,
            inv.sgst_total,
            inv.igst_total,
            inv.grand_total
        ));
    }
    xml.push_str("</Table></Worksheet>\n");

    // Sheet 3: Credit/Debit Notes
    xml.push_str("<Worksheet ss:Name=\"CDNR Notes\"><Table>\n");
    xml.push_str("<Row><Cell><Data ss:Type=\"String\">Note No</Data></Cell><Cell><Data ss:Type=\"String\">Type</Data></Cell><Cell><Data ss:Type=\"String\">Invoice No</Data></Cell><Cell><Data ss:Type=\"String\">Reason</Data></Cell><Cell><Data ss:Type=\"String\">Taxable</Data></Cell><Cell><Data ss:Type=\"String\">Total</Data></Cell></Row>\n");
    for n in notes {
        xml.push_str(&format!(
            "<Row><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"String\">{}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell><Cell><Data ss:Type=\"Number\">{:.2}</Data></Cell></Row>\n",
            xml_escape(&n.note_number),
            xml_escape(&n.note_type),
            xml_escape(&n.invoice_number),
            xml_escape(&n.reason),
            n.taxable_value,
            n.total_amount
        ));
    }
    xml.push_str("</Table></Worksheet>\n</Workbook>\n");
    xml
}

pub fn export_gst_package(
    state: &DbState,
    period: &str,
    output_dir: PathBuf,
) -> AppResult<GstExportResult> {
    let settings = get_business_settings(state)?;
    let validation = validate_gst_period(state, period)?;
    let (invoices, notes, _) = load_period_data(state, period)?;

    let (gstr1, gstr3b) = aggregate_gstr(&settings.gstin, period, &invoices, &notes);
    let safe_period = period.replace(['/', '\\', ':', ' '], "_");
    let export_dir = output_dir.join(format!("GST_{safe_period}"));
    std::fs::create_dir_all(&export_dir)?;

    let gstr1_json = serde_json::to_string_pretty(&gstr1)?;
    let gstr1_json_path = export_dir.join(format!("GSTR1_{safe_period}.json"));
    std::fs::write(&gstr1_json_path, &gstr1_json)?;

    let workbook_xml = build_excel_xml_workbook(&gstr3b, &invoices, &notes);
    let workbook_path = export_dir.join(format!("LedgerDesk_CA_Workbook_{safe_period}.xls"));
    std::fs::write(&workbook_path, workbook_xml)?;

    // Also emit clean CA CSV files for Excel/Sheets/Offline Tool import.
    let mut inv_csv = String::from("invoice_number,date,customer_name,customer_gstin,place_of_supply,taxable,cgst,sgst,igst,grand_total\n");
    for inv in &invoices {
        inv_csv.push_str(&format!(
            "{},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2}\n",
            csv_escape(&inv.invoice_number),
            inv.created_at.get(0..10).unwrap_or(""),
            csv_escape(&inv.customer_name),
            csv_escape(inv.customer_gstin.as_deref().unwrap_or("")),
            csv_escape(&inv.place_of_supply),
            round2(inv.subtotal - inv.discount_total),
            inv.cgst_total,
            inv.sgst_total,
            inv.igst_total,
            inv.grand_total
        ));
    }
    std::fs::write(export_dir.join(format!("GSTR1_Invoices_{safe_period}.csv")), inv_csv)?;

    let summary_csv = format!(
        "metric,amount_inr\noutward_taxable_supplies,{:.2}\ncredit_notes_taxable,{:.2}\ndebit_notes_taxable,{:.2}\nnet_taxable_value,{:.2}\nnet_igst,{:.2}\nnet_cgst,{:.2}\nnet_sgst,{:.2}\ntotal_tax_payable,{:.2}\n",
        gstr3b.taxable_outward_supplies,
        gstr3b.credit_notes_taxable,
        gstr3b.debit_notes_taxable,
        gstr3b.net_taxable_value,
        gstr3b.net_igst,
        gstr3b.net_cgst,
        gstr3b.net_sgst,
        gstr3b.total_tax_payable
    );
    std::fs::write(export_dir.join(format!("GSTR3B_Summary_{safe_period}.csv")), summary_csv)?;

    Ok(GstExportResult {
        period: period.to_string(),
        gstr1_json_path: gstr1_json_path.to_string_lossy().to_string(),
        workbook_path: workbook_path.to_string_lossy().to_string(),
        csv_dir: export_dir.to_string_lossy().to_string(),
        gstr3b,
        validation,
        gstr1_json_preview: gstr1_json,
    })
}
