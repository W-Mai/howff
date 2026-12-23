use super::{StaticCache, pixel::Scenery, style::*};
use mirui::core::resource::ResourceManager;
use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture};
use mirui::ui::OffscreenRender;
use mirui::ui::widgets::TextAlign::Start;

pub(super) const RUNNER: &str = "howffos-runner";
const SIDE: u16 = 26;

pub(super) fn register(images: &ResourceManager<Texture<'static>>) {
    let pixels: &[u8; SIDE as usize * SIDE as usize * 4] =
        include_bytes!("../../assets/howffos-runner.rgba");
    images.add_resident(
        RUNNER,
        Texture::from_static(pixels, SIDE, SIDE, ColorFormat::RGBA8888).expect("runner texture"),
    );
}

#[compose]
pub(super) fn runner() -> Entity {
    ui! {
        Image (width: i32::from(SIDE), height: i32::from(SIDE), shrink: 0.0, src: RUNNER) [
            StaticCache,
        ]
    }
}

#[allow(dead_code, reason = "Vector-only documentation export")]
#[compose]
pub(crate) fn logo(size: i32) -> Entity {
    ui! {
        View (width: size, height: size, shrink: 0.0) [
            Scenery::Logo,
            StaticCache,
            OffscreenRender::default(),
        ]
    }
}

#[allow(dead_code, reason = "Vector-only documentation export")]
#[compose]
pub(crate) fn wordmark(color: ColorToken) -> Entity {
    ui! {
        Text (
            text: howff_menu::brand::NAME,
            width: Dimension::Content,
            height: Dimension::Content,
            min_height: i32::from(TITLE_SIZE) + LABEL_LEADING,
            shrink: 0.0,
            font: font(TITLE_SIZE),
            font_size: TITLE_SIZE,
            text_color: color,
            paragraph: super::widgets::paragraph(Start, 1)
        ) [
            FONT_PAINT,
            StaticCache,
            OffscreenRender::default(),
        ]
    }
}
