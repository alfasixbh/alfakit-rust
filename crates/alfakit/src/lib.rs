//! # AlfaKit for Laravel Rust
//!
//! Admin panels for [Laravel Rust](https://laravel.com/rust), rendered by AlfaKit's React, Vue
//! and Svelte frontends (`@alfakit/react`, `@alfakit/vue`, `@alfakit/svelte`). The server side of
//! AlfaKit: panels, resources, forms, tables and actions described in Rust and sent to the
//! frontend in AlfaKit's schema contract, the same JSON the PHP package sends.
//!
//! ```ignore
//! use alfakit::prelude::*;
//!
//! pub fn routes(route: &mut Router) {
//!     Panel::<User>::new("admin").brand("Acme").resource(PostResource).routes(route);
//! }
//! ```

pub mod actions;
pub mod auth;
pub mod component;
pub mod console;
pub mod format;
pub mod forms;
pub mod html;
mod http;
pub mod icons;
pub mod infolists;
pub mod i18n;
pub mod layout;
pub mod notifications;
pub mod localization;
pub mod navigation;
pub mod pages;
pub mod panel;
pub mod record;
pub mod relations;
pub mod resource;
pub mod scope;
pub mod source;
pub mod support;
pub mod tables;
pub mod theme;
pub mod token;
pub mod validation;
pub mod widgets;

pub use component::{Component, Field};
pub use console::AlfakitServiceProvider;
pub use auth::{ProfileUpdate, Registration};
pub use localization::Locale;
pub use navigation::{MenuItem, NavigationGroup, NavigationItem};
pub use pages::{Dashboard, Page};
pub use panel::{HasPanelUser, Panel, ToastPosition, Visit};
pub use record::Record;
pub use resource::{Ability, ParentResource, Resource};
pub use scope::{Operation, PanelUser, Scope};
pub use source::{Cast, Constraint, DataSource, TableSource};

/// Everything a panel definition usually needs.
pub mod prelude {
    pub use crate::actions::{
        Action, ActionCall, ActionContext, ActionGroup, ActionItem, ActionOutcome, ActionOwner, AssociateAction, AttachAction, BulkAction, BulkActionGroup,
        CreateAction, DeleteAction, DeleteBulkAction, DetachAction, DetachBulkAction, DissociateAction, DissociateBulkAction, EditAction, ForceDeleteAction,
        ForceDeleteBulkAction, Interrupt, Modal, ReplicateAction, RestoreAction, RestoreBulkAction, ViewAction, create_action, delete_action, edit_action,
    };
    pub use crate::notifications::{Notification, NotificationAction};
    pub use crate::forms::{Checkbox, CheckboxList, Form, Hidden, Radio, Select, StateUpdate, TextInput, Textarea, Toggle, ToggleButtons};
    pub use crate::html::HtmlString;
    pub use crate::infolists::{CodeEntry, ColorEntry, EnumCase, IconEntry, ImageEntry, Infolist, KeyValueEntry, RepeatableEntry, TextEntry, ViewEntry};
    pub use crate::layout::{Actions as SchemaActions, Callout, EmptyState, Fieldset, Flex, Grid, Group, Html, Icon, Image, Placeholder, Section, Split, Step, Tab, Tabs, Text, UnorderedList, View, Wizard};
    pub use crate::relations::RelationManager;
    // The tables' row grouping is `alfakit::tables::Group` (the prelude's `Group` is the schema component).
    pub use crate::tables::{
        Average, CheckboxColumn, ColorColumn, Count, Filter, IconColumn, ImageColumn, Indicator, Range, SelectColumn, SelectFilter, Sum, Table, TernaryFilter, TextColumn,
        TextInputColumn, ToggleColumn, TrashedFilter,
    };
    pub use crate::widgets::{ChartWidget, CustomWidget, Stat, StatsOverviewWidget, TableWidget, Widget, WidgetContext};
    pub use crate::filters;
    pub use crate::{
        Ability, Cast, Component, Constraint, Dashboard, DataSource, HasPanelUser, Locale, MenuItem, NavigationGroup, NavigationItem, Operation, Page, Panel, PanelUser, ParentResource,
        ProfileUpdate, Record, Registration, Resource, Scope, TableSource, ToastPosition, columns, schema,
    };
    pub use crate::localization::SwitcherPosition;
    pub use crate::source::BoxFuture;
    pub use crate::theme::FontProvider;
}
