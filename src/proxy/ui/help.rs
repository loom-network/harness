use super::Session;
use anyhow::Result;
use harness_commands::{Context, HelpEntry};
use harness_ui::{Button, Item, Menu, Text};

pub(super) const OWNER: &str = "harness:help";
const PAGE_SIZE: usize = 28;
const TABS: [(&str, &str); 4] = [
    ("all", "book"),
    ("game", "grass_block"),
    ("proxy", "compass"),
    ("addons", "amethyst_shard"),
];

#[derive(Default)]
pub(super) struct View {
    tab: usize,
    query: String,
    pub(super) page: usize,
    pub(super) selected: Option<String>,
    pub(super) root_page: usize,
    pub(super) choices: Vec<String>,
}

fn button(slot: u8, material: &str, name: Text, action: &str, lore: Vec<Text>) -> Button {
    let mut item = Item::named(material, String::new());
    item.name = Some(name);
    item.lore = lore;
    Button {
        slot,
        item,
        action: action.into(),
        disabled: action.is_empty(),
        cooldown_ms: 0,
    }
}

fn slot(index: usize) -> u8 {
    (10 + index / 7 * 9 + index % 7) as u8
}

impl Session {
    fn catalog(&self, context: &Context) -> Vec<HelpEntry> {
        self.network
            .commands
            .help(self.backend_tree.as_deref(), context)
            .unwrap_or_default()
    }

    pub(in crate::proxy) fn help_suggestions(&self, context: &Context) -> Vec<String> {
        let mut values = self
            .catalog(context)
            .into_iter()
            .flat_map(|entry| {
                let owner = self
                    .network
                    .extensions
                    .command_owner(&entry.name)
                    .map(str::to_owned);
                std::iter::once(entry.name).chain(owner)
            })
            .collect::<Vec<_>>();
        values.extend(TABS.iter().map(|(name, _)| name.to_string()));
        values
    }

    fn category(&self, name: &str) -> (usize, String) {
        if let Some(owner) = self.network.extensions.command_owner(name) {
            (3, owner.into())
        } else if self.network.commands.roots.contains_key(name) {
            (
                2,
                self.network
                    .config
                    .lang
                    .plain_for(self.player.locale.as_deref(), "help.proxy"),
            )
        } else {
            (1, self.backend.id.clone())
        }
    }

    fn description(&self, entry: &HelpEntry, key: Option<&str>) -> Option<Text> {
        if let Some(key) = key {
            return self
                .network
                .extensions
                .command_description(&entry.name, self.player.locale.as_deref(), key)
                .map(Text::Plain);
        }
        if self.category(&entry.name).0 == 2 {
            return Some(self.lang(&format!("help.{}", entry.name), &[]));
        }
        None
    }

    pub(in crate::proxy) async fn open_help(&mut self, query: String) -> Result<()> {
        let mut query = query.trim_start_matches('/').to_ascii_lowercase();
        let tab = TABS.iter().position(|(name, _)| *name == query);
        if tab.is_some() {
            query.clear();
        }
        self.ui.help = View {
            query,
            tab: tab.unwrap_or(0),
            ..View::default()
        };
        self.render_help().await
    }

    pub(super) fn filtered(&self) -> Vec<HelpEntry> {
        let view = &self.ui.help;
        let context = self.network.context(self.player.profile.player);
        self.catalog(&context)
            .into_iter()
            .filter(|entry| {
                let (tab, source) = self.category(&entry.name);
                (view.tab == 0 || view.tab == tab)
                    && (entry.name.contains(&view.query)
                        || source.contains(&view.query)
                        || entry
                            .usages
                            .iter()
                            .any(|usage| usage.syntax.contains(&view.query)))
            })
            .collect()
    }

    fn root_button(&self, entry: &HelpEntry, index: usize) -> Button {
        let (tab, source) = self.category(&entry.name);
        let mut lore = vec![self.lang("help.owner", &[("source", &source)])];
        if let Some(description) = self.description(entry, entry.description.as_deref()) {
            lore.push(description);
        }
        for usage in entry.usages.iter().take(3) {
            lore.push(self.lang("help.usage", &[("syntax", &usage.syntax)]));
        }
        if entry.usages.len() > 3 {
            lore.push(self.lang(
                "help.more",
                &[("count", &(entry.usages.len() - 3).to_string())],
            ));
        }
        lore.push(self.lang("help.open", &[]));
        button(
            slot(index),
            TABS[tab].1,
            self.lang("help.name", &[("name", &entry.name)]),
            &format!("root:{}", entry.name),
            lore,
        )
    }

    pub(super) async fn render_help(&mut self) -> Result<()> {
        let entries = self.filtered();
        let selected = self
            .ui
            .help
            .selected
            .as_ref()
            .and_then(|name| entries.iter().find(|entry| &entry.name == name));
        let count = selected.map_or(entries.len(), |entry| entry.usages.len());
        let pages = count.div_ceil(PAGE_SIZE).max(1);
        let page = self.ui.help.page.min(pages - 1);
        self.ui.help.page = page;
        let offset = page * PAGE_SIZE;
        let mut buttons = Vec::new();
        self.ui.help.choices.clear();
        for (i, (key, material)) in TABS.iter().enumerate() {
            let mut tab = button(
                (i * 2 + 1) as u8,
                material,
                self.lang(&format!("help.{key}"), &[]),
                key,
                vec![],
            );
            tab.item.glint = Some(self.ui.help.tab == i);
            buttons.push(tab);
        }
        if let Some(entry) = selected {
            for (i, usage) in entry.usages.iter().skip(offset).take(PAGE_SIZE).enumerate() {
                self.ui.help.choices.push(usage.syntax.clone());
                let mut lore = Vec::new();
                if let Some(text) = self.description(entry, usage.description.as_deref()) {
                    lore.push(text);
                }
                lore.push(self.lang("help.select", &[]));
                buttons.push(button(
                    slot(i),
                    "paper",
                    self.lang("help.usage", &[("syntax", &usage.syntax)]),
                    &format!("usage:{i}"),
                    lore,
                ));
            }
            buttons.push(button(
                45,
                "book",
                self.lang("help.back", &[]),
                "back",
                vec![],
            ));
        } else {
            for (i, entry) in entries.iter().skip(offset).take(PAGE_SIZE).enumerate() {
                buttons.push(self.root_button(entry, i));
            }
        }
        if count == 0 {
            buttons.push(button(
                22,
                "barrier",
                self.lang("help.empty", &[]),
                "",
                vec![],
            ));
        }
        for (show, slot, action) in [(page > 0, 48, "previous"), (page + 1 < pages, 50, "next")] {
            if show {
                buttons.push(button(
                    slot,
                    "arrow",
                    self.lang(&format!("help.{action}"), &[]),
                    action,
                    vec![],
                ));
            }
        }
        buttons.push(button(
            49,
            "spyglass",
            self.lang("help.search", &[]),
            "search",
            vec![
                self.lang("help.search_hint", &[]),
                self.lang(
                    "help.page",
                    &[
                        ("page", &(page + 1).to_string()),
                        ("pages", &pages.to_string()),
                    ],
                ),
            ],
        ));
        buttons.push(button(
            53,
            "barrier",
            self.lang("help.close", &[]),
            "close",
            vec![],
        ));
        let menu = Menu {
            id: "commands".into(),
            rows: 6,
            buttons,
            title: self.lang("help.title", &[]),
            filler: None,
            border: None,
            back: selected.map(|_| "back".into()),
        };
        self.show_menu(OWNER.into(), &menu).await
    }
}
