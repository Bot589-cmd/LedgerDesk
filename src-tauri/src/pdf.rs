use std::path::PathBuf;

use crate::errors::{AppError, AppResult};
use crate::models::{BusinessSettings, Invoice, PdfExportResult};

/// Escapes special characters for PDF literal string objects (`(...)`).
fn pdf_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            // Helvetica Type1 standard encoding supports ASCII printable range cleanly.
            '\u{20B9}' => out.push_str("Rs."),
            c if c.is_ascii() && (c >= ' ' || c == '\t') => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

fn draw_text(stream: &mut String, font: &str, size: f64, x: f64, y: f64, text: &str) {
    stream.push_str(&format!(
        "BT /{font} {size:.2} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n",
        pdf_escape(text)
    ));
}

fn draw_line(stream: &mut String, x1: f64, y1: f64, x2: f64, y2: f64, width: f64) {
    stream.push_str(&format!(
        "{width:.2} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S\n"
    ));
}

fn wrap_simple(text: &str, max_chars: usize) -> String {
    if text.len() <= max_chars {
        text.to_string()
    } else {
        format!("{}...", &text[..max_chars.saturating_sub(3)])
    }
}

/// Builds a valid PDF 1.4 document with exact byte offsets in the xref table.
fn build_single_page_pdf(width_pt: f64, height_pt: f64, content_stream: &str) -> Vec<u8> {
    let mut pdf = Vec::with_capacity(content_stream.len() + 1024);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = vec![0]; // obj 0 is free

    let push_obj = |pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, num: usize, body: &str| {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{num} 0 obj\n{body}\nendobj\n").as_bytes());
    };

    push_obj(
        &mut pdf,
        &mut offsets,
        1,
        "<< /Type /Catalog /Pages 2 0 R >>",
    );
    push_obj(
        &mut pdf,
        &mut offsets,
        2,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    );
    push_obj(
        &mut pdf,
        &mut offsets,
        3,
        &format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width_pt:.2} {height_pt:.2}] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>"
        ),
    );
    push_obj(
        &mut pdf,
        &mut offsets,
        4,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );
    push_obj(
        &mut pdf,
        &mut offsets,
        5,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
    );

    let stream_bytes = content_stream.as_bytes();
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "6 0 obj\n<< /Length {} >>\nstream\n",
            stream_bytes.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(stream_bytes);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets[1..] {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );

    pdf
}

fn generate_a4_pdf(invoice: &Invoice, settings: &BusinessSettings) -> Vec<u8> {
    let width = 595.28;
    let height = 841.89;
    let left = 40.0;
    let right = width - 40.0;
    let mut s = String::with_capacity(4096);
    let mut y = height - 48.0;

    draw_text(&mut s, "F2", 18.0, left, y, &settings.legal_name.to_uppercase());
    draw_text(&mut s, "F2", 14.0, right - 105.0, y, "TAX INVOICE");
    y -= 16.0;
    let seller_line = format!(
        "GSTIN: {}  |  {}",
        if settings.gstin.is_empty() { "Unregistered" } else { &settings.gstin },
        if settings.address.is_empty() { &settings.state_code } else { &settings.address }
    );
    draw_text(&mut s, "F1", 9.0, left, y, &wrap_simple(&seller_line, 74));
    draw_text(&mut s, "F1", 9.0, right - 150.0, y, &format!("No: {}", invoice.invoice_number));
    y -= 12.0;
    draw_text(&mut s, "F1", 9.0, right - 150.0, y, &format!("Date: {}", &invoice.created_at[..19.min(invoice.created_at.len())]));
    y -= 14.0;
    draw_line(&mut s, left, y, right, y, 1.0);
    y -= 18.0;

    draw_text(&mut s, "F2", 9.5, left, y, "BILL TO:");
    draw_text(&mut s, "F2", 9.5, 320.0, y, "SUPPLY DETAILS:");
    y -= 13.0;
    draw_text(&mut s, "F1", 9.0, left, y, &invoice.customer_name);
    draw_text(&mut s, "F1", 9.0, 320.0, y, &format!("Place of Supply: {}", invoice.place_of_supply));
    y -= 12.0;
    draw_text(
        &mut s,
        "F1",
        9.0,
        left,
        y,
        &format!(
            "GSTIN: {}",
            invoice.customer_gstin.as_deref().unwrap_or("Unregistered (B2C)")
        ),
    );
    draw_text(
        &mut s,
        "F1",
        9.0,
        320.0,
        y,
        &format!(
            "Tax Mode: {}  |  Payment: {}",
            if invoice.is_interstate == 1 { "IGST" } else { "CGST + SGST" },
            invoice.payment_method
        ),
    );
    y -= 18.0;

    draw_line(&mut s, left, y, right, y, 0.7);
    y -= 13.0;
    draw_text(&mut s, "F2", 8.5, left, y, "#");
    draw_text(&mut s, "F2", 8.5, left + 18.0, y, "Item");
    draw_text(&mut s, "F2", 8.5, 225.0, y, "HSN");
    draw_text(&mut s, "F2", 8.5, 270.0, y, "Qty");
    draw_text(&mut s, "F2", 8.5, 315.0, y, "Rate");
    draw_text(&mut s, "F2", 8.5, 370.0, y, "Taxable");
    draw_text(&mut s, "F2", 8.5, 425.0, y, "GST%");
    draw_text(&mut s, "F2", 8.5, 462.0, y, "Tax");
    draw_text(&mut s, "F2", 8.5, 510.0, y, "Total");
    y -= 6.0;
    draw_line(&mut s, left, y, right, y, 0.7);
    y -= 14.0;

    for (idx, line) in invoice.items.iter().enumerate() {
        if y < 120.0 {
            break;
        }
        let tax_sum = line.cgst_amount + line.sgst_amount + line.igst_amount;
        draw_text(&mut s, "F1", 8.2, left, y, &format!("{}", idx + 1));
        draw_text(&mut s, "F1", 8.2, left + 18.0, y, &wrap_simple(&line.product_name, 34));
        draw_text(&mut s, "F1", 8.2, 225.0, y, &line.hsn_code);
        draw_text(&mut s, "F1", 8.2, 270.0, y, &format!("{:.0} {}", line.qty, line.unit));
        draw_text(&mut s, "F1", 8.2, 315.0, y, &format!("{:.2}", line.unit_price));
        draw_text(&mut s, "F1", 8.2, 370.0, y, &format!("{:.2}", line.taxable_value));
        draw_text(&mut s, "F1", 8.2, 425.0, y, &format!("{:.0}%", line.gst_rate));
        draw_text(&mut s, "F1", 8.2, 462.0, y, &format!("{:.2}", tax_sum));
        draw_text(&mut s, "F2", 8.2, 510.0, y, &format!("{:.2}", line.line_total));
        y -= 15.0;
    }

    y -= 8.0;
    draw_line(&mut s, left, y, right, y, 0.7);
    y -= 18.0;

    let label_x = 370.0;
    let val_x = 495.0;
    draw_text(&mut s, "F1", 9.0, label_x, y, "Subtotal:");
    draw_text(&mut s, "F1", 9.0, val_x, y, &format!("Rs. {:.2}", invoice.subtotal));
    y -= 13.0;
    if invoice.discount_total > 0.0 {
        draw_text(&mut s, "F1", 9.0, label_x, y, "Discount:");
        draw_text(&mut s, "F1", 9.0, val_x, y, &format!("-Rs. {:.2}", invoice.discount_total));
        y -= 13.0;
    }
    if invoice.is_interstate == 1 {
        draw_text(&mut s, "F1", 9.0, label_x, y, "IGST Total:");
        draw_text(&mut s, "F1", 9.0, val_x, y, &format!("Rs. {:.2}", invoice.igst_total));
        y -= 13.0;
    } else {
        draw_text(&mut s, "F1", 9.0, label_x, y, "CGST Total:");
        draw_text(&mut s, "F1", 9.0, val_x, y, &format!("Rs. {:.2}", invoice.cgst_total));
        y -= 13.0;
        draw_text(&mut s, "F1", 9.0, label_x, y, "SGST Total:");
        draw_text(&mut s, "F1", 9.0, val_x, y, &format!("Rs. {:.2}", invoice.sgst_total));
        y -= 13.0;
    }
    draw_line(&mut s, label_x, y + 4.0, right, y + 4.0, 0.8);
    y -= 10.0;
    draw_text(&mut s, "F2", 11.0, label_x, y, "GRAND TOTAL:");
    draw_text(&mut s, "F2", 11.0, val_x, y, &format!("Rs. {:.2}", invoice.grand_total));

    draw_text(
        &mut s,
        "F1",
        8.0,
        left,
        42.0,
        "Generated offline by LedgerDesk (SQLite WAL ACID Engine). Thank you for your business!",
    );

    build_single_page_pdf(width, height, &s)
}

fn generate_thermal_80mm_pdf(invoice: &Invoice, settings: &BusinessSettings) -> Vec<u8> {
    let width = 226.77; // 80mm in points
    let line_height = 12.0;
    let height = 240.0 + (invoice.items.len() as f64 * 26.0);
    let left = 12.0;
    let right = width - 12.0;
    let mut s = String::with_capacity(2048);
    let mut y = height - 20.0;

    draw_text(&mut s, "F2", 10.5, left, y, &wrap_simple(&settings.trade_name.to_uppercase(), 28));
    y -= 12.0;
    draw_text(
        &mut s,
        "F1",
        7.2,
        left,
        y,
        &format!(
            "GSTIN: {}",
            if settings.gstin.is_empty() { "Unregistered" } else { &settings.gstin }
        ),
    );
    y -= 10.0;
    draw_text(&mut s, "F2", 8.0, 78.0, y, "TAX INVOICE");
    y -= 8.0;
    draw_line(&mut s, left, y, right, y, 0.5);
    y -= 11.0;

    draw_text(&mut s, "F1", 7.2, left, y, &format!("Inv: {}", invoice.invoice_number));
    y -= 10.0;
    draw_text(&mut s, "F1", 7.2, left, y, &format!("Cust: {}", wrap_simple(&invoice.customer_name, 26)));
    y -= 10.0;
    draw_text(&mut s, "F1", 7.2, left, y, &format!("Pay: {}  |  POS: {}", invoice.payment_method, wrap_simple(&invoice.place_of_supply, 14)));
    y -= 8.0;
    draw_line(&mut s, left, y, right, y, 0.5);
    y -= 11.0;

    for line in &invoice.items {
        draw_text(&mut s, "F2", 7.3, left, y, &wrap_simple(&line.product_name, 30));
        y -= 10.0;
        draw_text(
            &mut s,
            "F1",
            7.0,
            left,
            y,
            &format!("{:.0}x{:.2} (GST {:.0}%)", line.qty, line.unit_price, line.gst_rate),
        );
        draw_text(
            &mut s,
            "F2",
            7.3,
            right - 46.0,
            y,
            &format!("{:.2}", line.line_total),
        );
        y -= line_height;
    }

    draw_line(&mut s, left, y + 4.0, right, y + 4.0, 0.5);
    y -= 8.0;
    draw_text(&mut s, "F1", 7.5, left, y, "Subtotal");
    draw_text(&mut s, "F1", 7.5, right - 52.0, y, &format!("Rs. {:.2}", invoice.subtotal));
    y -= 10.0;
    if invoice.is_interstate == 1 {
        draw_text(&mut s, "F1", 7.5, left, y, "IGST");
        draw_text(&mut s, "F1", 7.5, right - 52.0, y, &format!("Rs. {:.2}", invoice.igst_total));
        y -= 10.0;
    } else {
        draw_text(&mut s, "F1", 7.5, left, y, "CGST");
        draw_text(&mut s, "F1", 7.5, right - 52.0, y, &format!("Rs. {:.2}", invoice.cgst_total));
        y -= 10.0;
        draw_text(&mut s, "F1", 7.5, left, y, "SGST");
        draw_text(&mut s, "F1", 7.5, right - 52.0, y, &format!("Rs. {:.2}", invoice.sgst_total));
        y -= 10.0;
    }
    draw_line(&mut s, left, y + 3.0, right, y + 3.0, 0.7);
    y -= 10.0;
    draw_text(&mut s, "F2", 9.0, left, y, "TOTAL");
    draw_text(&mut s, "F2", 9.0, right - 58.0, y, &format!("Rs. {:.2}", invoice.grand_total));
    y -= 18.0;
    draw_text(&mut s, "F1", 6.8, 40.0, y, "Thank you! Visit again.");

    build_single_page_pdf(width, height, &s)
}

pub fn export_invoice_pdf(
    invoice: &Invoice,
    settings: &BusinessSettings,
    format: &str,
    output_dir: PathBuf,
) -> AppResult<PdfExportResult> {
    std::fs::create_dir_all(&output_dir)?;

    let normalized = format.trim().to_lowercase();
    let pdf_bytes = match normalized.as_str() {
        "thermal" | "thermal-80mm" | "80mm" => generate_thermal_80mm_pdf(invoice, settings),
        "a4" => generate_a4_pdf(invoice, settings),
        other => {
            return Err(AppError::Pdf(format!(
                "Unsupported PDF format '{other}'. Expected 'a4' or 'thermal'."
            )));
        }
    };

    let safe_number = invoice
        .invoice_number
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let file_name = format!("{safe_number}_{normalized}.pdf");
    let file_path = output_dir.join(file_name);

    std::fs::write(&file_path, &pdf_bytes)?;

    Ok(PdfExportResult {
        file_path: file_path.to_string_lossy().to_string(),
        format: normalized,
        bytes_written: pdf_bytes.len(),
    })
}
