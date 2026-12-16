//! A panel: its path, brand, look, navigation, pages, resources, authentication and
//! languages. An application may have several (`/admin`, `/team`); each registers its own
//! routes with [`Panel::routes`].
//!
//! [`Panel::shared`] builds the `alfakit` page prop (`PanelSchema`), the same JSON as PHP's
//! `Panel::getSharedInertiaSchema()` (`tests/fixtures/panel`).

use std::marker::PhantomData;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use serde_json::{Map, Value, json};

use crate::auth::AuthOptions;
use crate::component::put;
use crate::i18n::Translator;
use crate::localization::{Locale, Localization, SwitcherPosition};
use crate::navigation::{self, MenuItem, NavigationGroup, NavigationItem};
use crate::pages::{Dashboard, Page};
use crate::resource::{Ability, Resource};
use crate::scope::{PanelUser, Scope};
use crate::theme::{FontProvider, ThemeOptions};
use crate::widgets::Widget;

/// What a panel shows of a user: implement it for the application's user model.
pub trait HasPanelUser: Authenticatable {
    fn panel_user(&self) -> PanelUser;

    /// The `notifiable_type` of the user's database notifications (Laravel's morph class).
    fn notifiable_type() -> String {
        crate::notifications::database::DEFAULT_NOTIFIABLE_TYPE.to_owned()
    }
}

/// Where toasts appear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastPosition {
    TopStart,
    TopCenter,
    #[default]
    TopEnd,
    BottomStart,
    BottomCenter,
    BottomEnd,
}

impl ToastPosition {
    fn as_str(self) -> &'static str {
        match self {
            Self::TopStart => "top-start",
            Self::TopCenter => "top-center",
            Self::TopEnd => "top-end",
            Self::BottomStart => "bottom-start",
            Self::BottomCenter => "bottom-center",
            Self::BottomEnd => "bottom-end",
        }
    }
}

/// Files larger than this are uploaded in chunks (PHP's `alfakit.uploads.chunk_size` default).
const UPLOAD_CHUNK_SIZE: u64 = 5 * 1024 * 1024;

const CREDIT_LOGO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 608 453" aria-hidden="true" focusable="false"><g fill="currentColor" ><g id="simplified-emblem" transform="translate(64 64) scale(1)"><path d="M402 0 H460 L358 105 C429 101 478 145 478 208 C478 274 431 321 377 323 C357 325 343 322 335 314 C328 306 323 294 316 281 L259 174 C244 145 226 110 204 94 C185 80 162 75 140 78 C118 80 99 89 83 103 C59 122 46 148 44 176 C40 211 56 246 90 265 C126 286 171 283 205 257 C225 240 245 217 260 196 L284 239 C265 259 244 283 223 298 C180 329 113 331 65 305 C24 282 2 239 0 199 C-2 155 17 116 47 85 C87 43 132 25 174 34 C233 45 268 85 294 135 L371 277 C409 272 433 245 431 214 C430 177 405 149 369 150 C351 149 338 155 325 166 L294 111 L381 12 C387 4 392 0 402 0 Z"/></g></g></svg>"#;

/// A panel definition. Built once at boot; every request reads it (no request state here).
pub struct Panel<U: HasPanelUser> {
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) brand: Option<String>,
    pub(crate) brand_logo: Option<String>,
    pub(crate) dark_mode_brand_logo: Option<String>,
    pub(crate) brand_logo_height: Option<String>,
    pub(crate) favicon: Option<String>,
    pub(crate) resources: Vec<Arc<dyn Resource>>,
    pub(crate) pages: Vec<Arc<dyn Page>>,
    pub(crate) dashboard: Option<Arc<Dashboard>>,
    pub(crate) root_view: String,
    pub(crate) login_url: Option<String>,
    /// The bell's polling interval when database notifications are on.
    pub(crate) database_notifications: Option<String>,
    pub(crate) auth: AuthOptions<U>,
    pub(crate) theme: ThemeOptions,
    pub(crate) dark_mode: bool,
    pub(crate) dark_mode_forced: bool,
    pub(crate) default_theme_mode: Option<&'static str>,
    pub(crate) theme_switcher: bool,
    pub(crate) topbar: bool,
    pub(crate) top_navigation: bool,
    pub(crate) sidebar_collapsible_on_desktop: bool,
    pub(crate) sidebar_fully_collapsible_on_desktop: bool,
    pub(crate) sidebar_width: Option<String>,
    pub(crate) collapsed_sidebar_width: Option<String>,
    pub(crate) max_content_width: Option<String>,
    pub(crate) simple_page_max_content_width: Option<String>,
    pub(crate) breadcrumbs: bool,
    pub(crate) unsaved_changes_alerts: bool,
    pub(crate) request_timeout: Option<u32>,
    pub(crate) spa: bool,
    pub(crate) spa_url_exceptions: Vec<String>,
    pub(crate) navigation: bool,
    pub(crate) navigation_groups: Vec<NavigationGroup>,
    pub(crate) navigation_items: Vec<NavigationItem>,
    pub(crate) collapsible_navigation_groups: bool,
    pub(crate) user_menu: bool,
    pub(crate) user_menu_in_topbar: bool,
    pub(crate) user_menu_items: Vec<MenuItem>,
    pub(crate) global_search: bool,
    pub(crate) global_search_key_bindings: Vec<String>,
    pub(crate) global_search_debounce: Option<u32>,
    pub(crate) global_search_suffix: Option<String>,
    pub(crate) global_search_key_binding_suffix: bool,
    pub(crate) global_search_in_sidebar: bool,
    pub(crate) command_palette: Option<bool>,
    pub(crate) recent_records: u32,
    pub(crate) keyboard_shortcuts: bool,
    pub(crate) error_notifications: bool,
    pub(crate) credit: bool,
    pub(crate) credit_url: String,
    pub(crate) toast_position: ToastPosition,
    pub(crate) localization: Localization,
    pub(crate) slots: Vec<(String, SlotHtml)>,
    user: PhantomData<fn() -> U>,
}

/// HTML for a named slot, built for each visit; `None` leaves the slot empty on that visit.
pub(crate) type SlotHtml = Arc<dyn Fn(&Visit) -> Option<String> + Send + Sync>;

/// Whether each page and resource of a panel, in order, may be opened (for the navigation).
#[derive(Default)]
struct NavigationAccess {
    pages: Vec<bool>,
    resources: Vec<bool>,
}

/// What the `alfakit` prop is built for: the request's user, language and path.
#[derive(Clone, Debug)]
pub struct Visit {
    pub user: Option<PanelUser>,
    pub locale: Locale,
    /// The request path (`/admin/posts`), for the active navigation item.
    pub path: String,
    pub csrf: String,
}

impl Visit {
    /// The translator of the visit's language.
    pub fn translator(&self) -> Translator {
        Translator::new(self.locale.code())
    }
}

/// The application name and debug flag, from Laravel's configuration when there is one.
pub(crate) fn app_config() -> (String, bool) {
    laravel::context::Context::current().map_or_else(
        || ("Laravel".to_owned(), false),
        |_| {
            let config = laravel::config();
            (config.app.name.clone(), config.app.debug)
        },
    )
}

impl<U: HasPanelUser> Panel<U> {
    /// A panel with this id; its path is the id until [`Panel::path`] changes it.
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();

        Self {
            path: id.clone(),
            id,
            brand: None,
            brand_logo: None,
            dark_mode_brand_logo: None,
            brand_logo_height: None,
            favicon: None,
            resources: Vec::new(),
            pages: Vec::new(),
            dashboard: Some(Arc::new(Dashboard::new())),
            root_view: "app".into(),
            login_url: None,
            database_notifications: None,
            auth: AuthOptions::default(),
            theme: ThemeOptions::default(),
            dark_mode: true,
            dark_mode_forced: false,
            default_theme_mode: None,
            theme_switcher: true,
            topbar: true,
            top_navigation: false,
            sidebar_collapsible_on_desktop: true,
            sidebar_fully_collapsible_on_desktop: false,
            sidebar_width: None,
            collapsed_sidebar_width: None,
            max_content_width: None,
            simple_page_max_content_width: None,
            breadcrumbs: true,
            unsaved_changes_alerts: false,
            request_timeout: None,
            spa: true,
            spa_url_exceptions: Vec::new(),
            navigation: true,
            navigation_groups: Vec::new(),
            navigation_items: Vec::new(),
            collapsible_navigation_groups: true,
            user_menu: true,
            user_menu_in_topbar: false,
            user_menu_items: Vec::new(),
            global_search: true,
            global_search_key_bindings: vec!["mod+k".into()],
            global_search_debounce: None,
            global_search_suffix: None,
            global_search_key_binding_suffix: true,
            global_search_in_sidebar: false,
            command_palette: None,
            recent_records: 5,
            keyboard_shortcuts: true,
            error_notifications: true,
            credit: true,
            credit_url: "https://alfasixbh.com".into(),
            toast_position: ToastPosition::TopEnd,
            localization: Localization::default(),
            slots: Vec::new(),
            user: PhantomData,
        }
    }

    // ------------------------------------------------------------ identity and brand

    /// The URL prefix (`admin` → `/admin`).
    #[must_use]
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into().trim_matches('/').to_owned();
        self
    }

    /// The brand name (default: `APP_NAME`). Same as [`Panel::brand_name`].
    #[must_use]
    pub fn brand(self, brand: impl Into<String>) -> Self {
        self.brand_name(brand)
    }

    /// The name in the sidebar and the browser tab.
    #[must_use]
    pub fn brand_name(mut self, brand: impl Into<String>) -> Self {
        self.brand = Some(brand.into());
        self
    }

    /// A logo URL shown instead of the brand name.
    #[must_use]
    pub fn brand_logo(mut self, url: impl Into<String>) -> Self {
        self.brand_logo = Some(url.into());
        self
    }

    /// The logo in dark mode.
    #[must_use]
    pub fn dark_mode_brand_logo(mut self, url: impl Into<String>) -> Self {
        self.dark_mode_brand_logo = Some(url.into());
        self
    }

    /// A CSS height: `2rem`.
    #[must_use]
    pub fn brand_logo_height(mut self, height: impl Into<String>) -> Self {
        self.brand_logo_height = Some(height.into());
        self
    }

    /// The favicon URL.
    #[must_use]
    pub fn favicon(mut self, url: impl Into<String>) -> Self {
        self.favicon = Some(url.into());
        self
    }

    /// The footer credit (on by default).
    #[must_use]
    pub fn credit(mut self, condition: bool) -> Self {
        self.credit = condition;
        self
    }

    /// Where the footer credit links to.
    #[must_use]
    pub fn credit_url(mut self, url: impl Into<String>) -> Self {
        self.credit_url = url.into();
        self
    }

    /// HTML in one of the renderers' named slots (`auth.login.form.before`, `sidebar.footer`,
    /// `topbar.end`…), as PHP's `Panel::slot()` with a view: `html` runs for each page the panel
    /// renders and gets the visit (user, language, path); `None` leaves the slot empty. The
    /// HTML is not escaped: escape what users typed.
    #[must_use]
    pub fn slot(mut self, name: impl Into<String>, html: impl Fn(&Visit) -> Option<String> + Send + Sync + 'static) -> Self {
        self.slots.push((name.into(), Arc::new(html)));
        self
    }

    // ------------------------------------------------------------ content

    /// Adds a resource (its list, create and edit pages and navigation item).
    #[must_use]
    pub fn resource(mut self, resource: impl Resource) -> Self {
        self.resources.push(Arc::new(resource));
        self
    }

    /// A custom page at `/{panel}/{slug}`.
    #[must_use]
    pub fn page(mut self, page: impl Page) -> Self {
        self.pages.push(Arc::new(page));
        self
    }

    /// The dashboard at the panel's root (on by default, empty until given content).
    #[must_use]
    pub fn dashboard(mut self, dashboard: Dashboard) -> Self {
        self.dashboard = Some(Arc::new(dashboard));
        self
    }

    /// No dashboard: the panel's root opens the first resource.
    #[must_use]
    pub fn without_dashboard(mut self) -> Self {
        self.dashboard = None;
        self
    }

    /// The view the panel's pages render in on a first visit (default `app`): it must load the
    /// frontend entry that calls `createAlfakit()`.
    #[must_use]
    pub fn root_view(mut self, view: impl Into<String>) -> Self {
        self.root_view = view.into();
        self
    }

    // ------------------------------------------------------------ look

    /// A built-in theme: `neutral` (default), `alfakit`, `minimal`, `soft`, `corporate`,
    /// `filament`.
    #[must_use]
    pub fn theme(mut self, theme: impl Into<String>) -> Self {
        self.theme.theme = Some(theme.into());
        self
    }

    /// Widgets of the dashboard (a default dashboard when none is set).
    #[must_use]
    pub fn widgets(mut self, widgets: Vec<Arc<dyn Widget>>) -> Self {
        let dashboard = self.dashboard.as_deref().cloned().unwrap_or_default().widgets(widgets);
        self.dashboard = Some(Arc::new(dashboard));
        self
    }

    /// Shows the bell with the user's database notifications, refreshed every 30 seconds
    /// (create the table with [`notifications::database::create_table`](crate::notifications::database::create_table)).
    #[must_use]
    pub fn database_notifications(self) -> Self {
        self.database_notifications_polling("30s")
    }

    /// The bell, refreshed at an interval (`30s`, `2m`).
    #[must_use]
    pub fn database_notifications_polling(mut self, interval: impl Into<String>) -> Self {
        self.database_notifications = Some(interval.into());
        self
    }

    /// One design dimension: `layout` (`sidebar`, `topbar`, `rail`), `nav`, `header`,
    /// `surfaces`, `inputs`, `buttons`, `tables`, `mobile`.
    #[must_use]
    pub fn design(mut self, dimension: &str, value: impl Into<String>) -> Self {
        self.theme.design.insert(dimension.to_owned(), Value::String(value.into()));
        self
    }

    /// `sidebar`, `topbar` or `rail`.
    #[must_use]
    pub fn layout(self, layout: impl Into<String>) -> Self {
        self.design("layout", layout)
    }

    /// `inset`, `floating` or `flush`.
    #[must_use]
    pub fn sidebar_variant(mut self, variant: impl Into<String>) -> Self {
        self.theme.sidebar = Some(variant.into());
        self
    }

    /// `comfortable` or `compact`.
    #[must_use]
    pub fn density(mut self, density: impl Into<String>) -> Self {
        self.theme.density = Some(density.into());
        self
    }

    /// The base corner radius (`0.625rem`).
    #[must_use]
    pub fn radius(mut self, radius: impl Into<String>) -> Self {
        self.theme.radius = Some(radius.into());
        self
    }

    /// The text font, from Bunny Fonts by default.
    #[must_use]
    pub fn font(mut self, family: impl Into<String>, provider: FontProvider, stylesheet_url: Option<&str>) -> Self {
        self.theme.font = Some((family.into(), provider, stylesheet_url.map(str::to_owned)));
        self
    }

    /// The font of headings (default: the theme's, or the text font).
    #[must_use]
    pub fn heading_font(mut self, family: impl Into<String>, provider: FontProvider, stylesheet_url: Option<&str>) -> Self {
        self.theme.heading_font = Some((family.into(), provider, stylesheet_url.map(str::to_owned)));
        self
    }

    /// Colours by name (`primary`, `danger`, or names of your own), as CSS colours:
    /// `colors([("primary", "#4f46e5")])`.
    #[must_use]
    pub fn colors<'a>(mut self, colors: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        for (name, value) in colors {
            self.theme.colors.retain(|(existing, _)| existing != name);
            self.theme.colors.push((name.to_owned(), value.to_owned()));
        }
        self
    }

    /// Dark mode on (default) or off; `forced` always uses it.
    #[must_use]
    pub fn dark_mode(mut self, enabled: bool, forced: bool) -> Self {
        self.dark_mode = enabled;
        self.dark_mode_forced = forced;
        self
    }

    /// `light` or `dark` (default: the system's).
    #[must_use]
    pub fn default_theme_mode(mut self, mode: &'static str) -> Self {
        self.default_theme_mode = Some(mode).filter(|mode| matches!(*mode, "light" | "dark"));
        self
    }

    /// `false`: no light/dark switcher; the default mode always applies.
    #[must_use]
    pub fn theme_switcher(mut self, condition: bool) -> Self {
        self.theme_switcher = condition;
        self
    }

    /// `false`: sidebar layouts render no top bar.
    #[must_use]
    pub fn topbar(mut self, condition: bool) -> Self {
        self.topbar = condition;
        self
    }

    /// Navigation across the top instead of a sidebar.
    #[must_use]
    pub fn top_navigation(mut self, condition: bool) -> Self {
        self.top_navigation = condition;
        self
    }

    /// Whether the sidebar collapses to icons on desktop (on).
    #[must_use]
    pub fn sidebar_collapsible_on_desktop(mut self, condition: bool) -> Self {
        self.sidebar_collapsible_on_desktop = condition;
        self
    }

    /// Whether the sidebar hides completely on desktop.
    #[must_use]
    pub fn sidebar_fully_collapsible_on_desktop(mut self, condition: bool) -> Self {
        self.sidebar_fully_collapsible_on_desktop = condition;
        self
    }

    /// CSS lengths for the open sidebar (`16rem`).
    #[must_use]
    pub fn sidebar_width(mut self, width: impl Into<String>) -> Self {
        self.sidebar_width = sanitize_length(&width.into());
        self
    }

    /// The CSS width of the icon-only sidebar.
    #[must_use]
    pub fn collapsed_sidebar_width(mut self, width: impl Into<String>) -> Self {
        self.collapsed_sidebar_width = sanitize_length(&width.into());
        self
    }

    /// `7xl`, `full`, `screen-2xl`…
    #[must_use]
    pub fn max_content_width(mut self, width: impl Into<String>) -> Self {
        self.max_content_width = Some(width.into());
        self
    }

    /// Max width of the sign-in, registration and password pages.
    #[must_use]
    pub fn simple_page_max_content_width(mut self, width: impl Into<String>) -> Self {
        self.simple_page_max_content_width = Some(width.into());
        self
    }

    /// Breadcrumbs above page headings (on).
    #[must_use]
    pub fn breadcrumbs(mut self, condition: bool) -> Self {
        self.breadcrumbs = condition;
        self
    }

    /// Warn before leaving a form with unsaved changes.
    #[must_use]
    pub fn unsaved_changes_alerts(mut self, condition: bool) -> Self {
        self.unsaved_changes_alerts = condition;
        self
    }

    /// Seconds a background request may take before it is given up.
    #[must_use]
    pub fn request_timeout(mut self, seconds: u32) -> Self {
        self.request_timeout = Some(seconds);
        self
    }

    /// `false`: every link loads a full page.
    #[must_use]
    pub fn spa(mut self, condition: bool) -> Self {
        self.spa = condition;
        self
    }

    /// URL patterns (`*` wildcard) that load with a full page request.
    #[must_use]
    pub fn spa_url_exceptions(mut self, patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.spa_url_exceptions = patterns.into_iter().map(Into::into).collect();
        self
    }

    /// Where toasts appear (top end by default).
    #[must_use]
    pub fn toast_position(mut self, position: ToastPosition) -> Self {
        self.toast_position = position;
        self
    }

    /// Error toasts instead of Inertia's error modal (on by default, off with `APP_DEBUG`).
    #[must_use]
    pub fn error_notifications(mut self, condition: bool) -> Self {
        self.error_notifications = condition;
        self
    }

    // ------------------------------------------------------------ navigation

    /// `false` hides the navigation.
    #[must_use]
    pub fn navigation(mut self, condition: bool) -> Self {
        self.navigation = condition;
        self
    }

    /// The order (and icons, collapsing) of navigation groups.
    #[must_use]
    pub fn navigation_groups(mut self, groups: impl IntoIterator<Item = impl Into<NavigationGroup>>) -> Self {
        self.navigation_groups = groups.into_iter().map(Into::into).collect();
        self
    }

    /// Links of your own in the navigation.
    #[must_use]
    pub fn navigation_items(mut self, items: impl IntoIterator<Item = NavigationItem>) -> Self {
        self.navigation_items.extend(items);
        self
    }

    /// `false`: navigation groups never collapse.
    #[must_use]
    pub fn collapsible_navigation_groups(mut self, condition: bool) -> Self {
        self.collapsible_navigation_groups = condition;
        self
    }

    /// The user menu (on by default); `in_topbar` moves it from the sidebar footer to the top bar.
    #[must_use]
    pub fn user_menu(mut self, condition: bool, in_topbar: bool) -> Self {
        self.user_menu = condition;
        self.user_menu_in_topbar = in_topbar;
        self
    }

    /// Links of your own in the user menu.
    #[must_use]
    pub fn user_menu_items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.user_menu_items.extend(items);
        self
    }

    // ------------------------------------------------------------ search and shortcuts

    /// Global search over the resources' searchable attributes (on by default).
    #[must_use]
    pub fn global_search(mut self, condition: bool) -> Self {
        self.global_search = condition;
        self
    }

    /// The keys that open global search (`mod+k`).
    #[must_use]
    pub fn global_search_key_bindings(mut self, bindings: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.global_search_key_bindings = bindings.into_iter().map(Into::into).collect();
        self
    }

    /// Milliseconds to wait after typing (renderers default to 250).
    #[must_use]
    pub fn global_search_debounce(mut self, milliseconds: u32) -> Self {
        self.global_search_debounce = Some(milliseconds);
        self
    }

    /// Text at the end of the search field instead of the key hint.
    #[must_use]
    pub fn global_search_field_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.global_search_suffix = Some(suffix.into());
        self
    }

    /// `false`: no key binding hint in the search field.
    #[must_use]
    pub fn global_search_field_key_binding_suffix(mut self, condition: bool) -> Self {
        self.global_search_key_binding_suffix = condition;
        self
    }

    /// Sidebar layouts show the search field in the sidebar header.
    #[must_use]
    pub fn global_search_in_sidebar(mut self, condition: bool) -> Self {
        self.global_search_in_sidebar = condition;
        self
    }

    /// The command palette (default: on when global search is).
    #[must_use]
    pub fn command_palette(mut self, condition: bool) -> Self {
        self.command_palette = Some(condition);
        self
    }

    /// Recent records in the command palette (0 turns them off; at most 20).
    #[must_use]
    pub fn recent_records(mut self, limit: u32) -> Self {
        self.recent_records = limit.min(20);
        self
    }

    /// Keyboard shortcuts (on), and whether users may change them.
    ///
    /// Changing shortcuts (per-user overrides, PHP's `shortcuts` endpoint) is not ported yet:
    /// `customizable` is kept for the API and the panel sends the shortcuts as not customizable.
    #[must_use]
    pub fn keyboard_shortcuts(mut self, condition: bool, customizable: bool) -> Self {
        self.keyboard_shortcuts = condition;
        let _ = customizable;
        self
    }

    // ------------------------------------------------------------ localization

    /// The panel's languages: `locales(["en", "ar"])` (labels, directions and the first day
    /// of the week come from the language), or [`Locale`]s for custom labels.
    #[must_use]
    pub fn locales<L: Into<Locale>>(mut self, locales: impl IntoIterator<Item = L>) -> Self {
        self.localization.locales = locales.into_iter().map(Into::into).collect();
        self
    }

    /// The language used until the user or the browser picks one.
    #[must_use]
    pub fn default_locale(mut self, code: impl Into<String>) -> Self {
        self.localization.default_locale = Some(code.into());
        self
    }

    /// The language switcher (default: on with more than one language).
    #[must_use]
    pub fn locale_switcher(mut self, condition: bool) -> Self {
        self.localization.switcher = Some(condition);
        self
    }

    /// Where the language switcher shows (the user menu by default).
    #[must_use]
    pub fn language_switcher(mut self, position: SwitcherPosition) -> Self {
        self.localization.switcher_position = position;
        self
    }

    /// Pick the language from the browser's `Accept-Language` until the user picks one (on).
    #[must_use]
    pub fn detect_browser_locale(mut self, condition: bool) -> Self {
        self.localization.detect_browser_locale = condition;
        self
    }

    /// ISO 4217 currency for money columns and fields (`USD`).
    #[must_use]
    pub fn currency(mut self, currency: impl Into<String>) -> Self {
        self.localization.currency = currency.into().to_uppercase();
        self
    }

    /// The time zone dates are shown in (`UTC`).
    #[must_use]
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        self.localization.timezone = timezone.into();
        self
    }

    // ------------------------------------------------------------ reading

    /// The panel's id (route names, context tokens).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The resource with this slug.
    pub fn find(&self, slug: &str) -> Option<&Arc<dyn Resource>> {
        self.resources.iter().find(|resource| resource.slug() == slug)
    }

    /// The custom page with this slug.
    pub fn find_page(&self, slug: &str) -> Option<&Arc<dyn Page>> {
        self.pages.iter().find(|page| page.slug() == slug)
    }

    /// Checks that every resource and page can be reached; [`Panel::routes`] panics with the
    /// error. Resources and pages are found by their slug, so one that shares a slug with
    /// another would silently never be reached: two resources (a nested one included) with one
    /// slug, a custom page on a resource's URL, two pages with one slug, a nested resource on
    /// its parent's edit page (`edit`), and a nested resource whose parent the panel doesn't
    /// have (or is nested itself).
    ///
    /// # Errors
    ///
    /// Says which resources or pages collide and on which path.
    pub fn validate(&self) -> Result<(), String> {
        let path = |rest: &str| format!("/{}", format!("{}/{rest}", self.path).trim_matches('/'));
        let advice = "Give one of them another slug().";
        let place = |resource: &Arc<dyn Resource>| match resource.parent() {
            Some(parent) => format!("the resource [{}] nested under [{}]", resource.slug(), parent.resource),
            None => format!("the resource [{}]", resource.slug()),
        };

        for (index, resource) in self.resources.iter().enumerate() {
            let slug = resource.slug();

            if let Some(other) = self.resources[..index].iter().find(|other| other.slug() == slug) {
                return Err(format!(
                    "{} and {} both use the slug [{slug}] on the [{}] panel: its pages, endpoints and nested routes find a resource by its slug, so one of them could not be reached. {advice}",
                    place(other),
                    place(resource),
                    self.id
                ));
            }

            match resource.parent() {
                None => {
                    if self.pages.iter().any(|page| page.slug() == slug) {
                        return Err(format!("the page [{slug}] and the resource [{slug}] both use the path {} on the [{}] panel. {advice}", path(slug), self.id));
                    }
                }
                Some(parent) => {
                    if !self.resources.iter().any(|owner| owner.slug() == parent.resource && owner.parent().is_none()) {
                        return Err(format!("the resource [{slug}] is nested under [{}], which the [{}] panel does not have as a top-level resource", parent.resource, self.id));
                    }

                    if slug == "edit" {
                        return Err(format!(
                            "the resource [{slug}] nested under [{0}] and the edit page of [{0}] both use the path {1} on the [{2}] panel. {advice}",
                            parent.resource,
                            path(&format!("{}/{{record}}/edit", parent.resource)),
                            self.id
                        ));
                    }
                }
            }
        }

        for (index, page) in self.pages.iter().enumerate() {
            if self.pages[..index].iter().any(|other| other.slug() == page.slug()) {
                return Err(format!("the page [{0}] and the page [{0}] both use the path {1} on the [{2}] panel. {advice}", page.slug(), path(page.slug()), self.id));
            }
        }

        Ok(())
    }

    /// `/admin/…`
    pub fn url(&self, path: &str) -> String {
        let path = path.trim_start_matches('/');

        if path.is_empty() { format!("/{}", self.path) } else { format!("/{}/{path}", self.path) }
    }

    /// The panel's languages, currency and time zone.
    pub fn localization(&self) -> &Localization {
        &self.localization
    }

    /// Where guests sign in: the panel's own login page, or the application's.
    pub fn login_page_url(&self) -> Option<String> {
        self.login_url.clone().or_else(|| self.auth.login.then(|| self.url(self.auth.login_slug.as_str())))
    }

    pub(crate) fn has_global_search(&self) -> bool {
        self.global_search && self.resources.iter().any(|resource| !resource.globally_searchable_attributes().is_empty())
    }

    fn has_command_palette(&self) -> bool {
        self.command_palette.unwrap_or_else(|| self.has_global_search())
    }

    /// A [`Scope`] for this panel and visit: its strings and dates in the visit's language.
    pub fn scope(&self, visit: &Visit) -> Scope {
        // The panel's currency and timezone are the defaults of money and dates, as in PHP
        // (`alfakit()->getCurrency()`, `getTimezone()`), unless a column or entry sets its own.
        let formatting = crate::format::Formatting {
            locale: visit.locale.code().to_owned(),
            currency: self.localization.currency.clone(),
            timezone: self.localization.timezone.clone(),
            ..crate::format::Formatting::default()
        };

        Scope::new(self.id.as_str(), visit.user.clone().unwrap_or_default()).with_translator(visit.translator()).with_formatting(formatting)
    }

    /// Which pages (`can_access`) and resources (`can(ViewAny)`) the user may open, in the
    /// panel's order, for the navigation.
    async fn navigation_access(&self, scope: &Scope) -> NavigationAccess {
        let mut access = NavigationAccess::default();

        for page in &self.pages {
            access.pages.push(page.can_access(scope).await);
        }

        for resource in &self.resources {
            access.resources.push(resource.parent().is_none() && resource.can(Ability::ViewAny, scope).await);
        }

        access
    }

    /// The navigation items of the request, before grouping. Without `access`, every page and
    /// top-level resource is listed.
    fn navigation_items_for(&self, scope: &Scope, access: Option<&NavigationAccess>) -> Vec<NavigationItem> {
        let mut items = self.navigation_items.clone();

        if let Some(dashboard) = &self.dashboard {
            items.push(
                NavigationItem::make(dashboard.title.clone().unwrap_or_else(|| scope.t("panel.dashboard.title")))
                    .icon(dashboard.icon.clone().unwrap_or_else(|| "layout-dashboard".into()))
                    .url(self.url(""))
                    .sort(dashboard.sort.unwrap_or(-2)),
            );
        }

        for (index, page) in self.pages.iter().enumerate() {
            if !page.should_register_navigation() || access.is_some_and(|access| !access.pages.get(index).copied().unwrap_or(true)) {
                continue;
            }

            let url = self.url(page.slug());
            let mut item = NavigationItem::make(page.navigation_label(scope)).url(url.clone()).active_prefix(url).sort(page.navigation_sort());

            if let Some(icon) = page.navigation_icon() {
                item = item.icon(icon);
            }
            if let Some(group) = page.navigation_group() {
                item = item.group(group);
            }
            if let Some(badge) = page.navigation_badge(scope) {
                item = item.badge(badge, None);
            }

            items.push(item);
        }

        for (index, resource) in self.resources.iter().enumerate() {
            // A nested resource is reached through its parent's records, as in PHP.
            if resource.parent().is_some() || access.is_some_and(|access| !access.resources.get(index).copied().unwrap_or(true)) {
                continue;
            }

            let url = self.url(resource.slug());
            let mut item = NavigationItem::make(resource.navigation_label()).icon(resource.navigation_icon()).url(url.clone()).active_prefix(url).sort(resource.navigation_sort());

            if let Some(group) = resource.navigation_group() {
                item = item.group(group);
            }

            items.push(item);
        }

        items
    }

    /// The `alfakit` prop: the panel as the renderers read it (`PanelSchema`).
    /// `unread_notifications`: the bell's count when database notifications are on.
    ///
    /// The navigation lists every page and top-level resource; [`Panel::shared_for`] leaves
    /// out those the user may not open, as pages are rendered.
    pub fn shared(&self, visit: &Visit, unread_notifications: Option<u64>) -> Value {
        self.shared_with(visit, unread_notifications, None)
    }

    /// [`Panel::shared`] with the navigation the user may open: pages whose `can_access` and
    /// resources whose `can(Ability::ViewAny)` refuse are left out, as PHP's navigation does.
    pub async fn shared_for(&self, visit: &Visit, unread_notifications: Option<u64>) -> Value {
        let access = if visit.user.is_some() && self.navigation { Some(self.navigation_access(&self.scope(visit)).await) } else { None };

        self.shared_with(visit, unread_notifications, access.as_ref())
    }

    fn shared_with(&self, visit: &Visit, unread_notifications: Option<u64>, access: Option<&NavigationAccess>) -> Value {
        let (app_name, debug) = app_config();
        let translator = visit.translator();
        let scope = self.scope(visit);
        let user = visit.user.as_ref();
        let mut schema = Map::new();

        schema.insert("id".into(), json!(self.id));
        schema.insert("schemaContract".into(), json!("1.0"));
        schema.insert("path".into(), json!(self.path));
        schema.insert("url".into(), json!(self.url("")));
        schema.insert("brandName".into(), json!(self.brand.clone().unwrap_or(app_name)));
        insert_some(&mut schema, "brandLogo", self.brand_logo.clone());
        insert_some(&mut schema, "darkModeBrandLogo", self.dark_mode_brand_logo.clone());
        insert_some(&mut schema, "brandLogoHeight", self.brand_logo_height.clone());
        insert_some(&mut schema, "favicon", self.favicon.clone());
        insert_some(&mut schema, "colors", self.theme.colors());
        insert_some(&mut schema, "colorCss", self.theme.color_css());
        schema.insert("theme".into(), self.theme.schema(self.top_navigation));

        let mut slots = Map::new();
        if self.credit {
            let label = translator.t("ui.developed_by", &[("company", "<strong>Alfa Six</strong>")]);
            let html = format!(r#"<footer data-slot="credit"><a href="{}" target="_blank" rel="noopener noreferrer">{CREDIT_LOGO}<span>{label}</span></a></footer>"#, escape_html(&self.credit_url));
            slots.insert("footer".into(), json!([{ "type": "html", "html": html }]));
        }
        for (name, html) in &self.slots {
            if let Some(html) = html(visit)
                && let Value::Array(items) = slots.entry(name.clone()).or_insert_with(|| json!([]))
            {
                items.push(json!({ "type": "html", "html": html }));
            }
        }
        if !slots.is_empty() {
            schema.insert("slots".into(), Value::Object(slots));
        }

        let mut dark_mode = json!({ "enabled": self.dark_mode, "forced": self.dark_mode_forced });
        if let Some(mode) = self.default_theme_mode {
            dark_mode["default"] = json!(mode);
        }
        if !self.theme_switcher {
            dark_mode["switcher"] = json!(false);
        }
        schema.insert("darkMode".into(), dark_mode);

        if !self.topbar {
            schema.insert("topbar".into(), json!(false));
        }
        schema.insert("sidebarCollapsibleOnDesktop".into(), json!(self.sidebar_collapsible_on_desktop));
        put(&mut schema, "sidebarFullyCollapsibleOnDesktop", self.sidebar_fully_collapsible_on_desktop);
        put(&mut schema, "topNavigation", self.top_navigation);
        insert_some(&mut schema, "maxContentWidth", self.max_content_width.clone());
        schema.insert("breadcrumbs".into(), json!(self.breadcrumbs));
        put(&mut schema, "unsavedChangesAlerts", self.unsaved_changes_alerts);
        insert_some(&mut schema, "requestTimeout", self.request_timeout);

        let navigation = if user.is_some() && self.navigation {
            navigation::split(navigation::build(self.navigation_items_for(&scope, access), &self.navigation_groups, self.collapsible_navigation_groups, &visit.path))
        } else {
            (Vec::new(), json!({}))
        };
        schema.insert("navigation".into(), Value::Array(navigation.0));

        if let Some(user) = user {
            schema.insert("user".into(), json!({ "id": user.key, "name": user.name, "email": user.email, "avatar": user.avatar }));

            if self.user_menu {
                let mut menu = Map::new();
                menu.insert("items".into(), Value::Array(self.user_menu_items.iter().map(MenuItem::schema).collect()));
                if self.auth.profile.is_some() {
                    menu.insert("profileUrl".into(), json!(self.url("profile")));
                }
                menu.insert("logoutUrl".into(), json!(self.url("logout")));
                if self.user_menu_in_topbar {
                    menu.insert("position".into(), json!("topbar"));
                }
                schema.insert("userMenu".into(), Value::Object(menu));
            }

            if self.has_global_search() {
                let mut search = Map::new();
                search.insert("keyBindings".into(), json!(self.global_search_key_bindings));
                search.insert("placeholder".into(), json!(translator.t("panel.global_search.placeholder", &[])));
                insert_some(&mut search, "debounce", self.global_search_debounce);
                insert_some(&mut search, "suffix", self.global_search_suffix.clone());
                if !self.global_search_key_binding_suffix {
                    search.insert("keyBindingSuffix".into(), json!(false));
                }
                if self.global_search_in_sidebar || (!self.topbar && !self.top_navigation) {
                    search.insert("position".into(), json!("sidebar"));
                }
                schema.insert("globalSearch".into(), Value::Object(search));
            }
        }

        schema.insert("endpoints".into(), self.endpoints());

        if let (Some(interval), Some(unread)) = (&self.database_notifications, unread_notifications) {
            schema.insert("databaseNotifications".into(), json!({ "pollingInterval": interval, "unreadCount": unread }));
        }
        schema.insert("uploadChunkSize".into(), json!(UPLOAD_CHUNK_SIZE));
        schema.insert(
            "auth".into(),
            json!({
                "login": self.login_page_url(),
                "register": self.auth.registration.is_some().then(|| self.url("register")),
                "passwordReset": self.auth.password_reset.is_some().then(|| self.url("password-reset/request")),
            }),
        );
        schema.insert("flashKey".into(), json!("alfakitNotifications"));

        if self.toast_position != ToastPosition::TopEnd {
            schema.insert("toastPosition".into(), json!(self.toast_position.as_str()));
        }

        if user.is_some() {
            if self.has_command_palette() {
                let mut palette = Map::new();
                palette.insert("commands".into(), json!([]));
                if self.recent_records > 0 {
                    palette.insert("recentRecords".into(), json!(true));
                }
                palette.insert("placeholder".into(), json!(translator.t("panel.command_palette.placeholder", &[])));
                schema.insert("commandPalette".into(), Value::Object(palette));
            }

            schema.insert(
                "keyboardShortcuts".into(),
                // `customizable` needs the `shortcuts` endpoint, which is not served yet.
                if self.keyboard_shortcuts { json!({}) } else { json!(false) },
            );
        }

        if !self.collapsible_navigation_groups {
            schema.insert("collapsibleNavigationGroups".into(), json!(false));
        }
        insert_some(&mut schema, "sidebarWidth", self.sidebar_width.clone());
        insert_some(&mut schema, "collapsedSidebarWidth", self.collapsed_sidebar_width.clone());
        insert_some(&mut schema, "simplePageMaxContentWidth", self.simple_page_max_content_width.clone());
        if !self.spa {
            schema.insert("spa".into(), json!(false));
        } else if !self.spa_url_exceptions.is_empty() {
            schema.insert("spaUrlExceptions".into(), json!(self.spa_url_exceptions));
        }

        if self.error_notifications && !debug {
            let entry = |status: &str| {
                json!({
                    "title": translator.t(&format!("panel.errors.{status}.title"), &[]),
                    "body": translator.t(&format!("panel.errors.{status}.body"), &[]),
                    "icon": "circle-x",
                })
            };
            schema.insert("errorNotifications".into(), json!({ "default": entry("default"), "403": entry("403"), "404": entry("404") }));
        }

        schema.insert("localization".into(), self.localization.schema(&visit.locale, self.topbar || self.top_navigation));
        schema.insert("csrf".into(), json!(visit.csrf));
        schema.insert("translations".into(), translator.group("ui"));

        if navigation.1.as_object().is_some_and(|state| !state.is_empty()) {
            schema.insert("navigationState".into(), navigation.1);
        }

        Value::Object(schema)
    }

    /// The internal endpoints the renderers call (`PanelEndpoints`).
    /// The internal endpoints the renderers call. PHP also announces `schemaDeferred`,
    /// `tableTotals`, `tableViews`, `tableCells`, `pageCall`, `undo`, `dashboardLayout`,
    /// `conflicts`, `uploadChunks` and `shortcuts`; their features are not ported, so they are
    /// left out and the renderers keep them off (files are uploaded in one request).
    fn endpoints(&self) -> Value {
        let endpoint = |path: &str| json!(self.url(&format!("_alfakit/{path}")));
        let mut endpoints = json!({
            "action": endpoint("actions"),
            "modal": endpoint("actions/modal"),
            "schemaRefresh": endpoint("schema/refresh"),
            "schemaOptions": endpoint("schema/options"),
            "schemaValidate": endpoint("schema/validate"),
            "tableCell": endpoint("table/cell"),
            "tableReorder": endpoint("table/reorder"),
            "tableColumns": endpoint("table/columns"),
            "locale": endpoint("locale"),
            "upload": endpoint("uploads"),
            "uploadDestroy": endpoint("uploads"),
        });

        if self.global_search {
            endpoints["globalSearch"] = endpoint("global-search");
            endpoints["commandPalette"] = endpoint("command-palette");
        }

        endpoints["notifications"] = endpoint("notifications");
        endpoints["notificationsReadAll"] = endpoint("notifications/read-all");
        endpoints["notificationsDestroyAll"] = endpoint("notifications");
        endpoints["logout"] = json!(self.url("logout"));

        endpoints
    }
}

fn insert_some(object: &mut Map<String, Value>, key: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        object.insert(key.to_owned(), value.into());
    }
}

/// A CSS length the renderers may put in a custom property, or nothing.
fn sanitize_length(value: &str) -> Option<String> {
    let value = value.trim();
    let number_end = value.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(value.len());
    let (number, unit) = value.split_at(number_end);

    (!number.is_empty() && number.parse::<f64>().is_ok() && ["px", "rem", "em", "ch", "vw", "%"].contains(&unit)).then(|| value.to_owned())
}

pub(crate) fn escape_html(text: &str) -> String {
    crate::html::escape(text)
}
