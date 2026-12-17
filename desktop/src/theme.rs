//! Every colour passr draws, for light and dark appearances.

use gpui_kit::{App, Global, Hsla, Window, WindowAppearance, rgb, rgba};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,

    // surfaces, back to front
    pub sidebar: Hsla,
    pub list: Hsla,
    pub detail: Hsla,
    pub card: Hsla,
    pub card_hover: Hsla,
    pub field_hover: Hsla,
    pub input: Hsla,
    pub overlay: Hsla,
    pub dialog: Hsla,

    pub border: Hsla,
    pub divider: Hsla,

    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_faint: Hsla,

    pub accent: Hsla,
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    pub selection: Hsla,
    pub selection_text: Hsla,
    pub nav_active: Hsla,
    pub hover: Hsla,

    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub warning: Hsla,
    pub success: Hsla,

    pub digit: Hsla,
    pub symbol: Hsla,

    pub toast: Hsla,
    pub toast_text: Hsla,
}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn ca(hex_rgba: u32) -> Hsla {
    rgba(hex_rgba).into()
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            sidebar: c(0x17181c),
            list: c(0x1b1c21),
            detail: c(0x1f2026),
            card: c(0x26272e),
            card_hover: c(0x2c2d35),
            field_hover: ca(0xffffff0a),
            input: c(0x15161a),
            overlay: ca(0x0000008c),
            dialog: c(0x24252c),

            border: ca(0xffffff12),
            divider: ca(0xffffff0d),

            text: c(0xececf1),
            text_muted: c(0xa1a2ad),
            text_faint: c(0x6d6e7a),

            accent: c(0x4d8dff),
            accent_text: c(0xffffff),
            accent_soft: ca(0x4d8dff2e),
            selection: c(0x2f63d6),
            selection_text: c(0xffffff),
            nav_active: ca(0xffffff14),
            hover: ca(0xffffff0b),

            danger: c(0xff5f5f),
            danger_soft: ca(0xff5f5f24),
            warning: c(0xf5a524),
            success: c(0x34c46a),

            digit: c(0x5eb1ff),
            symbol: c(0xff7aa8),

            toast: c(0xf2f2f5),
            toast_text: c(0x16171b),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            sidebar: c(0xf0f0f3),
            list: c(0xf8f8fa),
            detail: c(0xffffff),
            card: c(0xffffff),
            card_hover: c(0xf6f6f8),
            field_hover: ca(0x0000000a),
            input: c(0xffffff),
            overlay: ca(0x1c1c2340),
            dialog: c(0xffffff),

            border: ca(0x00000017),
            divider: ca(0x0000000f),

            text: c(0x18181b),
            text_muted: c(0x6b6b76),
            text_faint: c(0xa3a3ad),

            accent: c(0x2f6fec),
            accent_text: c(0xffffff),
            accent_soft: ca(0x2f6fec1f),
            selection: c(0x2f6fec),
            selection_text: c(0xffffff),
            nav_active: ca(0x00000012),
            hover: ca(0x0000000a),

            danger: c(0xe5484d),
            danger_soft: ca(0xe5484d1a),
            warning: c(0xd9860b),
            success: c(0x1f9d55),

            digit: c(0x1f6feb),
            symbol: c(0xd6336c),

            toast: c(0x1c1c21),
            toast_text: c(0xf4f4f6),
        }
    }

    pub fn for_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
        }
    }
}

impl Global for Palette {}

/// The palette for the current appearance.
pub fn palette(cx: &App) -> Palette {
    cx.try_global::<Palette>()
        .copied()
        .unwrap_or_else(Palette::dark)
}

/// Follow the window's light/dark appearance, for us and for the component
/// library (whose inputs we embed).
pub fn sync(window: &mut Window, cx: &mut App) {
    // PASSR_THEME=light|dark pins the appearance; otherwise follow the system.
    let appearance = match std::env::var("PASSR_THEME").as_deref() {
        Ok("light") => WindowAppearance::Light,
        Ok("dark") => WindowAppearance::Dark,
        _ => window.appearance(),
    };
    cx.set_global(Palette::for_appearance(appearance));
    gpui_kit::component::Theme::change(appearance, Some(window), cx);
    let p = palette(cx);
    let theme = gpui_kit::component::Theme::global_mut(cx);
    theme.accent = p.accent_soft;
    theme.ring = p.accent;
    theme.primary = p.accent;
    theme.caret = p.accent;
    theme.selection = p.accent_soft;
    theme.input = p.border;
    theme.background = p.detail;
    theme.foreground = p.text;
    theme.muted_foreground = p.text_faint;
    theme.radius = gpui_kit::px(8.);
    theme.switch = p.divider;
    theme.switch_thumb = gpui_kit::white();
    theme.slider_bar = p.accent;
    theme.slider_thumb = gpui_kit::white();
    theme.primary_foreground = p.accent_text;
    // Components read resolved tokens, not the colours: re-derive them.
    theme.tokens = gpui_kit::component::ThemeTokens::from(&theme.colors);
    gpui_kit::component::Theme::sync_base(cx);
}
