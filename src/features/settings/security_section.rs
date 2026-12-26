use super::SettingsView;
use crate::ui::tokens::{FONT_HEADING, Palette, SUCCESS_COLOR, tint_bg};
use crate::ui::{AppIcon, Badge, SectionHeader};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

/// Sección "Seguridad y Respaldos" de Ajustes:
/// - Perfil activo (Dueño / Cajero) + nombre de usuario para apertura de caja
/// - PIN de Dueño (4 dígitos) para proteger acciones sensibles (anular ventas, cambiar a Dueño)
/// - Backup inmediato de SQLite (`VACUUM INTO`) y exportación de Ventas / Inventario a CSV.
pub fn render_security_section(
    view: &SettingsView,
    p: Palette,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let rules = view.store.read(cx).rules.clone();
    let ok_green = rgb(SUCCESS_COLOR);
    let has_pin = !rules.owner_pin.is_empty();

    v_flex()
        .w_full()
        .gap_4()
        .child(
            SectionHeader::new("Seguridad y Respaldos")
                .icon(IconName::Shield)
                .badge(Badge::new(if rules.is_owner { "Perfil: Dueño" } else { "Perfil: Cajero" }).info()),
        )
        .child(
            div()
                .text_sm()
                .text_color(p.text_muted)
                .child("Controla quién opera la caja, protege anulaciones con PIN y crea copias de seguridad o reportes CSV."),
        )
        // 1. Perfil y usuario activo
        .child(
            v_flex()
                .w_full()
                .p_4()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .gap_3()
                .child(
                    div()
                        .font_family(FONT_HEADING)
                        .text_sm()
                        .font_bold()
                        .text_color(p.text)
                        .child("Perfil y cajero activo"),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            h_flex()
                                .id("sec-role-owner")
                                .flex_1()
                                .cursor_pointer()
                                .p_3()
                                .rounded_xl()
                                .bg(if rules.is_owner { p.primary_soft } else { p.surface })
                                .border_1()
                                .border_color(if rules.is_owner { p.primary } else { p.border })
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.switch_to_owner(window, cx);
                                }))
                                .child(
                                    AppIcon::new(IconName::User)
                                        .size(px(16.0))
                                        .color(if rules.is_owner { p.primary } else { p.text_muted }),
                                )
                                .child(
                                    v_flex()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_bold()
                                                .text_color(if rules.is_owner { p.primary } else { p.text })
                                                .child("Modo Dueño"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child("Acceso total (anular ventas, editar costos)"),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("sec-role-cashier")
                                .flex_1()
                                .cursor_pointer()
                                .p_3()
                                .rounded_xl()
                                .bg(if !rules.is_owner { p.primary_soft } else { p.surface })
                                .border_1()
                                .border_color(if !rules.is_owner { p.primary } else { p.border })
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let name = this.user_name_input.read(cx).value().trim().to_string();
                                    let eff = if name.is_empty() { "Cajero".to_string() } else { name };
                                    this.store.update(cx, |s, cx| {
                                        s.set_active_profile(&eff, false, cx);
                                        s.toast_ok("Cambiado a modo Cajero.", cx);
                                    });
                                    cx.notify();
                                }))
                                .child(
                                    AppIcon::new(IconName::Wallet)
                                        .size(px(16.0))
                                        .color(if !rules.is_owner { p.primary } else { p.text_muted }),
                                )
                                .child(
                                    v_flex()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_bold()
                                                .text_color(if !rules.is_owner { p.primary } else { p.text })
                                                .child("Modo Cajero"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child("Ventas y cobros (bloquea anulaciones si hay PIN)"),
                                        ),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(div().flex_1().child(Input::new(&view.user_name_input)))
                        .child(
                            h_flex()
                                .id("sec-save-username")
                                .cursor_pointer()
                                .h(px(36.0))
                                .px_4()
                                .rounded_xl()
                                .bg(p.primary)
                                .hover(move |s| s.bg(p.primary_hover))
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_bold()
                                .text_color(rgb(0xffffff))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let name = this.user_name_input.read(cx).value().trim().to_string();
                                    if name.is_empty() {
                                        this.store.update(cx, |s, cx| {
                                            s.toast_err("Ingresa un nombre de usuario.", cx);
                                        });
                                        return;
                                    }
                                    let is_owner = this.store.read(cx).rules.is_owner;
                                    this.store.update(cx, |s, cx| {
                                        s.set_active_profile(&name, is_owner, cx);
                                        s.toast_ok(format!("Nombre actualizado a '{name}'."), cx);
                                    });
                                    cx.notify();
                                }))
                                .child("Guardar nombre"),
                        ),
                ),
        )
        // 2. PIN de Dueño
        .child(
            v_flex()
                .w_full()
                .p_4()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .gap_2p5()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child("PIN de Dueño (opcional)"),
                        )
                        .child(if has_pin {
                            Badge::new("PIN activo").success()
                        } else {
                            Badge::new("Sin PIN").neutral()
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("Si configuras un PIN, se solicitará para volver a Modo Dueño y protegerá anulaciones desde Modo Cajero. Déjalo vacío para quitarlo."),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(200.0)).child(Input::new(&view.pin_input)))
                        .child(
                            h_flex()
                                .id("sec-save-pin")
                                .cursor_pointer()
                                .h(px(36.0))
                                .px_4()
                                .rounded_xl()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.primary)
                                .hover(move |s| s.bg(p.primary_soft))
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_bold()
                                .text_color(p.primary)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_owner_pin(window, cx);
                                }))
                                .child("Actualizar PIN"),
                        ),
                ),
        )
        // 3. Respaldos SQLite y Exportación CSV
        .child(
            v_flex()
                .w_full()
                .p_4()
                .rounded_xl()
                .bg(p.surface_inset)
                .border_1()
                .border_color(p.border)
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .font_family(FONT_HEADING)
                                .text_sm()
                                .font_bold()
                                .text_color(p.text)
                                .child("Respaldos y Exportación (Excel / CSV)"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("RustShop crea automáticamente 1 respaldo diario en la carpeta backups/. También puedes respaldar o exportar ahora mismo."),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2p5()
                        .flex_wrap()
                        .child(
                            h_flex()
                                .id("sec-backup-now")
                                .cursor_pointer()
                                .px_4()
                                .h(px(40.0))
                                .rounded_xl()
                                .bg(tint_bg(ok_green, 0.14))
                                .border_1()
                                .border_color(tint_bg(ok_green, 0.36))
                                .hover(move |s| s.bg(tint_bg(ok_green, 0.24)))
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let res = this.store.read(cx).db().backup_now();
                                    match res {
                                        Ok(path) => this.store.update(cx, |s, cx| {
                                            s.toast_ok(
                                                format!("Respaldo creado: {}", path.display()),
                                                cx,
                                            )
                                        }),
                                        Err(e) => {
                                            this.store.update(cx, |s, cx| s.toast_err(e, cx))
                                        }
                                    }
                                }))
                                .child(
                                    AppIcon::new(IconName::Check)
                                        .size(px(15.0))
                                        .color(ok_green),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(ok_green)
                                        .child("Crear respaldo ahora"),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("sec-export-sales")
                                .cursor_pointer()
                                .px_4()
                                .h(px(40.0))
                                .rounded_xl()
                                .bg(p.primary_soft)
                                .border_1()
                                .border_color(p.primary_border)
                                .hover(move |s| s.border_color(p.primary))
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let res = this.store.read(cx).db().export_sales_csv();
                                    match res {
                                        Ok(path) => this.store.update(cx, |s, cx| {
                                            s.toast_ok(
                                                format!("Ventas exportadas: {}", path.display()),
                                                cx,
                                            )
                                        }),
                                        Err(e) => {
                                            this.store.update(cx, |s, cx| s.toast_err(e, cx))
                                        }
                                    }
                                }))
                                .child(
                                    AppIcon::new(IconName::File)
                                        .size(px(15.0))
                                        .color(p.primary),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(p.primary)
                                        .child("Exportar ventas (CSV)"),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("sec-export-inv")
                                .cursor_pointer()
                                .px_4()
                                .h(px(40.0))
                                .rounded_xl()
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(p.surface_hover).border_color(p.primary))
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let res = this.store.read(cx).db().export_inventory_csv();
                                    match res {
                                        Ok(path) => this.store.update(cx, |s, cx| {
                                            s.toast_ok(
                                                format!(
                                                    "Inventario exportado: {}",
                                                    path.display()
                                                ),
                                                cx,
                                            )
                                        }),
                                        Err(e) => {
                                            this.store.update(cx, |s, cx| s.toast_err(e, cx))
                                        }
                                    }
                                }))
                                .child(
                                    AppIcon::new(IconName::Package)
                                        .size(px(15.0))
                                        .color(p.text),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(p.text)
                                        .child("Exportar inventario (CSV)"),
                                ),
                        ),
                ),
        )
        .into_any_element()
}
