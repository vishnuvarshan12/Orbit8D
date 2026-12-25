use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    CyberCyan,
    MidnightViolet,
    SpotifyGreen,
    SunsetEmber,
    NordFrost,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [
        Self::CyberCyan,
        Self::MidnightViolet,
        Self::SpotifyGreen,
        Self::SunsetEmber,
        Self::NordFrost,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::CyberCyan => "Cyber Cyan",
            Self::MidnightViolet => "Midnight Violet",
            Self::SpotifyGreen => "Spotify Green",
            Self::SunsetEmber => "Sunset Ember",
            Self::NordFrost => "Nord Frost",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::CyberCyan => "cyber_cyan",
            Self::MidnightViolet => "midnight_violet",
            Self::SpotifyGreen => "spotify_green",
            Self::SunsetEmber => "sunset_ember",
            Self::NordFrost => "nord_frost",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "midnight_violet" => Self::MidnightViolet,
            "spotify_green" => Self::SpotifyGreen,
            "sunset_ember" => Self::SunsetEmber,
            "nord_frost" => Self::NordFrost,
            _ => Self::CyberCyan,
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::CyberCyan => ThemePalette {
                bg: Color32::from_rgb(12, 14, 20),
                card: Color32::from_rgb(19, 23, 32),
                card_border: Color32::from_rgb(38, 46, 62),
                radar_bg: Color32::from_rgb(16, 19, 26),
                radar_ring: Color32::from_rgb(42, 54, 74),
                widget_bg: Color32::from_rgb(28, 33, 45),
                widget_hover: Color32::from_rgb(38, 46, 62),
                accent: Color32::from_rgb(56, 210, 255),
                accent_btn: Color32::from_rgb(24, 148, 194),
                text_primary: Color32::from_rgb(232, 240, 252),
                text_muted: Color32::from_rgb(132, 146, 170),
            },
            Self::MidnightViolet => ThemePalette {
                bg: Color32::from_rgb(14, 11, 24),
                card: Color32::from_rgb(23, 18, 38),
                card_border: Color32::from_rgb(52, 40, 82),
                radar_bg: Color32::from_rgb(18, 14, 30),
                radar_ring: Color32::from_rgb(64, 48, 98),
                widget_bg: Color32::from_rgb(34, 27, 54),
                widget_hover: Color32::from_rgb(48, 38, 76),
                accent: Color32::from_rgb(184, 112, 255),
                accent_btn: Color32::from_rgb(124, 58, 237),
                text_primary: Color32::from_rgb(242, 236, 255),
                text_muted: Color32::from_rgb(154, 140, 184),
            },
            Self::SpotifyGreen => ThemePalette {
                bg: Color32::from_rgb(12, 14, 13),
                card: Color32::from_rgb(20, 24, 22),
                card_border: Color32::from_rgb(40, 52, 45),
                radar_bg: Color32::from_rgb(16, 19, 17),
                radar_ring: Color32::from_rgb(44, 62, 52),
                widget_bg: Color32::from_rgb(28, 35, 31),
                widget_hover: Color32::from_rgb(38, 49, 43),
                accent: Color32::from_rgb(30, 215, 96),
                accent_btn: Color32::from_rgb(22, 163, 74),
                text_primary: Color32::from_rgb(236, 248, 240),
                text_muted: Color32::from_rgb(138, 160, 146),
            },
            Self::SunsetEmber => ThemePalette {
                bg: Color32::from_rgb(20, 13, 14),
                card: Color32::from_rgb(30, 20, 22),
                card_border: Color32::from_rgb(66, 42, 46),
                radar_bg: Color32::from_rgb(24, 16, 18),
                radar_ring: Color32::from_rgb(76, 48, 52),
                widget_bg: Color32::from_rgb(42, 28, 30),
                widget_hover: Color32::from_rgb(58, 38, 40),
                accent: Color32::from_rgb(255, 138, 76),
                accent_btn: Color32::from_rgb(217, 94, 42),
                text_primary: Color32::from_rgb(252, 238, 230),
                text_muted: Color32::from_rgb(176, 144, 136),
            },
            Self::NordFrost => ThemePalette {
                bg: Color32::from_rgb(28, 34, 44),
                card: Color32::from_rgb(36, 43, 56),
                card_border: Color32::from_rgb(62, 74, 94),
                radar_bg: Color32::from_rgb(31, 37, 48),
                radar_ring: Color32::from_rgb(74, 88, 112),
                widget_bg: Color32::from_rgb(46, 54, 70),
                widget_hover: Color32::from_rgb(58, 68, 88),
                accent: Color32::from_rgb(136, 192, 208),
                accent_btn: Color32::from_rgb(94, 129, 172),
                text_primary: Color32::from_rgb(236, 239, 244),
                text_muted: Color32::from_rgb(164, 176, 196),
            },
        }
    }
}

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub bg: Color32,
    pub card: Color32,
    pub card_border: Color32,
    pub radar_bg: Color32,
    pub radar_ring: Color32,
    pub widget_bg: Color32,
    pub widget_hover: Color32,
    pub accent: Color32,
    pub accent_btn: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
}
