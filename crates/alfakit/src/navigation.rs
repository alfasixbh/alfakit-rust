//! The panel's navigation: groups of items (resources, pages, custom links), sorted and
//! grouped as in PHP's `Panel::getNavigation()`, then split into the structure (sent once)
//! and the request's state (active items and badges, `navigationState`).

use serde_json::{Map, Value, json};

use crate::component::put;

/// A link in the navigation. Resources and pages make theirs; add others with
/// `Panel::navigation_items()`.
#[derive(Clone, Debug, Default)]
pub struct NavigationItem {
    pub(crate) label: String,
    pub(crate) icon: Option<String>,
    pub(crate) active_icon: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) open_in_new_tab: bool,
    pub(crate) group: Option<String>,
    pub(crate) parent: Option<String>,
    pub(crate) sort: i32,
    pub(crate) badge: Option<Value>,
    pub(crate) badge_color: Option<String>,
    pub(crate) badge_tooltip: Option<String>,
    pub(crate) active: Option<bool>,
    /// Extra URL prefixes that mark the item active (a resource's create and edit pages).
    pub(crate) active_prefix: Option<String>,
    pub(crate) children: Vec<NavigationItem>,
    pub(crate) hidden: bool,
}

impl NavigationItem {
    /// A navigation item with this label.
    pub fn make(label: impl Into<String>) -> Self {
        Self { label: label.into(), ..Self::default() }
    }

    /// A Lucide icon name.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The icon while the item is active.
    #[must_use]
    pub fn active_icon(mut self, icon: impl Into<String>) -> Self {
        self.active_icon = Some(icon.into());
        self
    }

    /// Where the item links to.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Opens the link in a new tab.
    #[must_use]
    pub fn open_url_in_new_tab(mut self, condition: bool) -> Self {
        self.open_in_new_tab = condition;
        self
    }

    /// The group's label (`navigation_groups()` orders groups).
    #[must_use]
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Nests the item under the item with this label.
    #[must_use]
    pub fn parent_item(mut self, label: impl Into<String>) -> Self {
        self.parent = Some(label.into());
        self
    }

    /// The order within its group (lower first).
    #[must_use]
    pub fn sort(mut self, sort: i32) -> Self {
        self.sort = sort;
        self
    }

    /// A badge (a count or short text) with an optional colour.
    #[must_use]
    pub fn badge(mut self, badge: impl Into<Value>, color: Option<&str>) -> Self {
        self.badge = Some(badge.into());
        self.badge_color = color.map(str::to_owned);
        self
    }

    /// A tooltip on the badge.
    #[must_use]
    pub fn badge_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.badge_tooltip = Some(tooltip.into());
        self
    }

    /// Forces the item active or inactive (default: its URL matches the request's).
    #[must_use]
    pub fn is_active(mut self, active: bool) -> Self {
        self.active = Some(active);
        self
    }

    /// Leaves the item out.
    #[must_use]
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// Items nested under this one.
    #[must_use]
    pub fn child_items(mut self, items: Vec<NavigationItem>) -> Self {
        self.children = items;
        self
    }

    pub(crate) fn active_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.active_prefix = Some(prefix.into());
        self
    }

    fn matches(&self, path: &str) -> bool {
        if let Some(active) = self.active {
            return active;
        }

        let Some(url) = self.url.as_deref() else { return false };
        let url = strip_origin(url);
        let prefix = self.active_prefix.as_deref().map(strip_origin);

        path == url || prefix.is_some_and(|prefix| path == prefix || path.starts_with(&format!("{}/", prefix.trim_end_matches('/'))))
    }

    /// `NavigationItemSchema`, with `active` and the badge (removed again by [`split`]).
    fn schema(&self, path: &str) -> Value {
        let mut children: Vec<&NavigationItem> = self.children.iter().filter(|child| !child.hidden).collect();
        children.sort_by_key(|child| child.sort);
        let children: Vec<Value> = children.iter().map(|child| child.schema(path)).collect();
        let active = self.matches(path) || children.iter().any(|child| child["active"] == json!(true));

        let mut item = Map::new();
        item.insert("label".into(), json!(self.label));
        put(&mut item, "icon", self.icon.clone());
        // The renderer swaps in `activeIcon` itself (split navigation).
        if self.active_icon != self.icon {
            put(&mut item, "activeIcon", self.active_icon.clone());
        }
        put(&mut item, "url", self.url.clone());
        put(&mut item, "openInNewTab", self.open_in_new_tab);
        put(&mut item, "active", active);
        if let Some(badge) = &self.badge {
            item.insert("badge".into(), badge.clone());
        }
        put(&mut item, "badgeColor", self.badge_color.clone());
        put(&mut item, "badgeTooltip", self.badge_tooltip.clone());
        put(&mut item, "children", children);

        Value::Object(item)
    }
}

fn strip_origin(url: &str) -> &str {
    match url.find("://") {
        Some(scheme) => url[scheme + 3..].find('/').map_or("/", |slash| &url[scheme + 3 + slash..]),
        None => url,
    }
}

/// A navigation group: its label orders it (`navigation_groups`), and it may have an icon and
/// be collapsed by default.
#[derive(Clone, Debug)]
pub struct NavigationGroup {
    pub(crate) label: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) collapsible: bool,
    pub(crate) collapsed: bool,
}

impl NavigationGroup {
    /// A group with this label.
    pub fn make(label: impl Into<String>) -> Self {
        Self { label: Some(label.into()), icon: None, collapsible: true, collapsed: false }
    }

    fn ungrouped() -> Self {
        Self { label: None, icon: None, collapsible: true, collapsed: false }
    }

    /// A Lucide icon name.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Whether the group can collapse (on).
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Whether the group starts collapsed.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl From<&str> for NavigationGroup {
    fn from(label: &str) -> Self {
        Self::make(label)
    }
}

impl From<String> for NavigationGroup {
    fn from(label: String) -> Self {
        Self::make(label)
    }
}

/// Builds `NavigationGroupSchema[]` (with `active` and badges still on the items) from the
/// items of the request: ungrouped items first, then the declared groups in order, then the
/// others in order of appearance. `collapsible_groups: false` turns collapsing off.
pub(crate) fn build(items: Vec<NavigationItem>, groups: &[NavigationGroup], collapsible_groups: bool, path: &str) -> Vec<Value> {
    let items: Vec<NavigationItem> = items.into_iter().filter(|item| !item.hidden).collect();
    let top_level = nest(items);
    let mut grouped: Vec<(String, Vec<NavigationItem>)> = Vec::new();

    for item in top_level {
        let label = item.group.clone().unwrap_or_default();

        match grouped.iter_mut().find(|(name, _)| *name == label) {
            Some((_, items)) => items.push(item),
            None => grouped.push((label, vec![item])),
        }
    }

    let mut order: Vec<String> = vec![String::new()];
    order.extend(groups.iter().filter_map(|group| group.label.clone()));
    for (label, _) in &grouped {
        if !order.contains(label) {
            order.push(label.clone());
        }
    }

    let mut out = Vec::new();

    for label in order {
        let Some(position) = grouped.iter().position(|(name, _)| *name == label) else { continue };
        let (_, mut items) = grouped.remove(position);
        let definition = groups
            .iter()
            .find(|group| group.label.as_deref() == Some(label.as_str()))
            .cloned()
            .unwrap_or_else(|| if label.is_empty() { NavigationGroup::ungrouped() } else { NavigationGroup::make(label.clone()) });

        items.sort_by_key(|item| item.sort);

        let mut group = Map::new();
        put(&mut group, "label", definition.label.clone());
        put(&mut group, "icon", definition.icon.clone());
        group.insert("collapsible".into(), json!(definition.collapsible && collapsible_groups));
        put(&mut group, "collapsed", definition.collapsed && collapsible_groups);
        group.insert("items".into(), Value::Array(items.iter().map(|item| item.schema(path)).collect()));
        out.push(Value::Object(group));
    }

    out
}

/// Puts items that name a parent (by label) under it; unknown parents leave them top level.
fn nest(items: Vec<NavigationItem>) -> Vec<NavigationItem> {
    let labels: Vec<String> = items.iter().filter(|item| item.parent.is_none()).map(|item| item.label.clone()).collect();
    let (children, mut top): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| item.parent.as_ref().is_some_and(|parent| labels.contains(parent)));

    for child in children {
        if let Some(parent) = top.iter_mut().find(|item| Some(&item.label) == child.parent.as_ref()) {
            parent.children.push(child);
        }
    }

    top
}

/// Splits built groups into the structure and the state (`navigationState`): the active
/// items' ids and the badges, keyed by `group.item[.child…]`.
pub(crate) fn split(groups: Vec<Value>) -> (Vec<Value>, Value) {
    let mut active = Vec::new();
    let mut badges = Map::new();

    let structure = groups
        .into_iter()
        .enumerate()
        .map(|(index, mut group)| {
            if let Some(items) = group.get_mut("items").and_then(Value::as_array_mut) {
                split_items(items, &index.to_string(), &mut active, &mut badges);
            }
            group
        })
        .collect();

    let mut state = Map::new();
    put(&mut state, "active", active);
    put(&mut state, "badges", Value::Object(badges));

    (structure, Value::Object(state))
}

fn split_items(items: &mut [Value], prefix: &str, active: &mut Vec<String>, badges: &mut Map<String, Value>) {
    for (index, item) in items.iter_mut().enumerate() {
        let id = format!("{prefix}.{index}");
        let Some(object) = item.as_object_mut() else { continue };

        if object.remove("active") == Some(json!(true)) {
            active.push(id.clone());
        }

        let badge = object.remove("badge");
        let color = object.remove("badgeColor");
        let tooltip = object.remove("badgeTooltip");

        if let Some(badge) = badge.filter(|badge| !badge.is_null()) {
            let mut entry = Map::new();
            entry.insert("badge".into(), badge);
            if let Some(color) = color {
                entry.insert("badgeColor".into(), color);
            }
            if let Some(tooltip) = tooltip {
                entry.insert("badgeTooltip".into(), tooltip);
            }
            badges.insert(id.clone(), Value::Object(entry));
        }

        if let Some(children) = object.get_mut("children").and_then(Value::as_array_mut) {
            split_items(children, &id, active, badges);
        }
    }
}

/// An entry of the user menu (`Panel::user_menu_items`): a link.
#[derive(Clone, Debug, Default)]
pub struct MenuItem {
    pub(crate) label: String,
    pub(crate) icon: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) open_in_new_tab: bool,
    pub(crate) color: Option<String>,
    pub(crate) post: bool,
}

impl MenuItem {
    /// A user menu link with this label.
    pub fn make(label: impl Into<String>) -> Self {
        Self { label: label.into(), ..Self::default() }
    }

    /// A Lucide icon name.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Where the item links to.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Opens the link in a new tab.
    #[must_use]
    pub fn open_url_in_new_tab(mut self, condition: bool) -> Self {
        self.open_in_new_tab = condition;
        self
    }

    /// The entry's colour (`danger`, …).
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Sends a `POST` to the URL instead of opening it.
    #[must_use]
    pub fn post_request(mut self) -> Self {
        self.post = true;
        self
    }

    /// `MenuItemSchema`.
    pub fn schema(&self) -> Value {
        let mut item = Map::new();
        item.insert("label".into(), json!(self.label));
        put(&mut item, "icon", self.icon.clone());
        put(&mut item, "url", self.url.clone());
        put(&mut item, "openInNewTab", self.open_in_new_tab);
        put(&mut item, "color", self.color.clone());
        if self.post {
            item.insert("method".into(), json!("post"));
        }
        Value::Object(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_sorts_and_splits() {
        let items = vec![
            NavigationItem::make("Posts").icon("file-text").url("/admin/posts").group("Content").active_prefix("/admin/posts").sort(1),
            NavigationItem::make("Dashboard").icon("layout-dashboard").url("/admin").sort(-2),
            NavigationItem::make("Tags").url("/admin/tags").group("Content").badge(4, None),
            NavigationItem::make("Other").url("/admin/other").group("Misc"),
        ];
        let groups = build(items, &[NavigationGroup::make("Content")], true, "/admin/posts/1/edit");
        let (structure, state) = split(groups);

        assert_eq!(structure[0], json!({ "collapsible": true, "items": [{ "label": "Dashboard", "icon": "layout-dashboard", "url": "/admin" }] }));
        assert_eq!(structure[1]["label"], "Content");
        assert_eq!(structure[1]["items"][0]["label"], "Tags");
        assert_eq!(structure[2]["label"], "Misc");
        assert_eq!(state, json!({ "active": ["1.1"], "badges": { "1.0": { "badge": 4 } } }));
    }
}
