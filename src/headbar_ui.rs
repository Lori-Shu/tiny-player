//! The headbar_ui module manages a subarea of the user interface
//! The subarea includes information text and a few control widgets
//! (e.g., button to input a single file, button to open the playlist window)

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64},
    },
    time::Instant,
};

use anyhow::Context;
use egui::{AtomExt, Button, Color32, CornerRadius, Image, Response, Ui, Vec2, Widget};
use egui_file_dialog::FileDialog;
use egui_tiles::{Behavior, UiResponse};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use tokio::{fs::File, io::AsyncWriteExt, runtime::Handle, sync::RwLock};
use tracing::{info, warn};
use typed_builder::TypedBuilder;

use crate::{
    DOWNLOADS_PATH, PlayerResult,
    appui::AtomicF32,
    body_ui::BodyUI,
    caption_ui::CaptionUI,
    controlbar_ui::ControlbarUI,
    internet_resource_ui::InternetResourceUI,
    playlist_ui::PlaylistUI,
    resources::{
        MAJOR_VERSION, MIDDLE_VERSION, MINOR_VERSION, PLAY_LIST_IMG, TV_IMG, UPDATE_IMG,
        VIDEO_FILE_IMG,
    },
    state_reset::StateResetter,
    tip_message_ui::{TipMessageType, UpdateStatus},
};

/// The tile tree node type used to lay out the head bar panes.
pub enum TilesTree {
    Headbar(Box<HeadbarUI>),
    Body(Box<BodyUI>),
    Caption(Box<CaptionUI>),
    Controlbar(Box<ControlbarUI>),
    Playlist(Box<PlaylistUI>),
}
/// Default [`egui_tiles::Behavior`] for the head bar tile tree.
pub struct MainBehavior {}
impl MainBehavior {
    pub fn new() -> Self {
        Self {}
    }
}
impl Behavior<TilesTree> for MainBehavior {
    fn is_container_resizable(
        &self,
        _tiles: &egui_tiles::Tiles<TilesTree>,
        _tile_id: egui_tiles::TileId,
    ) -> bool {
        true
    }
    fn gap_width(&self, _style: &egui::Style) -> f32 {
        0.0
    }
    fn pane_ui(
        &mut self,
        ui: &mut Ui,
        _tile_id: egui_tiles::TileId,
        pane: &mut TilesTree,
    ) -> UiResponse {
        match pane {
            TilesTree::Headbar(headbar) => {
                ui.add(headbar.as_mut());
            }
            TilesTree::Body(body) => {
                ui.add(body.as_mut());
            }
            TilesTree::Caption(caption) => {
                ui.add(caption.as_mut());
            }
            TilesTree::Controlbar(controlbar) => {
                ui.add(controlbar.as_mut());
            }
            TilesTree::Playlist(playlist) => {
                ui.add(playlist.as_mut());
            }
        }
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &TilesTree) -> egui::WidgetText {
        match pane {
            TilesTree::Headbar(_) => egui::WidgetText::Text("headbar".to_string()),
            TilesTree::Body(_) => egui::WidgetText::Text("body".to_string()),
            TilesTree::Caption(_) => egui::WidgetText::Text("caption".to_string()),
            TilesTree::Controlbar(_) => egui::WidgetText::Text("controlbar".to_string()),
            TilesTree::Playlist(_) => egui::WidgetText::Text("playlist".to_string()),
        }
    }
}
#[derive(TypedBuilder)]
/// The top bar: media source picker, resource browser, playlist
/// toggle and playback controls.
pub struct HeadbarUI {
    visible_num: Arc<AtomicF32>,
    open_file_dialog: FileDialog,
    state_resetter: Arc<StateResetter>,
    live_mode: Arc<AtomicBool>,
    last_fps_update_instant: Instant,
    fps_text_str: String,
    playlist_flag: Arc<AtomicBool>,
    internet_list_window_flag: Arc<AtomicBool>,
    internet_resource_ui: InternetResourceUI,
    web_client: Client,
    runtime_handle: Handle,
    tip_modal_flag: Arc<AtomicBool>,
    tip_modal_msg: Arc<RwLock<TipMessageType>>,
}
impl HeadbarUI {
    fn paint_file_btn(&mut self, ui: &mut Ui) -> PlayerResult<()> {
        let visible_num = self.visible_num.load();
        let btn_rect = Vec2::new(50.0, 50.0);
        let file_image_button = egui::Button::new(
            Image::from(VIDEO_FILE_IMG.clone())
                .tint(Color32::from_white_alpha((255.0 * visible_num) as u8))
                .atom_size(btn_rect),
        )
        .fill(egui::Color32::from_rgba_unmultiplied(
            51,
            65,
            85,
            (220.0 * visible_num) as u8,
        ))
        .corner_radius(CornerRadius::from(30));
        let file_img_btn_response = ui.add(file_image_button);
        if file_img_btn_response.clicked() {
            self.open_file_dialog.pick_file();
        }
        file_img_btn_response.on_hover_text("open a media file");
        let mut file_path = None;

        self.open_file_dialog.update(ui);
        if let Some(p) = self.open_file_dialog.take_picked() {
            info!("path selected{:#?}", p);
            file_path = Some(p.to_path_buf())
        }

        if let Some(p) = file_path {
            self.state_resetter.reset_media_input(&p);
            if let Some(p_str) = p.to_str() {
                self.live_mode
                    .store(false, std::sync::atomic::Ordering::Relaxed);
                info!("accepting file path{}", p_str);
            }
        }
        Ok(())
    }
    fn paint_frame_info_text(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut orange_color = Color32::ORANGE.to_srgba_unmultiplied();
            orange_color[3] = 100;
            let now_ins = Instant::now();
            if let Some(dur) = now_ins.checked_duration_since(self.last_fps_update_instant)
                && dur.as_secs() > 0
            {
                let fps = ui.input(|input| 1.0 / input.stable_dt.min(0.1));
                self.fps_text_str = format!("🎞️FPS:{}", fps as i32);
                self.last_fps_update_instant = now_ins;
            }
            let rich_text = egui::RichText::new(&self.fps_text_str)
                .color(Color32::from_rgba_unmultiplied(
                    orange_color[0],
                    orange_color[1],
                    orange_color[2],
                    orange_color[3],
                ))
                .size(30.0);
            let fps_button = egui::Button::new(rich_text).frame(false);
            ui.add(fps_button);

            let mut date_time_str = "🕒date-time:".to_string();
            if let Ok(formatter) = time::format_description::parse_borrowed::<3>(
                "[year]-[month]-[day] [hour]:[minute]:[second]",
            ) && let Ok(local_date_time) = time::OffsetDateTime::now_local()
                && let Ok(formatted_date_time_str) = local_date_time.format(&formatter)
            {
                date_time_str.push_str(formatted_date_time_str.as_str());
            }
            let rich_text = egui::RichText::new(date_time_str)
                .color(Color32::from_rgba_unmultiplied(
                    orange_color[0],
                    orange_color[1],
                    orange_color[2],
                    orange_color[3],
                ))
                .size(30.0);
            let date_time_button = egui::Button::new(rich_text).frame(false);

            ui.add(date_time_button);
        });
    }
    fn paint_playlist_button(&mut self, ui: &mut Ui) -> PlayerResult<()> {
        let visible_num = self.visible_num.load();
        let open_btn = Button::new(
            Image::from(PLAY_LIST_IMG.clone())
                .tint(Color32::from_white_alpha((255.0 * visible_num) as u8))
                .atom_size(Vec2::new(50.0, 50.0)),
        )
        .fill(egui::Color32::from_rgba_unmultiplied(
            51,
            65,
            85,
            (220.0 * visible_num) as u8,
        ))
        .corner_radius(CornerRadius::from(30));

        let btn_response = ui.add(open_btn);
        if btn_response.clicked() {
            self.playlist_flag
                .fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
        }
        btn_response.on_hover_text("open the playlist tile");
        let open_btn = Button::new(
            Image::from(TV_IMG.clone())
                .tint(Color32::from_white_alpha((255.0 * visible_num) as u8))
                .atom_size(Vec2::new(50.0, 50.0)),
        )
        .fill(egui::Color32::from_rgba_unmultiplied(
            51,
            65,
            85,
            (220.0 * visible_num) as u8,
        ))
        .corner_radius(CornerRadius::from(30));

        let btn_response = ui.add(open_btn);
        if btn_response.clicked() {
            self.internet_list_window_flag
                .fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
        }
        btn_response.on_hover_text("open the remote sources window");
        if self
            .internet_list_window_flag
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            ui.add(&mut self.internet_resource_ui);
        }
        Ok(())
    }
    fn paint_update_button(&self, ui: &mut Ui) {
        let visible_num = self.visible_num.load();
        let update_btn = Button::new(
            Image::from(UPDATE_IMG.clone())
                .tint(Color32::from_white_alpha((255.0 * visible_num) as u8))
                .atom_size(Vec2::new(50.0, 50.0)),
        )
        .fill(egui::Color32::from_rgba_unmultiplied(
            51,
            65,
            85,
            (220.0 * visible_num) as u8,
        ))
        .corner_radius(CornerRadius::from(30));

        let btn_response = ui.add(update_btn);
        if btn_response.clicked() {
            self.runtime_handle.spawn(Self::request_update(
                self.web_client.clone(),
                self.tip_modal_flag.clone(),
                self.tip_modal_msg.clone(),
            ));
        }
        btn_response.on_hover_text("check update");
    }
    async fn parse_version(raw: &str) -> PlayerResult<(String, String, String)> {
        let mut tag = raw.to_string();
        tag.remove(0);
        let mut dot_split = tag.split(".");
        let major = dot_split.next().context("no major version")?;
        let intermediate = dot_split.next().context("no intermediate")?;
        let mut dash_split = intermediate.split("-");
        let middle = dash_split.next().context("no intermediate version")?;
        let minor = dot_split.next().context("no minor version")?;
        Ok((major.to_string(), middle.to_string(), minor.to_string()))
    }

    async fn check_for_update(client: &Client) -> PlayerResult<()> {
        const URL: &str = "https://api.github.com/repos/Lori-Shu/tiny-player/releases/latest";
        let release = client
            .get(URL)
            .header("User-Agent", "release-checker")
            .send()
            .await?
            .error_for_status()?
            .json::<LatestRelease>()
            .await?;

        let version = Self::parse_version(&release.tag_name).await?;
        let remote_major = version.0.parse::<i32>()?;
        let remote_middle = version.1.parse::<i32>()?;
        let remote_minor = version.2.parse::<i32>()?;
        if remote_major > MAJOR_VERSION
            || (remote_major == MAJOR_VERSION && remote_middle > MIDDLE_VERSION)
            || (remote_major == MAJOR_VERSION
                && remote_middle == MIDDLE_VERSION
                && remote_minor > MINOR_VERSION)
        {
            return Ok(());
        }
        Err(anyhow::Error::msg("Already the latest!"))
    }
    async fn request_update(
        web_client: Client,
        tip_modal_flag: Arc<AtomicBool>,
        tip_modal_msg: Arc<RwLock<TipMessageType>>,
    ) -> PlayerResult<()> {
        if let Err(e) = Self::check_for_update(&web_client).await {
            warn!("{}", e);
            let mut tip_msg_type = tip_modal_msg.write().await;
            *tip_msg_type = TipMessageType::Info(e.to_string().into_boxed_str());
            tip_modal_flag.store(true, std::sync::atomic::Ordering::Relaxed);
            return Ok(());
        }
        const URL: &str = "https://github.com/Lori-Shu/tiny-player/releases/latest/download/tiny-player-setup.exe";
        info!("starting to request for installer");
        let response = web_client.get(URL).send().await?.error_for_status()?;
        info!("starting to get content_length");
        // Content-Length may be absent (e.g., chunked transfer encoding)
        let total_size = response
            .content_length()
            .context("context_length is not exist!")?;
        info!("installer file total size:{}", total_size);
        let mut downloaded = 0;

        let progress = Arc::new(AtomicU64::new(0));
        {
            let status = UpdateStatus::new(progress.clone(), total_size);
            let mut tip_msg_type = tip_modal_msg.write().await;
            *tip_msg_type = TipMessageType::UpdateStatus(Box::new(status));
            tip_modal_flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let download_file_path = if let Ok(downloads_folder_path) = DOWNLOADS_PATH.as_ref() {
            downloads_folder_path.join("tiny-player-setup.exe")
        } else {
            return Err(anyhow::Error::msg("Downloads path is not found"));
        };
        let mut file = File::create(download_file_path).await?;
        let mut stream = response.bytes_stream();

        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result?;
            file.write_all(&chunk).await?;

            downloaded += chunk.len() as u64;
            progress.store(downloaded, std::sync::atomic::Ordering::Relaxed);
        }

        file.flush().await?;
        {
            let mut tip_msg_type = tip_modal_msg.write().await;
            *tip_msg_type = TipMessageType::Info(
                "The latest installer is downloaded to the Downloads folder!"
                    .to_string()
                    .into_boxed_str(),
            );
        }
        Ok(())
    }
}
impl Widget for &mut HeadbarUI {
    fn ui(self, ui: &mut Ui) -> Response {
        self.paint_frame_info_text(ui);
        let visible_num = self.visible_num.load();
        egui::Frame::new()
            .fill(egui::Color32::from_rgba_unmultiplied(
                15,
                23,
                42,
                (220.0 * visible_num) as u8,
            ))
            .corner_radius(egui::CornerRadius::same(8))
            .shadow(egui::Shadow {
                offset: [0, -4],
                blur: 16,
                spread: 0,
                color: egui::Color32::from_black_alpha((80.0 * visible_num) as u8),
            })
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    self.paint_update_button(ui);
                    if let Err(e) = self.paint_file_btn(ui) {
                        warn!("{}", e);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if let Err(e) = self.paint_playlist_button(ui) {
                            warn!("{}", e);
                        }
                    });
                });
            });
        ui.response()
    }
}

#[derive(Deserialize)]
struct LatestRelease {
    tag_name: String,
}
