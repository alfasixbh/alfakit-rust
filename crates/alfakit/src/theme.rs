//! The panel's look: the built-in themes (`neutral`, `alfakit`, `minimal`, `soft`,
//! `corporate`, `filament`), design dimensions, fonts and colours, serialised as
//! `PanelThemeSchema` and the `colors` / `colorCss` props. The CSS itself ships with the
//! renderers (`themes.css`); the server only names what to apply.

use serde_json::{Map, Value, json};

/// A built-in theme's settings.
struct BuiltIn {
    name: &'static str,
    sidebar: &'static str,
    density: &'static str,
    radius: &'static str,
    font: &'static str,
    heading_font: Option<&'static str>,
    /// layout, nav, header, surfaces, inputs, buttons, tables.
    design: [&'static str; 7],
}

const THEMES: &[BuiltIn] = &[
    BuiltIn {
        name: "neutral",
        sidebar: "inset",
        density: "comfortable",
        radius: "0.625rem",
        font: "Instrument Sans",
        heading_font: None,
        design: ["sidebar", "soft", "plain", "bordered", "outline", "rounded", "lined"],
    },
    BuiltIn {
        name: "alfakit",
        sidebar: "floating",
        density: "comfortable",
        radius: "0.875rem",
        font: "Inter",
        heading_font: Some("Montserrat"),
        design: ["sidebar", "pill", "banner", "elevated", "filled", "pill", "minimal"],
    },
    BuiltIn {
        name: "minimal",
        sidebar: "flush",
        density: "compact",
        radius: "0.25rem",
        font: "system-ui",
        heading_font: None,
        design: ["topbar", "underline", "compact", "flat", "underline", "square", "minimal"],
    },
    BuiltIn {
        name: "soft",
        sidebar: "inset",
        density: "comfortable",
        radius: "1rem",
        font: "Nunito",
        heading_font: Some("Fraunces"),
        design: ["rail", "pill", "plain", "flat", "filled", "pill", "striped"],
    },
    BuiltIn {
        name: "corporate",
        sidebar: "flush",
        density: "compact",
        radius: "0.375rem",
        font: "IBM Plex Sans",
        heading_font: None,
        design: ["sidebar", "bar", "band", "bordered", "outline", "square", "striped"],
    },
    BuiltIn {
        name: "filament",
        sidebar: "flush",
        density: "comfortable",
        radius: "0.75rem",
        font: "Inter",
        heading_font: None,
        design: ["sidebar", "soft", "plain", "ring", "outline", "rounded", "lined"],
    },
];

const DIMENSIONS: [&str; 7] = ["layout", "nav", "header", "surfaces", "inputs", "buttons", "tables"];

const GENERIC_FONTS: &[&str] = &["system-ui", "ui-sans-serif", "ui-serif", "ui-monospace", "ui-rounded", "sans-serif", "serif", "monospace"];

/// The colour names every theme defines; other names get a `.alfakit-color-{name}` rule.
const BUILT_IN_COLORS: &[&str] = &["primary", "secondary", "success", "warning", "danger", "info", "gray"];

/// Where a font's stylesheet comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontProvider {
    #[default]
    Bunny,
    Google,
    /// The stylesheet URL given with the font.
    Local,
    /// No stylesheet (a font the system has).
    None,
}

/// The panel's theme options (`Panel::theme`, `design`, `font`, …).
#[derive(Clone, Debug, Default)]
pub struct ThemeOptions {
    pub(crate) theme: Option<String>,
    pub(crate) sidebar: Option<String>,
    pub(crate) density: Option<String>,
    pub(crate) radius: Option<String>,
    pub(crate) font: Option<(String, FontProvider, Option<String>)>,
    pub(crate) heading_font: Option<(String, FontProvider, Option<String>)>,
    pub(crate) design: Map<String, Value>,
    pub(crate) colors: Vec<(String, String)>,
}

fn built_in(name: &str) -> &'static BuiltIn {
    THEMES.iter().find(|theme| theme.name == name).unwrap_or(&THEMES[0])
}

/// The names of the built-in themes.
pub fn themes() -> impl Iterator<Item = &'static str> {
    THEMES.iter().map(|theme| theme.name)
}

fn is_generic(font: &str) -> bool {
    GENERIC_FONTS.contains(&font)
}

fn font_css(font: Option<&str>) -> Value {
    match font {
        None => Value::Null,
        Some(font) if is_generic(font) => json!(font),
        Some(font) => json!(format!("'{}'", font.replace('\'', ""))),
    }
}

fn slug(text: &str) -> String {
    let mut slug = String::new();

    for character in text.to_lowercase().chars() {
        if character.is_alphanumeric() {
            slug.push(character);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }

    slug.trim_end_matches('-').to_owned()
}

fn font_url(font: Option<&str>, provider: FontProvider, url: Option<&str>) -> Option<String> {
    let font = font.filter(|font| !is_generic(font))?;

    match provider {
        FontProvider::Bunny => Some(format!("https://fonts.bunny.net/css?family={}:400,500,600,700&display=swap", slug(font))),
        FontProvider::Google => Some(format!("https://fonts.googleapis.com/css2?family={}:wght@400;500;600;700&display=swap", font.replace(' ', "+"))),
        FontProvider::Local => url.filter(|url| url.starts_with("http://") || url.starts_with("https://") || url.starts_with('/')).map(str::to_owned),
        FontProvider::None => None,
    }
}

impl ThemeOptions {
    fn base(&self) -> &'static BuiltIn {
        built_in(self.theme.as_deref().unwrap_or("neutral"))
    }

    /// The resolved design dimensions; `top_navigation` forces the top bar layout.
    pub fn design(&self, top_navigation: bool) -> Map<String, Value> {
        let base = self.base();
        let mut design = Map::new();

        for (dimension, value) in DIMENSIONS.iter().zip(base.design) {
            design.insert((*dimension).into(), json!(value));
        }
        design.insert("mobile".into(), json!("drawer"));

        for (dimension, value) in &self.design {
            design.insert(dimension.clone(), value.clone());
        }

        if top_navigation {
            design.insert("layout".into(), json!("topbar"));
        }

        design
    }

    fn font(&self) -> (Option<String>, FontProvider, Option<String>) {
        match &self.font {
            Some((font, provider, url)) => (Some(font.clone()), *provider, url.clone()),
            None => (Some(self.base().font.to_owned()), FontProvider::Bunny, None),
        }
    }

    fn heading_font(&self) -> (Option<String>, FontProvider, Option<String>) {
        match &self.heading_font {
            Some((font, provider, url)) => (Some(font.clone()), *provider, url.clone()),
            None => (self.base().heading_font.map(str::to_owned), FontProvider::Bunny, None),
        }
    }

    /// `PanelThemeSchema`.
    pub fn schema(&self, top_navigation: bool) -> Value {
        let base = self.base();
        let (font, provider, url) = self.font();
        let (heading, heading_provider, heading_url) = self.heading_font();
        let font_url = font_url(font.as_deref(), provider, url.as_deref());
        let mut font_urls: Vec<String> = Vec::new();

        for url in [font_url.clone(), font_url_for_heading(heading.as_deref(), heading_provider, heading_url.as_deref())].into_iter().flatten() {
            if !font_urls.contains(&url) {
                font_urls.push(url);
            }
        }

        json!({
            "name": base.name,
            "attribute": base.name,
            "sidebar": self.sidebar.as_deref().unwrap_or(base.sidebar),
            "density": self.density.as_deref().unwrap_or(base.density),
            "radius": self.radius.as_deref().unwrap_or(base.radius),
            "font": font,
            "fontCss": font_css(font.as_deref()),
            "headingFontCss": font_css(heading.as_deref()),
            "fontUrl": font_url,
            "fontUrls": font_urls,
            "design": self.design(top_navigation),
            "icons": null,
        })
    }

    /// The `colors` prop: each colour, its readable `-foreground` (not for gray and
    /// secondary); `None` when the panel sets none.
    pub fn colors(&self) -> Option<Value> {
        let mut variables = Map::new();

        for (name, value) in &self.colors {
            if !valid_color_name(name) {
                continue;
            }

            let value = sanitize(value);
            variables.insert(name.clone(), json!(value));

            if !["gray", "secondary"].contains(&name.as_str())
                && let Some(foreground) = foreground(&value)
            {
                variables.insert(format!("{name}-foreground"), json!(foreground));
            }
        }

        (!variables.is_empty()).then_some(Value::Object(variables))
    }

    /// The `colorCss` prop: rules for custom colour names.
    pub fn color_css(&self) -> Option<String> {
        let rules: Vec<String> = self
            .colors
            .iter()
            .filter(|(name, _)| !BUILT_IN_COLORS.contains(&name.as_str()) && valid_color_name(name))
            .map(|(name, value)| {
                let foreground = foreground(value).unwrap_or(LIGHT);
                format!(".alfakit-color-{name}{{--alfakit-c:var(--alfakit-{name});--alfakit-c-foreground:var(--alfakit-{name}-foreground,{foreground})}}")
            })
            .collect();

        (!rules.is_empty()).then(|| rules.join("\n"))
    }
}

fn font_url_for_heading(font: Option<&str>, provider: FontProvider, url: Option<&str>) -> Option<String> {
    font_url(font, provider, url)
}

fn valid_color_name(name: &str) -> bool {
    let mut characters = name.chars();

    characters.next().is_some_and(|first| first.is_ascii_alphabetic()) && characters.all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn sanitize(value: &str) -> String {
    value.chars().filter(|character| !matches!(character, ';' | '"' | '<' | '>' | '{' | '}')).collect()
}

const LIGHT: &str = "oklch(0.985 0 0)";
const DARK: &str = "oklch(0.205 0 0)";

/// The readable text colour on `color` (PHP's `ColorContrast::foreground`).
fn foreground(color: &str) -> Option<&'static str> {
    let luminance = luminance(color)?;
    let against_light = (0.9619 + 0.05) / (luminance + 0.05);
    let against_dark = (luminance + 0.05) / (0.0187 + 0.05);

    Some(if against_dark > against_light { DARK } else { LIGHT })
}

fn luminance(color: &str) -> Option<f64> {
    let color = color.trim().to_lowercase();

    if let Some(rest) = color.strip_prefix("oklch(") {
        let number: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        let percent = rest.trim_start()[number.len()..].starts_with('%');
        let lightness = number.parse::<f64>().ok()? / if percent { 100.0 } else { 1.0 };

        return Some(lightness.powi(3).clamp(0.0, 1.0));
    }

    let [r, g, b] = rgb(&color)?;
    let channel = |value: f64| {
        let c = value / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };

    Some(0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b))
}

fn rgb(color: &str) -> Option<[f64; 3]> {
    if let Some(hex) = color.strip_prefix('#') {
        let hex: String = match hex.len() {
            3 | 4 => hex.chars().take(3).flat_map(|c| [c, c]).collect(),
            6 | 8 => hex[..6].to_owned(),
            _ => return None,
        };
        let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok().map(f64::from);

        return Some([channel(0)?, channel(2)?, channel(4)?]);
    }

    let rest = color.strip_prefix("rgba(").or_else(|| color.strip_prefix("rgb("))?;
    let parts: Vec<f64> = rest
        .split([',', ' ', ')', '/'])
        .filter(|part| !part.is_empty())
        .take(3)
        .map(|part| match part.strip_suffix('%') {
            Some(percent) => percent.parse::<f64>().map(|value| value * 2.55),
            None => part.parse::<f64>(),
        })
        .collect::<Result<_, _>>()
        .ok()?;

    (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_matches_php() {
        let schema = ThemeOptions::default().schema(false);

        assert_eq!(schema["name"], "neutral");
        assert_eq!(schema["fontUrl"], "https://fonts.bunny.net/css?family=instrument-sans:400,500,600,700&display=swap");
        assert_eq!(schema["fontCss"], "'Instrument Sans'");
        assert_eq!(foreground("#ffffff"), Some(DARK));
        assert_eq!(foreground("#1e3a8a"), Some(LIGHT));
    }
}
