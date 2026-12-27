use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::db::{
    compute_gst_line, create_invoice_atomic, is_valid_gstin, list_outbox, list_products,
    open_and_migrate, remote_wins_lww, soft_delete_product, upsert_business_settings,
    upsert_product, DbState,
};
use crate::errors::AppError;
use crate::escpos::build_escpos_receipt;
use crate::gst_export::{aggregate_gstr, create_gst_note, validate_gst_period};
use crate::models::{
    CheckoutItemInput, CommitPurchaseBillInput, CreateGstNoteInput, CreateInvoiceInput,
    CreditLedgerEntry, ExtractedBillItemInput, RecordSettlementInput, UpsertBusinessSettingsInput,
    UpsertCustomerInput, UpsertProductInput,
};
use crate::snap::{commit_purchase_bill, compute_landed_margin, list_cost_history};
use crate::udhaar::{
    build_upi_deep_link, compute_aging_buckets, is_valid_upi_vpa, record_udhaar_settlement,
    upsert_customer,
};

fn temp_db() -> DbState {
    let dir = std::env::temp_dir().join(format!("ledgerdesk_test_{}", Uuid::new_v4()));
    open_and_migrate(dir.join("test.db")).expect("open temp WAL db")
}

#[test]
fn gst_math_all_slabs_intra_and_interstate() {
    for rate in [0.0, 5.0, 12.0, 18.0, 28.0] {
        let (taxable, cgst, sgst, igst, total) = compute_gst_line(100.0, 2.0, 0.0, rate, false);
        assert_eq!(taxable, 200.0);
        assert_eq!(igst, 0.0);
        assert!(((cgst + sgst) - (200.0 * rate / 100.0)).abs() < 0.02);
        assert!((total - (taxable + cgst + sgst)).abs() < 0.01);

        let (tax_i, c_i, s_i, i_i, tot_i) = compute_gst_line(100.0, 2.0, 50.0, rate, true);
        assert_eq!(tax_i, 150.0);
        assert_eq!(c_i, 0.0);
        assert_eq!(s_i, 0.0);
        assert!((i_i - (150.0 * rate / 100.0)).abs() < 0.02);
        assert!((tot_i - (tax_i + i_i)).abs() < 0.01);
    }
}

#[test]
fn atomic_stock_deduction_and_udhaar_credit_settlement() {
    let state = temp_db();
    let product = upsert_product(
        &state,
        UpsertProductInput {
            id: None,
            sku: "SKU-T1".into(),
            barcode: Some("8901112223334".into()),
            name: "Ledger Register".into(),
            category: "Stationery".into(),
            hsn_code: "4820".into(),
            unit: "pcs".into(),
            unit_price: 200.0,
            purchase_cost: 120.0,
            gst_rate: 12.0,
            stock_qty: 5.0,
            reorder_level: 2.0,
        },
    )
    .unwrap();

    // Oversell must fail atomically with INSUFFICIENT_STOCK
    let err = create_invoice_atomic(
        &state,
        CreateInvoiceInput {
            customer_id: None,
            customer_name: "Walk-in".into(),
            customer_gstin: None,
            customer_phone: None,
            place_of_supply: "27-Maharashtra".into(),
            is_interstate: false,
            payment_method: "CASH".into(),
            items: vec![CheckoutItemInput {
                product_id: product.id.clone(),
                qty: 99.0,
                discount: 0.0,
            }],
        },
    )
    .unwrap_err();
    assert!(matches!(err, AppError::InsufficientStock { .. }));
    assert_eq!(list_products(&state, false).unwrap()[0].stock_qty, 5.0);

    // Create Udhaar customer with limit ₹1,000
    let cust = upsert_customer(
        &state,
        UpsertCustomerInput {
            id: None,
            name: "Ramesh Traders".into(),
            phone: "9876543210".into(),
            gstin: Some("27AABCL1234F1Z5".into()),
            place_of_supply: "27-Maharashtra".into(),
            credit_limit: 1000.0,
        },
    )
    .unwrap();

    // Credit invoice for 2 pcs: 400 + 12% GST = 448.00
    let inv = create_invoice_atomic(
        &state,
        CreateInvoiceInput {
            customer_id: Some(cust.id.clone()),
            customer_name: cust.name.clone(),
            customer_gstin: cust.gstin.clone(),
            customer_phone: Some(cust.phone.clone()),
            place_of_supply: "27-Maharashtra".into(),
            is_interstate: false,
            payment_method: "CREDIT".into(),
            items: vec![CheckoutItemInput {
                product_id: product.id.clone(),
                qty: 2.0,
                discount: 0.0,
            }],
        },
    )
    .unwrap();
    assert_eq!(inv.grand_total, 448.0);
    assert_eq!(inv.status, "UNPAID");
    assert_eq!(list_products(&state, false).unwrap()[0].stock_qty, 3.0);

    // Partial settlement of ₹200
    let settle = record_udhaar_settlement(
        &state,
        RecordSettlementInput {
            customer_id: cust.id.clone(),
            invoice_id: Some(inv.id.clone()),
            amount: 200.0,
            payment_method: "UPI".into(),
            reference_note: Some("UTR12345".into()),
        },
    )
    .unwrap();
    assert_eq!(settle.customer.outstanding_balance, 248.0);
    assert!(settle.whatsapp_url.starts_with("https://wa.me/919876543210?text="));

    // Tombstone delete keeps row out of active listing and logs DELETE in outbox
    soft_delete_product(&state, &product.id).unwrap();
    assert!(list_products(&state, false).unwrap().is_empty());
    assert!(list_outbox(&state).unwrap().iter().any(|o| o.operation == "DELETE"));
}

#[test]
fn upi_validation_and_aging_buckets() {
    assert!(is_valid_upi_vpa("ledgerdesk@okaxis"));
    assert!(!is_valid_upi_vpa("invalid-vpa"));
    let link = build_upi_deep_link("store@upi", "LedgerDesk", 450.5, "REF-1", "Invoice").unwrap();
    assert!(link.starts_with("upi://pay?pa=store%40upi"));
    assert!(link.contains("am=450.50"));
    assert!(link.contains("cu=INR"));

    let now = Utc::now();
    let entries = vec![
        CreditLedgerEntry {
            id: "1".into(),
            customer_id: "c".into(),
            invoice_id: None,
            entry_type: "DEBIT".into(),
            amount: 100.0,
            balance_after: 100.0,
            payment_method: None,
            reference_note: None,
            device_id: "d".into(),
            created_at: (now - Duration::days(70)).to_rfc3339(),
            updated_at: now.to_rfc3339(),
        },
        CreditLedgerEntry {
            id: "2".into(),
            customer_id: "c".into(),
            invoice_id: None,
            entry_type: "DEBIT".into(),
            amount: 200.0,
            balance_after: 300.0,
            payment_method: None,
            reference_note: None,
            device_id: "d".into(),
            created_at: (now - Duration::days(20)).to_rfc3339(),
            updated_at: now.to_rfc3339(),
        },
        CreditLedgerEntry {
            id: "3".into(),
            customer_id: "c".into(),
            invoice_id: None,
            entry_type: "CREDIT".into(),
            amount: 60.0,
            balance_after: 240.0,
            payment_method: Some("UPI".into()),
            reference_note: None,
            device_id: "d".into(),
            created_at: now.to_rfc3339(),
            updated_at: now.to_rfc3339(),
        },
    ];
    let aging = compute_aging_buckets(&entries, now);
    // FIFO settles ₹60 against the 70-day-old ₹100 debit -> ₹40 left in 60d+
    assert_eq!(aging.days_60_plus, 40.0);
    assert_eq!(aging.days_15_29, 200.0);
    assert_eq!(aging.current_0_14, 0.0);
}

#[test]
fn snap_to_stock_margin_and_history() {
    let (landed, margin_inr, margin_pct) = compute_landed_margin(100.0, 18.0, 150.0);
    assert_eq!(landed, 118.0);
    assert_eq!(margin_inr, 32.0);
    assert!((margin_pct - 21.33).abs() < 0.02);

    let state = temp_db();
    let bill = commit_purchase_bill(
        &state,
        CommitPurchaseBillInput {
            bill_id: "pb-test-1".into(),
            supplier_name: "Metro Wholesale".into(),
            bill_number: Some("MW-99".into()),
            bill_date: Some("2026-12-27".into()),
            items: vec![ExtractedBillItemInput {
                name: "Thermal Roll 58mm".into(),
                sku: "ROLL-58".into(),
                hsn_code: "4811".into(),
                gst_rate: 18.0,
                qty: 20.0,
                unit: "roll".into(),
                unit_purchase_price: 50.0,
                selling_price: 80.0,
                batch_no: Some("B-1".into()),
                expiry_date: None,
            }],
        },
    )
    .unwrap();
    assert_eq!(bill.items[0].landed_unit_cost, 59.0);
    assert_eq!(bill.items[0].profit_margin_inr, 21.0);
    assert_eq!(list_products(&state, false).unwrap()[0].stock_qty, 20.0);
    assert_eq!(list_cost_history(&state, None).unwrap().len(), 1);
}

#[test]
fn gstr1_aggregation_validation_and_escpos() {
    let state = temp_db();
    let settings = upsert_business_settings(
        &state,
        UpsertBusinessSettingsInput {
            legal_name: "Test Retail".into(),
            trade_name: "Test Retail".into(),
            gstin: "27AABCL1234F1Z5".into(),
            state_code: "27-Maharashtra".into(),
            address: "Mumbai".into(),
            phone: "9999999999".into(),
            upi_vpa: "test@okaxis".into(),
            upi_payee_name: "Test Retail".into(),
        },
    )
    .unwrap();
    assert!(is_valid_gstin(&settings.gstin));

    let p = upsert_product(
        &state,
        UpsertProductInput {
            id: None,
            sku: "SKU-G1".into(),
            barcode: None,
            name: "Barcode Scanner".into(),
            category: "Hardware".into(),
            hsn_code: "8471".into(),
            unit: "pcs".into(),
            unit_price: 1000.0,
            purchase_cost: 700.0,
            gst_rate: 18.0,
            stock_qty: 10.0,
            reorder_level: 2.0,
        },
    )
    .unwrap();

    let inv = create_invoice_atomic(
        &state,
        CreateInvoiceInput {
            customer_id: None,
            customer_name: "B2B Corp".into(),
            customer_gstin: Some("27AABCU9603R1ZM".into()),
            customer_phone: None,
            place_of_supply: "27-Maharashtra".into(),
            is_interstate: false,
            payment_method: "UPI".into(),
            items: vec![CheckoutItemInput {
                product_id: p.id,
                qty: 2.0,
                discount: 0.0,
            }],
        },
    )
    .unwrap();

    let note = create_gst_note(
        &state,
        CreateGstNoteInput {
            invoice_id: inv.id.clone(),
            note_type: "CREDIT".into(),
            reason: "Damaged piece".into(),
            taxable_value: 500.0,
            gst_rate: 18.0,
        },
    )
    .unwrap();

    let (gstr1, gstr3b) = aggregate_gstr(&settings.gstin, "2026-12", &[inv.clone()], &[note]);
    assert_eq!(gstr1["b2b"].as_array().unwrap().len(), 1);
    assert_eq!(gstr1["cdnr"].as_array().unwrap().len(), 1);
    assert_eq!(gstr3b.taxable_outward_supplies, 2000.0);
    assert_eq!(gstr3b.credit_notes_taxable, 500.0);
    assert_eq!(gstr3b.net_taxable_value, 1500.0);
    assert_eq!(gstr3b.total_tax_payable, 270.0);

    let report = validate_gst_period(&state, "2026-12").unwrap();
    assert!(report.ready_for_filing);

    let esc58 = build_escpos_receipt(&inv, &settings, 58);
    assert!(esc58.bytes.starts_with(&[0x1B, 0x40]));
    assert!(esc58.bytes.ends_with(&[0x1D, 0x56, 0x42, 0x00]));
    assert_eq!(esc58.paper_width_mm, 58);
}

#[test]
fn lww_deterministic_resolution_and_idempotency() {
    assert!(remote_wins_lww(
        "2026-12-01T10:00:00.000Z",
        "desk-a",
        "2026-12-01T10:00:01.000Z",
        "desk-a"
    ));
    assert!(remote_wins_lww(
        "2026-12-01T10:00:00.000Z",
        "desk-a",
        "2026-12-01T10:00:00.000Z",
        "desk-b"
    ));
    assert!(!remote_wins_lww(
        "2026-12-01T10:00:00.000Z",
        "desk-z",
        "2026-12-01T10:00:00.000Z",
        "desk-a"
    ));
}
