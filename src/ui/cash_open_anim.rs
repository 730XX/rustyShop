use crate::domain::money::format_soles;
use crate::ui::icon::AppIcon;
use crate::ui::lottie::LottieAnimation;
use crate::ui::tokens::{FONT_HEADING, Palette, SUCCESS_COLOR, tint_bg};
use gpui_kit::assets::IconName;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

const LOTTIE_SPEED: f32 = 1.12;
const LOTTIE_HOLD_FRAME: f32 = 82.0;
const CLOSE_DURATION: Duration = Duration::from_millis(200);

struct ActiveOpenAnim {
    started_at: Instant,
    closing_at: Option<Instant>,
    opening_amount: f64,
}

/// Overlay GPU aislado (Entity propia = 0 re-renders del resto de la app, >120 FPS)
/// que reproduce el Lottie JSON vectorial `assets/animations/cash-register-open.json`
/// y permanece abierto hasta que el usuario presione el botón `X` superior derecho.
pub struct CashOpenAnimationOverlay {
    lottie: Arc<LottieAnimation>,
    active: Option<ActiveOpenAnim>,
}

/// Evento emitido solo al abrir o terminar de cerrar el overlay, para que `AppShell`
/// monte/desmonte el contenedor de pantalla completa sin re-renderizar durante los 120 FPS.
pub struct CashOpenOverlayStateChanged;

impl EventEmitter<CashOpenOverlayStateChanged> for CashOpenAnimationOverlay {}

impl CashOpenAnimationOverlay {
    pub fn new() -> Self {
        let lottie = LottieAnimation::from_json(include_str!(
            "../../assets/animations/cash-register-open.json"
        ))
        .expect("cash-register-open.json válido");
        Self {
            lottie: Arc::new(lottie),
            active: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn trigger(&mut self, opening_amount: f64, cx: &mut Context<Self>) {
        self.active = Some(ActiveOpenAnim {
            started_at: Instant::now(),
            closing_at: None,
            opening_amount,
        });
        cx.emit(CashOpenOverlayStateChanged);
        cx.notify();
    }

    pub fn start_close(&mut self, cx: &mut Context<Self>) {
        if let Some(active) = self.active.as_mut() {
            if active.closing_at.is_none() {
                active.closing_at = Some(Instant::now());
                cx.notify();
            }
        }
    }

    pub fn replay(&mut self, cx: &mut Context<Self>) {
        if let Some(active) = self.active.as_mut() {
            if active.closing_at.is_none() {
                active.started_at = Instant::now();
                cx.notify();
            }
        }
    }
}

impl Render for CashOpenAnimationOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(active) = self.active.as_ref() else {
            return div().into_any_element();
        };

        let elapsed = active.started_at.elapsed().as_secs_f32();
        let lottie = self.lottie.clone();
        let raw_frame = elapsed * LOTTIE_SPEED * lottie.fps;
        let frame = raw_frame.min(LOTTIE_HOLD_FRAME);

        // Si está cerrándose, animamos el fade-out de 200ms y desmontamos al terminar
        let close_progress = if let Some(closed_at) = active.closing_at {
            let ct = (closed_at.elapsed().as_secs_f32() / CLOSE_DURATION.as_secs_f32())
                .clamp(0.0, 1.0);
            if ct >= 1.0 {
                self.active = None;
                cx.emit(CashOpenOverlayStateChanged);
                return div().into_any_element();
            }
            ct
        } else {
            0.0
        };

        // Solo pedimos frames mientras la animación Lottie corre o mientras se cierra (0% CPU en reposo)
        let still_playing = raw_frame < LOTTIE_HOLD_FRAME || elapsed < 0.25;
        if still_playing || active.closing_at.is_some() {
            window.request_animation_frame();
            cx.notify();
        }

        let p = Palette::at_zone(cx, 0.5);
        let ok_green = rgb(SUCCESS_COLOR);

        let enter_t = (elapsed / 0.22).clamp(0.0, 1.0);
        let enter_ease = 1.0 - (1.0 - enter_t).powi(3);
        let vis = if active.closing_at.is_some() {
            1.0 - close_progress
        } else {
            enter_ease
        };

        let backdrop_alpha = 0.46 * vis;

        // El texto ¡Caja aperturada con éxito! y el monto entran sincronizados con la gaveta (~frame 34)
        let text_t = ((frame - 30.0) / 14.0).clamp(0.0, 1.0);
        let text_ease = 1.0 - (1.0 - text_t).powi(3);
        let amount_t = ((frame - 34.0) / 24.0).clamp(0.0, 1.0);
        let amount_ease = 1.0 - (1.0 - amount_t).powi(3);
        let shown_amount = active.opening_amount * (amount_ease as f64);

        let entity_close = cx.entity().clone();
        let entity_replay = cx.entity().clone();

        div()
            .id("cash-open-lottie-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .bg(Rgba {
                r: 0.04,
                g: 0.06,
                b: 0.11,
                a: backdrop_alpha,
            })
            // Captura clics en el fondo sin cerrar el diálogo automáticamente
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .id("cash-open-lottie-card")
                    .relative()
                    .w(px(400.0))
                    .max_w_full()
                    .pt_4()
                    .pb_6()
                    .px_6()
                    .rounded_2xl()
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .shadow_lg()
                    .items_center()
                    .gap_2()
                    .opacity(vis)
                    .mt(px((1.0 - vis) * 14.0))
                    // Botón X superior derecho para cerrar el diálogo
                    .child(
                        div()
                            .id("cash-open-close-x")
                            .absolute()
                            .top(px(14.0))
                            .right(px(14.0))
                            .size(px(32.0))
                            .rounded_lg()
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.surface_hover).border_color(p.primary))
                            .on_click(move |_, _, cx| {
                                entity_close.update(cx, |this, cx| this.start_close(cx));
                            })
                            .child(AppIcon::new(IconName::Close).size(px(15.0)).color(p.text)),
                    )
                    // Canvas GPU 100% vectorial del archivo Lottie JSON (clic para repetir)
                    .child(
                        div()
                            .id("cash-open-lottie-canvas")
                            .size(px(270.0))
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                entity_replay.update(cx, |this, cx| this.replay(cx));
                            })
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, (), window, _| {
                                        lottie.render_frame(frame, bounds, window);
                                    },
                                )
                                .size_full(),
                            ),
                    )
                    // Mensaje de confirmación + fondo inicial
                    .child(
                        v_flex()
                            .items_center()
                            .gap_1p5()
                            .opacity(text_ease)
                            .mt(px((1.0 - text_ease) * 10.0))
                            .child(
                                h_flex()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(tint_bg(ok_green, 0.14))
                                    .border_1()
                                    .border_color(tint_bg(ok_green, 0.35))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(ok_green)
                                            .child("¡CAJA APERTURADA CON ÉXITO!"),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(FONT_HEADING)
                                    .text_2xl()
                                    .font_bold()
                                    .text_color(p.text)
                                    .child(format_soles(shown_amount)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_center()
                                    .text_color(p.text_muted)
                                    .child("Fondo inicial registrado. Ya puedes empezar a vender."),
                            ),
                    ),
            )
            .into_any_element()
    }
}
