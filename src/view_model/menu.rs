//! The one open menu: its lines, moving through them with the keyboard, and picking one.

use gpui_kit::Context;
use sitevet::RunId;

use super::ViewModel;
use super::report::DetailTab;
use crate::model::export::FORMATS;
use crate::model::format::time;
use crate::model::report::PageSort;
use crate::model::settings::{category_name, coverage};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Menu {
    Export,
    /// The category filter that Issues and Pages share.
    Category,
    PageSort,
    /// The category filter inside a page's measurements or passed checks.
    DetailCategory,
    Metric,
    CompareA,
    CompareB,
}

pub enum Pick {
    Export(usize),
    Category(Option<String>),
    Sort(PageSort),
    DetailCategory(Option<String>),
    Metric(Option<String>),
    CompareA(RunId),
    CompareB(RunId),
}

pub struct MenuItem {
    pub label: String,
    pub note: String,
    pub on: bool,
    pub pick: Pick,
}

fn item(label: impl Into<String>, note: impl Into<String>, on: bool, pick: Pick) -> MenuItem {
    MenuItem {
        label: label.into(),
        note: note.into(),
        on,
        pick,
    }
}

impl ViewModel {
    pub fn menu_items(&self, menu: Menu) -> Vec<MenuItem> {
        let Some(site) = self.site() else {
            return Vec::new();
        };
        let report = &site.latest;
        match menu {
            Menu::Export => FORMATS
                .iter()
                .enumerate()
                .map(|(i, (_, label, ..))| item(*label, "", false, Pick::Export(i)))
                .collect(),
            Menu::Category => {
                let ran = coverage(&report.options);
                let mut items = vec![item(
                    "All categories",
                    "",
                    self.category.is_none(),
                    Pick::Category(None),
                )];
                items.extend(sitevet::categories().iter().map(|c| {
                    let score = report.categories.iter().find(|s| s.category == c.id);
                    let note = match score {
                        _ if !ran.contains(&c.id) => "Not run".into(),
                        None => "Values only".into(),
                        Some(s) if s.fail > 0 => format!("{} fail", s.fail),
                        Some(s) if s.warn > 0 => format!("{} warn", s.warn),
                        Some(_) => "0".into(),
                    };
                    let on = self.category.as_deref() == Some(c.id);
                    item(c.name, note, on, Pick::Category(Some(c.id.into())))
                }));
                items
            }
            Menu::PageSort => [("Lowest score", PageSort::Lowest), ("Path", PageSort::Path)]
                .map(|(name, s)| item(name, "", self.page_sort == s, Pick::Sort(s)))
                .into(),
            Menu::DetailCategory => {
                let page = report
                    .pages
                    .iter()
                    .find(|p| Some(&p.url) == self.page.as_ref());
                let has = |id: &str| {
                    page.is_none_or(|p| match self.detail {
                        DetailTab::Measurements => p.metrics.iter().any(|m| m.category == id),
                        _ => p.findings.iter().any(|f| f.category == id),
                    })
                };
                let mut items = vec![item(
                    "All categories",
                    "",
                    self.detail_category.is_none(),
                    Pick::DetailCategory(None),
                )];
                items.extend(sitevet::categories().iter().filter(|c| has(c.id)).map(|c| {
                    let on = self.detail_category.as_deref() == Some(c.id);
                    item(c.name, "", on, Pick::DetailCategory(Some(c.id.into())))
                }));
                items
            }
            Menu::Metric => {
                let mut items = vec![item(
                    "Overall score",
                    "",
                    self.metric.is_none(),
                    Pick::Metric(None),
                )];
                items.extend(report.categories.iter().map(|c| {
                    let on = self.metric.as_ref() == Some(&c.category);
                    item(
                        category_name(&c.category),
                        "",
                        on,
                        Pick::Metric(Some(c.category.clone())),
                    )
                }));
                items
            }
            Menu::CompareA | Menu::CompareB => {
                let pair = self.compared();
                site.runs
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(i, r)| {
                        let first = menu == Menu::CompareA;
                        let on = pair.is_some_and(|(a, b)| r.id == if first { a } else { b });
                        let pick = if first {
                            Pick::CompareA
                        } else {
                            Pick::CompareB
                        };
                        item(
                            format!("Run {}", i + 1),
                            time::date(&r.started_at),
                            on,
                            pick(r.id),
                        )
                    })
                    .collect()
            }
        }
    }

    pub fn open_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = (self.menu != Some(menu)).then_some(menu);
        self.menu_typed.clear();
        // Keys go to the menu, not to the button that opened it.
        self.focus_next = Some(super::Focus::App);
        self.menu_at = self.menu_items(menu).iter().position(|i| i.on).unwrap_or(0);
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    /// A key while a menu is open. Returns whether the menu used it.
    pub fn menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.menu else { return false };
        let items = self.menu_items(menu);
        let last = items.len().saturating_sub(1);
        match key {
            "escape" | "tab" => self.menu = None,
            "down" => self.menu_at = (self.menu_at + 1).min(last),
            "up" => self.menu_at = self.menu_at.saturating_sub(1),
            "home" => self.menu_at = 0,
            "end" => self.menu_at = last,
            "enter" => {
                if let Some(i) = items.into_iter().nth(self.menu_at) {
                    self.pick_from_menu(i.pick, cx);
                }
            }
            "space" | "backspace" => self.menu_typed.clear(),
            k if k.chars().count() == 1 => {
                self.menu_typed.push_str(k);
                let find = |typed: &str| {
                    items
                        .iter()
                        .position(|i| i.label.to_lowercase().starts_with(typed))
                };
                // A letter that continues no name starts a new word.
                let at = find(&self.menu_typed).or_else(|| {
                    self.menu_typed = k.to_string();
                    find(k)
                });
                self.menu_at = at.unwrap_or(self.menu_at);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub fn pick_from_menu(&mut self, pick: Pick, cx: &mut Context<Self>) {
        self.menu = None;
        match pick {
            Pick::Export(format) => self.export(format, cx),
            Pick::Category(c) => self.set_category(c, cx),
            Pick::Sort(s) => self.page_sort = s,
            Pick::DetailCategory(c) => self.detail_category = c,
            Pick::Metric(m) => self.metric = m,
            Pick::CompareA(a) => {
                let b = self.compared().map_or(a, |(_, b)| b);
                self.set_compare(a, b);
            }
            Pick::CompareB(b) => {
                let a = self.compared().map_or(b, |(a, _)| a);
                self.set_compare(a, b);
            }
        }
        cx.notify();
    }
}
