use std::sync::Arc;

use crossfire::{AsyncRx, mpsc::Array};
use egui::{AtomExt, Color32, CornerRadius, Layout, Response, RichText, Stroke, Ui, Vec2, Widget};
use typed_builder::TypedBuilder;

use crate::appui::AtomicF32;
#[derive(TypedBuilder)]
/// Renders the live transcription subtitle overlay at the bottom
/// of the playback area.
pub struct CaptionUI {
    visible_num: Arc<AtomicF32>,
    subtitle_text_receiver: AsyncRx<Array<String>>,
    subtitle_str: Option<String>,
    last_text_time: f64,
}
impl CaptionUI {
    fn paint_subtitle(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::bottom_up(egui::Align::Min), |ui| {
            while let Ok(generated_str) = self.subtitle_text_receiver.try_recv() {
                self.subtitle_str = Some(generated_str);
                self.last_text_time = ui.time();
            }
            let visible_num = self.visible_num.load();
            if let Some(subtitle_str) = &self.subtitle_str {
                let subtitle_text_button = egui::Button::new(
                    RichText::new(subtitle_str)
                        .size(35.0)
                        .color(Color32::ORANGE)
                        .atom_size(Vec2::new(ui.content_rect().width(), 35.0)),
                )
                .fill(egui::Color32::from_white_alpha((10.0 * visible_num) as u8))
                .stroke(Stroke::new(
                    1.0,
                    Color32::from_black_alpha((10.0 * visible_num) as u8),
                ))
                .corner_radius(CornerRadius::from(30));
                ui.add(subtitle_text_button);
            }
            if ui.time() - self.last_text_time > 2.0 {
                self.subtitle_str = None;
            }
        });
    }
}
impl Widget for &mut CaptionUI {
    fn ui(self, ui: &mut Ui) -> Response {
        self.paint_subtitle(ui);
        ui.response()
    }
}
