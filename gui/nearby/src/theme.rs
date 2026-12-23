use mirui::prelude::*;
use mirui::ui::theme::{Theme, ThemeInfo};
#[cfg(any(target_os = "linux", test))]
use std::path::Path;

#[cfg(target_os = "linux")]
pub const SETTINGS: &str = howff_platform::arkos::application::THEME.as_str();

pub(crate) mod actor {
    use mirui::prelude::ColorToken;

    pub const HOST: ColorToken = ColorToken::custom("actor-host");
    pub const HOST_LIGHT: ColorToken = ColorToken::custom("actor-host-light");
    pub const GUEST: ColorToken = ColorToken::custom("actor-guest");
    pub const GUEST_LIGHT: ColorToken = ColorToken::custom("actor-guest-light");
    pub const SKIN: ColorToken = ColorToken::custom("actor-skin");
    pub const BOOTS: ColorToken = ColorToken::custom("actor-boots");
    pub const PACK: ColorToken = ColorToken::custom("actor-pack");

    // Player identity colors stay consistent across palettes.
    pub const COLORS: [(ColorToken, u32); 7] = [
        (HOST, 0xdb603d),
        (HOST_LIGHT, 0xffad68),
        (GUEST, 0x6477cf),
        (GUEST_LIGHT, 0xb5c7ff),
        (SKIN, 0xffe0aa),
        (BOOTS, 0x302b38),
        (PACK, 0xf4c85f),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Palette {
    #[default]
    Forest,
    Sunset,
    Night,
}

impl Palette {
    pub fn label(self) -> &'static str {
        match self {
            Self::Forest => "浅色",
            Self::Sunset => "暖色",
            Self::Night => "深色",
        }
    }
    pub const ALL: [Self; 3] = [Self::Forest, Self::Sunset, Self::Night];

    pub fn id(self) -> &'static str {
        match self {
            Self::Forest => "forest",
            Self::Sunset => "sunset",
            Self::Night => "night",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|theme| theme.id() == value.trim())
    }

    #[cfg(any(target_os = "linux", test))]
    pub fn next(self) -> Self {
        match self {
            Self::Forest => Self::Sunset,
            Self::Sunset => Self::Night,
            Self::Night => Self::Forest,
        }
    }

    #[cfg(any(target_os = "linux", test))]
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|value| Self::parse(&value))
            .unwrap_or_default()
    }

    #[cfg(any(target_os = "linux", test))]
    pub fn save(self, path: &Path) -> std::io::Result<()> {
        use std::io::Write;
        let temporary = path.with_extension("tmp");
        let mut file = std::fs::File::create(&temporary)?;
        writeln!(file, "{}", self.id())?;
        file.sync_all()?;
        std::fs::rename(temporary, path)?;
        if let Some(parent) = path.parent() {
            std::fs::File::open(parent)?.sync_all()?;
        }
        Ok(())
    }

    pub fn theme(self) -> Theme {
        use ColorToken::*;
        let values = match self {
            Self::Forest => [
                0xeeeae1, 0x202124, 0xe85d38, 0xe2ddd1, 0xbbb6aa, 0x68665e, 0xe85d38, 0xad573b,
                0xd8d1bf, 0xaca594, 0x25272a, 0x171819,
            ],
            Self::Sunset => [
                0x301d31, 0xffefdb, 0xffae66, 0x513045, 0x896078, 0xe3b9b7, 0xffb367, 0xdc7253,
                0x743955, 0x99536a, 0x231528, 0x28172b,
            ],
            Self::Night => [
                0x161b27, 0xf1ecdf, 0xff8855, 0x292f3d, 0x505969, 0xbcc6d3, 0xff8c63, 0xde8760,
                0x414145, 0x646268, 0x151719, 0x202226,
            ],
        };
        let tokens = [
            Surface,
            OnSurface,
            Primary,
            SurfaceVariant,
            Outline,
            OnSurfaceVariant,
            ColorToken::custom("gold"),
            ColorToken::custom("clay"),
            ColorToken::custom("sky"),
            ColorToken::custom("hill"),
            ColorToken::custom("deep"),
            OnPrimary,
        ];
        let mut theme = Theme::light().with_info(ThemeInfo::new(self.id(), self.id(), ""));
        for (token, rgb) in tokens.into_iter().zip(values).chain(actor::COLORS) {
            theme.set(
                token,
                Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
            );
        }
        theme.set(ColorToken::custom("header-text"), theme.resolve(OnSurface));
        theme.set(
            ColorToken::custom("header-detail"),
            theme.resolve(OnSurfaceVariant),
        );
        let dialog = match self {
            Self::Forest => [0xf4f0e7, 0x665f52],
            Self::Sunset => [0x41283b, 0x1e1020],
            Self::Night => [0x2b2d30, 0x151719],
        };
        for (name, rgb) in ["dialog-surface", "dialog-shadow"].into_iter().zip(dialog) {
            theme.set(
                ColorToken::custom(name),
                Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
            );
        }
        let material = match self {
            Self::Forest => [0x303236, 0x121315, 0x414247, 0xf8f2e5],
            Self::Sunset => [0x4a3f32, 0x282016, 0x645441, 0xfff4dc],
            Self::Night => [0x45474b, 0x111315, 0x626469, 0xf1ecdf],
        };
        for (name, rgb) in ["shell", "shell-edge", "shell-face", "shell-text"]
            .into_iter()
            .zip(material)
        {
            theme.set(
                ColorToken::custom(name),
                Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
            );
        }
        let [
            body,
            rim,
            recess,
            trim,
            ticket,
            ink,
            shadow,
            ridge,
            shore,
            sun,
        ] = match self {
            Self::Forest => [
                0xd4c9b7, 0xfff8e9, 0x716050, 0xffc061, 0xe7decc, 0x342d26, 0x574432, 0xdcd4c2,
                0xc7bba6, 0xe7a660,
            ],
            Self::Sunset => [
                0x653d51, 0xbb7883, 0x261627, 0xffc174, 0x482738, 0xffecda, 0x140b1b, 0x854057,
                0x532c48, 0xffb264,
            ],
            Self::Night => [
                0x414854, 0x818b98, 0x11151e, 0xf6c080, 0x292e38, 0xeee9df, 0x060810, 0x28344d,
                0x202837, 0xe9dfba,
            ],
        };
        let opacity = if self == Self::Forest { 84 } else { 170 };
        for (token, rgb, alpha) in [
            ("cartridge-body", body, 255),
            ("cartridge-rim", rim, 255),
            ("cartridge-recess", recess, 255),
            ("cartridge-trim", trim, 255),
            ("ticket", ticket, 255),
            ("ticket-text", ink, 255),
            ("ridge", ridge, 255),
            ("shore", shore, 255),
            ("sun", sun, 255),
            ("cartridge-shadow", shadow, opacity),
            ("cartridge-penumbra", shadow, opacity / 2),
        ] {
            theme.set(
                ColorToken::custom(token),
                Color::rgba((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha),
            );
        }
        theme
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_foregrounds_have_readable_contrast_in_every_palette() {
        fn luminance(color: Color) -> f64 {
            let linear = |channel: u8| {
                let value = f64::from(channel) / 255.0;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            linear(color.r) * 0.2126 + linear(color.g) * 0.7152 + linear(color.b) * 0.0722
        }
        for palette in Palette::ALL {
            let theme = palette.theme();
            for (foreground, background) in [
                (ColorToken::OnPrimary, ColorToken::Primary),
                (ColorToken::OnSurface, ColorToken::SurfaceVariant),
            ] {
                let a = luminance(theme.resolve(foreground));
                let b = luminance(theme.resolve(background));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(
                    ratio >= 4.5,
                    "{palette:?}: {foreground:?} on {background:?} has contrast {ratio}"
                );
            }
        }
    }

    #[test]
    fn preferences_round_trip_and_unknown_values_use_default() {
        let path = std::env::temp_dir().join(format!("nearby-theme-{}", std::process::id()));
        assert_eq!(Palette::load(&path), Palette::Forest);
        for palette in Palette::ALL {
            palette.save(&path).unwrap();
            assert_eq!(Palette::load(&path), palette);
        }
        std::fs::write(&path, "unknown").unwrap();
        assert_eq!(Palette::load(&path), Palette::Forest);
        std::fs::remove_file(path).unwrap();
    }
}
