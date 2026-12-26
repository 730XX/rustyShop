use super::Database;
use crate::domain::money::{format_soles, parse_money, round_money};
use crate::domain::product::{Product, ProductPresentation};
use crate::domain::sale::{CartItem, PaymentMethod, ReceiptType, SaleUnitMode};

fn sample_product(db: &Database, name: &str, unit_price: f64, cost: f64, stock: i32) -> Product {
    let p = Product {
        id: 0,
        barcode: String::new(),
        name: name.to_string(),
        category: "Dulces".to_string(),
        image_path: String::new(),
        cost_price: cost,
        unit_price,
        pack_price: 0.0,
        units_per_pack: 1,
        pack_label: "Paquete".to_string(),
        presentations: vec![ProductPresentation {
            id: 0,
            label: "Docena".to_string(),
            units_per_pack: 12,
            price: round_money(unit_price * 10.0),
        }],
        stock_units: stock,
        min_stock: 5,
    };
    let id = db.upsert_product(&p).expect("upsert product");
    db.list_products(name, "Todos")
        .expect("list")
        .into_iter()
        .find(|x| x.id == id)
        .expect("created product")
}

#[test]
fn money_rounding_prevents_float_drift() {
    assert_eq!(round_money(0.1 + 0.2), 0.3);
    assert_eq!(format_soles(-0.0001), "S/ 0.00");
    assert_eq!(parse_money("12,50"), 12.5);
    assert_eq!(parse_money("-5.00"), 0.0);
}

#[test]
fn mixed_payments_reconcile_exact_cash_and_yape() {
    let db = Database::open_in_memory().expect("in-memory db");
    let prod = sample_product(&db, "Inca Kola", 3.0, 2.0, 20);
    let session_id = db.open_cash_session(50.0, "Dueño").expect("open session");

    // Compra 5 unidades = S/ 15.00. Paga S/ 10 Efectivo + S/ 10 Yape (vuelto S/ 5 Efectivo).
    let cart = vec![CartItem {
        product: prod.clone(),
        mode: SaleUnitMode::Unit,
        quantity: 5,
    }];
    let payments = vec![
        (PaymentMethod::Efectivo, 10.0),
        (PaymentMethod::YapePlin, 10.0),
    ];
    let (sale, _) = db
        .record_sale(
            session_id,
            &cart,
            &payments,
            ReceiptType::Boleta,
            0.0,
            0.0,
            None,
        )
        .expect("record sale");

    assert_eq!(sale.total, 15.0);
    assert_eq!(sale.cash_received, 20.0);
    assert_eq!(sale.change_amount, 5.0);
    assert_eq!(sale.payments.len(), 2);

    let summary = db.get_session_summary(session_id).expect("summary");
    assert_eq!(summary.total_sales, 15.0);
    assert_eq!(summary.cash_sales, 5.0); // 10 recibido - 5 vuelto = 5 neto en caja
    assert_eq!(summary.yape_sales, 10.0);
    assert_eq!(summary.expected_cash, 55.0); // 50 apertura + 5 efectivo neto
}

#[test]
fn fiado_auto_creation_partial_payment_and_cash_entry() {
    let db = Database::open_in_memory().expect("in-memory db");
    let prod = sample_product(&db, "Caramelos", 0.50, 0.20, 100);
    let cust = db
        .create_customer("Juan", "Pérez", "12345678", "", "999111222")
        .expect("customer");
    let session1 = db.open_cash_session(0.0, "Dueño").expect("session 1");

    // Compra 1 docena (S/ 5.00), paga S/ 2.00 en efectivo y fía S/ 3.00
    let pres = prod.presentations[0].clone();
    let cart = vec![CartItem {
        product: prod.clone(),
        mode: SaleUnitMode::Presentation {
            label: pres.label,
            units_per_pack: pres.units_per_pack,
            price: pres.price,
        },
        quantity: 1,
    }];
    let (sale, _) = db
        .record_sale(
            session1,
            &cart,
            &[(PaymentMethod::Efectivo, 2.0)],
            ReceiptType::NotaVenta,
            0.0,
            3.0,
            Some(&cust),
        )
        .expect("record fiado sale");

    assert_eq!(sale.credit_amount, 3.0);
    let sum1 = db.get_session_summary(session1).expect("sum1");
    assert_eq!(sum1.cash_sales, 2.0);
    assert_eq!(sum1.expected_cash, 2.0);

    // Stock debe haber bajado en 12 unidades (100 - 12 = 88)
    let updated_prod = db.list_products("Caramelos", "Todos").unwrap().pop().unwrap();
    assert_eq!(updated_prod.stock_units, 88);

    // Cerrar caja 1 y abrir caja 2; cliente abona S/ 1.50 y luego S/ 1.50
    db.close_cash_session(session1, 2.0, "").expect("close 1");
    let session2 = db.open_cash_session(10.0, "Cajero").expect("session 2");

    let pending = db.list_pending_credits_for_customer(cust.id).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].remaining(), 3.0);

    let rem1 = db.pay_credit(pending[0].id, 1.50, session2).expect("abono 1");
    assert_eq!(rem1, 1.50);
    assert_eq!(db.list_pending_credits_for_customer(cust.id).unwrap().len(), 1);

    let rem2 = db.pay_credit(pending[0].id, 1.50, session2).expect("abono 2");
    assert_eq!(rem2, 0.0);
    assert!(db.list_pending_credits_for_customer(cust.id).unwrap().is_empty());

    let sum2 = db.get_session_summary(session2).expect("sum2");
    assert_eq!(sum2.credits_collected, 3.0);
    assert_eq!(sum2.expected_cash, 13.0); // 10 apertura + 3 cobrado
}

#[test]
fn void_sale_restores_stock_and_excludes_from_cash_summary() {
    let db = Database::open_in_memory().expect("in-memory db");
    let prod = sample_product(&db, "Galleta Oreo", 1.50, 1.00, 10);
    let session_id = db.open_cash_session(20.0, "Dueño").expect("open");

    let cart = vec![CartItem {
        product: prod.clone(),
        mode: SaleUnitMode::Unit,
        quantity: 4,
    }];
    let (sale, _) = db
        .record_sale(
            session_id,
            &cart,
            &[(PaymentMethod::Efectivo, 6.0)],
            ReceiptType::Boleta,
            0.0,
            0.0,
            None,
        )
        .expect("sale");

    assert_eq!(
        db.list_products("Galleta Oreo", "Todos").unwrap()[0].stock_units,
        6
    );
    assert_eq!(db.get_session_summary(session_id).unwrap().expected_cash, 26.0);

    let voided = db.void_sale(sale.id).expect("void");
    assert!(voided);
    assert_eq!(
        db.list_products("Galleta Oreo", "Todos").unwrap()[0].stock_units,
        10
    );
    let sum = db.get_session_summary(session_id).unwrap();
    assert_eq!(sum.sales_count, 0);
    assert_eq!(sum.expected_cash, 20.0);
}

#[test]
fn customer_sql_search_and_duplicate_dni_detection() {
    let db = Database::open_in_memory().expect("in-memory db");
    let c1 = db
        .create_customer("Elder", "Cardoza", "72863029", "", "999333222")
        .expect("c1");
    let _c2 = db
        .create_customer("María", "Quispe", "44556677", "", "988777666")
        .expect("c2");

    assert_eq!(db.search_customers("elder", 10).unwrap().len(), 1);
    assert_eq!(db.search_customers("7286", 10).unwrap().len(), 1);
    assert!(db.find_customer_by_dni("72863029", None).unwrap().is_some());
    assert!(
        db.find_customer_by_dni("72863029", Some(c1.id))
            .unwrap()
            .is_none()
    );
}

#[test]
fn categories_crud_renames_and_reassigns_products() {
    let db = Database::open_in_memory().expect("db");
    let cat_id = db.create_category("Helados").expect("create cat");
    let mut prod = sample_product(&db, "Donofrio Frio Rico", 4.0, 2.5, 10);
    prod.category = "Helados".to_string();
    db.upsert_product(&prod).expect("update prod cat");

    db.rename_category(cat_id, "Helados y Fríos").expect("rename");
    let p_after = db.list_products("Donofrio", "Todos").unwrap().pop().unwrap();
    assert_eq!(p_after.category, "Helados y Fríos");

    db.delete_category(cat_id).expect("delete");
    let p_final = db.list_products("Donofrio", "Todos").unwrap().pop().unwrap();
    assert_eq!(p_final.category, "Otros");
}

#[test]
fn kardex_restock_updates_stock_and_cash_egreso() {
    let db = Database::open_in_memory().expect("db");
    let prod = sample_product(&db, "Coca-Cola", 3.0, 2.0, 5);
    let sess = db.open_cash_session(100.0, "Dueño").expect("open");

    db.restock_product(prod.id, 24, 48.0, "Distribuidora Lima", "2 paquetes", Some(sess))
        .expect("restock");

    let updated = db.list_products("Coca-Cola", "Todos").unwrap().pop().unwrap();
    assert_eq!(updated.stock_units, 29);
    assert_eq!(updated.cost_price, 2.0);

    let movs = db.list_stock_movements(10).unwrap();
    assert_eq!(movs.len(), 1);
    assert_eq!(movs[0].kind, "Reposición");
    assert_eq!(movs[0].qty_delta, 24);

    let summary = db.get_session_summary(sess).unwrap();
    assert_eq!(summary.manual_out, 48.0);
    assert_eq!(summary.expected_cash, 52.0);
}

#[test]
fn date_range_report_aggregates_sales_profit_and_restock() {
    let db = Database::open_in_memory().expect("db");
    let p1 = sample_product(&db, "Sublime", 2.0, 1.2, 20);
    let _p2 = sample_product(&db, "Estancado", 5.0, 3.0, 15);
    let sess = db.open_cash_session(0.0, "Dueño").expect("open");

    db.restock_product(p1.id, 10, 12.0, "Mayorista", "", None).unwrap();
    let cart = vec![CartItem {
        product: p1.clone(),
        mode: SaleUnitMode::Unit,
        quantity: 5,
    }];
    db.record_sale(
        sess,
        &cart,
        &[(PaymentMethod::YapePlin, 10.0)],
        ReceiptType::Boleta,
        0.0,
        0.0,
        None,
    )
    .unwrap();

    let rep = db.get_date_range_report(None).expect("report");
    assert_eq!(rep.sales_count, 1);
    assert_eq!(rep.total_sales, 10.0);
    assert_eq!(rep.yape_sales, 10.0);
    assert_eq!(rep.net_profit, 4.0);
    assert_eq!(rep.restock_cost, 12.0);
    assert_eq!(rep.top_products.len(), 1);
    assert!(rep.slow_products.iter().any(|(n, _)| n == "Estancado"));
}

#[test]
fn all_bundled_lottie_json_files_parse_cleanly() {
    use crate::ui::LottiePlayer;
    use gpui_kit::px;

    let files: &[(&str, &str)] = &[
        (
            "successfully-done.json",
            include_str!("../../../assets/animations/successfully-done.json"),
        ),
        (
            "cash-register-open.json",
            include_str!("../../../assets/animations/cash-register-open.json"),
        ),
        (
            "restock-box.json",
            include_str!("../../../assets/animations/restock-box.json"),
        ),
        (
            "cash-movement.json",
            include_str!("../../../assets/animations/cash-movement.json"),
        ),
        (
            "credit-paid.json",
            include_str!("../../../assets/animations/credit-paid.json"),
        ),
        (
            "cash-close-lock.json",
            include_str!("../../../assets/animations/cash-close-lock.json"),
        ),
        (
            "sale-voided.json",
            include_str!("../../../assets/animations/sale-voided.json"),
        ),
    ];

    for (name, raw) in files {
        assert!(
            LottiePlayer::from_json(raw, px(160.0)).is_ok(),
            "Falló el parseo de {name}"
        );
    }
}
