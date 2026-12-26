use crate::domain::money::CURRENCY;
use crate::domain::sale::{PaymentMethod, SaleItemRecord, SaleRecord};
use crate::infra::paths;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

pub const SHOP_NAME: &str = "RUSTSHOP - TIENDITA";

/// Genera un ticket formateado para impresoras térmicas de 58mm (32 columnas).
pub fn format_ticket_text(sale: &SaleRecord, items: &[SaleItemRecord]) -> String {
    let mut out = String::new();
    let sep = "--------------------------------\n";

    out.push_str(&center(SHOP_NAME, 32));
    out.push('\n');
    out.push_str(&center("Dulces, Gaseosas y Más", 32));
    out.push('\n');
    out.push_str(sep);
    out.push_str(&format!("Ticket #: {:06}\n", sale.id));
    out.push_str(&format!("Tipo:     {}\n", sale.receipt_type.as_str()));
    out.push_str(&format!("Fecha:    {}\n", sale.created_at));
    out.push_str(&format!("Cliente:  {}\n", truncate(&sale.customer_name, 22)));
    if !sale.customer_dni.trim().is_empty() {
        out.push_str(&format!("DNI:      {}\n", sale.customer_dni));
    }
    if sale.payments.len() > 1 {
        out.push_str("Pago:     Mixto\n");
        for sp in &sale.payments {
            out.push_str(&pad_left_right(
                &format!("  {}", sp.method.as_str()),
                &format!("{CURRENCY} {:.2}", sp.amount),
                32,
            ));
            out.push('\n');
        }
    } else {
        out.push_str(&format!("Pago:     {}\n", sale.payment_method.as_str()));
    }
    out.push_str(sep);
    out.push_str("CANT  DESCRIPCION        SUBTOT\n");
    out.push_str(sep);

    for item in items {
        let qty_label = format!("{}x {}", item.quantity, short_mode(&item.mode_label));
        let name_trunc = truncate(&item.product_name, 32);
        out.push_str(&format!("{name_trunc}\n"));
        let left = format!("  {qty_label} @ {CURRENCY}{:.2}", item.unit_price);
        let right = format!("{CURRENCY}{:.2}", item.subtotal);
        out.push_str(&pad_left_right(&left, &right, 32));
        out.push('\n');
    }

    out.push_str(sep);
    out.push_str(&pad_left_right(
        "TOTAL:",
        &format!("{CURRENCY} {:.2}", sale.total),
        32,
    ));
    out.push('\n');

    if sale.credit_amount > 0.005 {
        out.push_str(&pad_left_right(
            "Pagado ahora:",
            &format!("{CURRENCY} {:.2}", sale.cash_received),
            32,
        ));
        out.push('\n');
        out.push_str(&pad_left_right(
            "FIADO:",
            &format!("{CURRENCY} {:.2}", sale.credit_amount),
            32,
        ));
        out.push('\n');
    } else if sale.payment_method == PaymentMethod::Efectivo {
        out.push_str(&pad_left_right(
            "Recibido:",
            &format!("{CURRENCY} {:.2}", sale.cash_received),
            32,
        ));
        out.push('\n');
        out.push_str(&pad_left_right(
            "Vuelto:",
            &format!("{CURRENCY} {:.2}", sale.change_amount),
            32,
        ));
        out.push('\n');
    }

    out.push_str(sep);
    out.push_str(&center("¡Gracias por su compra!", 32));
    out.push_str("\n\n\n");
    out
}

/// Genera bytes crudos ESC/POS (listos para impresora térmica 58mm/80mm).
pub fn build_escpos_bytes(sale: &SaleRecord, items: &[SaleItemRecord]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&[0x1B, 0x40]);
    bytes.extend_from_slice(&[0x1B, 0x61, 0x01]);
    bytes.extend_from_slice(&[0x1B, 0x45, 0x01]);
    bytes.extend_from_slice(format!("{SHOP_NAME}\n").as_bytes());
    bytes.extend_from_slice(&[0x1B, 0x45, 0x00]);
    bytes.extend_from_slice(&[0x1B, 0x61, 0x00]);
    bytes.extend_from_slice(format_ticket_text(sale, items).as_bytes());
    bytes.extend_from_slice(&[0x1D, 0x56, 0x42, 0x00]);
    bytes
}

/// Guarda el ticket en `tickets/ticket_XXXXXX.txt` y `.escpos`, y devuelve la ruta.
pub fn save_ticket_file(sale: &SaleRecord, items: &[SaleItemRecord]) -> std::io::Result<PathBuf> {
    let dir = paths::tickets_dir();
    fs::create_dir_all(&dir)?;
    let txt_path = dir.join(format!("ticket_{:06}.txt", sale.id));
    let bin_path = dir.join(format!("ticket_{:06}.escpos", sale.id));
    fs::write(&txt_path, format_ticket_text(sale, items))?;
    fs::write(&bin_path, build_escpos_bytes(sale, items))?;
    Ok(txt_path)
}

/// Envía el ticket a la impresora predeterminada de Windows usando Notepad `/p`.
pub fn print_ticket_windows(
    sale: &SaleRecord,
    items: &[SaleItemRecord],
) -> Result<PathBuf, String> {
    let path =
        save_ticket_file(sale, items).map_err(|e| format!("Error guardando ticket: {e}"))?;
    match Command::new("notepad.exe").arg("/p").arg(&path).spawn() {
        Ok(_) => Ok(path),
        Err(e) => Err(format!("No se pudo lanzar la impresión: {e}")),
    }
}

fn center(s: &str, width: usize) -> String {
    let len = s.chars().count();
    if len >= width {
        return s.to_string();
    }
    let pad = (width - len) / 2;
    format!("{}{}", " ".repeat(pad), s)
}

fn truncate(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn short_mode(mode: &str) -> &str {
    match mode {
        "Unidad" => "Und",
        "Paquete" => "Paq",
        "Docena" => "Doc",
        other => other,
    }
}

fn pad_left_right(left: &str, right: &str, width: usize) -> String {
    let l_len = left.chars().count();
    let r_len = right.chars().count();
    if l_len + r_len + 1 >= width {
        format!("{left} {right}")
    } else {
        format!("{}{}{}", left, " ".repeat(width - l_len - r_len), right)
    }
}

