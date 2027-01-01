use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64},
};

use egui::{Label, ProgressBar, Response, RichText, Ui, Widget};
use tokio::sync::RwLock;
use tracing::warn;
/// Status of the in-app update check.
pub struct UpdateStatus {
    progress: Arc<AtomicU64>,
    total: u64,
}
impl UpdateStatus {
    pub fn new(progress: Arc<AtomicU64>, total: u64) -> Self {
        Self { progress, total }
    }
}
/// Kinds of transient tip messages shown to the user.
pub enum TipMessageType {
    Warn(Box<str>),
    Info(Box<str>),
    UpdateStatus(Box<UpdateStatus>),
}
/// Transient popup used to surface tips and update notifications.
pub struct TipMessageModal {
    tip_modal_flag: Arc<AtomicBool>,
    tip_modal_msg: Arc<RwLock<TipMessageType>>,
}
impl TipMessageModal {
    pub fn new(
        tip_modal_flag: Arc<AtomicBool>,
        tip_modal_msg: Arc<RwLock<TipMessageType>>,
    ) -> Self {
        Self {
            tip_modal_flag,
            tip_modal_msg,
        }
    }
    fn paint_update_progress(&self, ui: &mut Ui, status: &UpdateStatus) {
        let progress = status.progress.load(std::sync::atomic::Ordering::Relaxed);
        let progress_bar = ProgressBar::new(progress as f32 / status.total as f32);
        ui.add_enabled(false, progress_bar);
        ui.add(Label::new(
            RichText::new(format!(
                "{:.2}% downloading...",
                (progress as f32 / status.total as f32) * 100.0
            ))
            .size(20.0),
        ));
    }
}
impl Widget for &TipMessageModal {
    fn ui(self, ui: &mut Ui) -> Response {
        if self
            .tip_modal_flag
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            let tip_modal = egui::Modal::new(egui::Id::unique("tip message modal"));
            tip_modal.show(ui, |ui| {
                let tip_text = if let Ok(tip_modal_msg) = self.tip_modal_msg.try_read() {
                    let display_msg = match &*tip_modal_msg {
                        TipMessageType::Info(tip_modal_msg) => {
                            let mut emoji_str = String::from("✅");
                            emoji_str.push_str(tip_modal_msg);
                            emoji_str
                        }
                        TipMessageType::Warn(tip_modal_msg) => {
                            let mut emoji_str = String::from("❌");
                            emoji_str.push_str(tip_modal_msg);
                            emoji_str
                        }
                        TipMessageType::UpdateStatus(status) => {
                            self.paint_update_progress(ui, status);
                            return;
                        }
                    };
                    RichText::new(display_msg).size(20.0)
                } else {
                    warn!("try_read err msg failed");
                    return;
                };
                ui.add(egui::Label::new(tip_text));
                if ui.button("close").clicked() {
                    self.tip_modal_flag
                        .store(false, std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
        ui.response()
    }
}
