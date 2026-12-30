use super::help;
use crate::protocol::packet::Fields;
use crate::proxy::session::Session;
use anyhow::Result;
use harness_protocol::presentation::{self as wire, Grid};
use harness_protocol::translation::{VIRTUAL_WINDOW_IDS, player_inventory_resync};
use harness_ui::{Click, Interaction, Menu};
use std::time::{Duration, Instant};

pub(super) struct Window {
    pub owner: String,
    pub(super) id: u8,
    pub(super) revision: usize,
    pub(super) menu: Menu,
    pub(super) grid: Grid,
    next_click: Instant,
}

impl Session {
    pub(super) async fn show_menu(&mut self, owner: String, menu: &Menu) -> Result<()> {
        let anvil = self
            .ui
            .form
            .as_ref()
            .is_some_and(|form| form.anvil.is_some());
        let mut grid = match Grid::encode(menu) {
            Ok(grid) => grid,
            Err(error) => {
                eprintln!("Invalid menu by {owner}: {error}");
                return Ok(());
            }
        };
        if anvil {
            grid.slots.truncate(3);
        }
        if let Some(window) = &mut self.ui.window
            && window.owner == owner
            && window.menu.rows == menu.rows
            && window.grid.slots.len() == grid.slots.len()
            && (self.ui.form.is_none() || window.menu.title == menu.title)
        {
            // Reopening a chest resets the client's pointer. Keep the initial title
            // and update the contents and actions in place for compatible views.
            if window.grid.slots == grid.slots
                && window.menu.id == menu.id
                && window.menu.back == menu.back
                && window
                    .menu
                    .buttons
                    .iter()
                    .map(|b| (b.slot, &b.action, b.disabled))
                    .eq(menu.buttons.iter().map(|b| (b.slot, &b.action, b.disabled)))
            {
                window.menu = menu.clone();
                return Ok(());
            }
            window.revision = (window.revision + 1) & 32767;
            if window.grid.slots == grid.slots {
                self.client
                    .send(&wire::contents(window.id, window.revision, &grid))
                    .await?;
            }
            for (index, slot) in grid.slots.iter().enumerate() {
                if *slot != window.grid.slots[index] {
                    self.client
                        .send(&wire::update(window.id, window.revision, index, slot))
                        .await?;
                }
            }
            window.grid = grid;
            window.menu = menu.clone();
            return Ok(());
        }
        let first = *VIRTUAL_WINDOW_IDS.start();
        let count = *VIRTUAL_WINDOW_IDS.end() - first + 1;
        let id = first + self.ui.next_id;
        self.ui.next_id = (self.ui.next_id + 1) % count;
        let opening = match wire::open(id, menu) {
            Ok(packet) => packet,
            Err(error) => {
                eprintln!("Invalid menu title by {owner}: {error}");
                return Ok(());
            }
        };
        let mut opening = opening;
        if anvil {
            opening[2] = 8;
        }
        self.close_menu().await?;
        if let Some(previous) = self.ui.backend_window.take() {
            self.backend.link.send(&[0x0f, previous]).await?;
        }
        self.client.send(&opening).await?;
        self.client.send(&wire::contents(id, 0, &grid)).await?;
        self.ui.window = Some(Window {
            owner,
            id,
            revision: 0,
            menu: menu.clone(),
            grid,
            next_click: Instant::now(),
        });
        Ok(())
    }

    pub(in crate::proxy) async fn close_menu(&mut self) -> Result<()> {
        if let Some(window) = self.ui.window.take() {
            self.client.send(&wire::close(window.id)).await?;
        }
        Ok(())
    }

    pub(in crate::proxy) async fn menu_packet(&mut self, packet: &[u8]) -> Result<bool> {
        if packet[0] == 0x2a && self.ui.window.is_some() {
            self.rename_item(packet).await?;
            return Ok(true);
        }
        if self.ui.window.is_some() && matches!(packet[0], 0x10 | 0x32) {
            return Ok(true);
        }
        if !matches!(packet[0], 0x0e | 0x0f) {
            return Ok(false);
        }
        let mut fields = Fields::new(&packet[1..]);
        let id = fields.byte()?;
        if !VIRTUAL_WINDOW_IDS.contains(&id) {
            if packet[0] == 0x0f {
                self.ui.backend_window = None;
            }
            return Ok(self.ui.window.is_some());
        }
        let Some(window) = self.ui.window.as_mut().filter(|w| w.id == id) else {
            return Ok(true);
        };
        let owner = window.owner.clone();
        let interaction = if packet[0] == 0x0f {
            let window = self.ui.window.take().unwrap();
            Interaction {
                menu: window.menu.id,
                action: String::new(),
                click: Click::Close,
                slot: None,
                button: 0,
                submission: None,
            }
        } else {
            let revision = fields.int()?;
            let slot = i16::from_be_bytes(fields.take(2)?.try_into()?);
            let button = fields.byte()?;
            let mode = fields.int()?;
            // Discard all client-supplied item changes and restore the authoritative view.
            self.client
                .send(&wire::contents(id, window.revision, &window.grid))
                .await?;
            let Some(click) = Click::from_wire(mode, button) else {
                return Ok(true);
            };
            if affects_player_inventory(slot, window.grid.slots.len(), click)
                && self
                    .backend
                    .link
                    .send(&player_inventory_resync())
                    .await
                    .is_err()
            {
                Box::pin(self.recover(true)).await?;
                return Ok(true);
            }
            if revision != window.revision || window.next_click > Instant::now() {
                return Ok(true);
            }
            let Some(interaction) = window.interaction(slot, click, button) else {
                return Ok(true);
            };
            interaction
        };
        if self.ui.form.is_some() {
            if matches!(interaction.click, Click::Close) {
                self.finish_form(Some("closed")).await?;
            } else {
                let input = self
                    .ui
                    .form
                    .as_ref()
                    .and_then(|form| form.anvil.clone())
                    .unwrap_or(interaction.action);
                self.answer_form(&input).await?;
            }
            return Ok(true);
        }
        if owner == help::OWNER {
            if !matches!(interaction.click, Click::Close) {
                self.help_click(&interaction.action).await?;
            }
            return Ok(true);
        }
        let output = self
            .network
            .interaction(&self.player, &self.backend.id, &owner, interaction)
            .await;
        self.apply(output).await?;
        Ok(true)
    }
}

fn affects_player_inventory(slot: i16, cells: usize, click: Click) -> bool {
    usize::try_from(slot).is_ok_and(|index| (cells..cells + 36).contains(&index))
        || matches!(
            click,
            Click::ShiftLeft | Click::ShiftRight | Click::Hotbar | Click::Drag | Click::Double
        )
}

impl Window {
    fn interaction(&mut self, slot: i16, click: Click, button: u8) -> Option<Interaction> {
        let mut event = Interaction {
            menu: self.menu.id.clone(),
            click,
            button,
            slot: None,
            action: String::new(),
            submission: None,
        };
        if slot == -999 && matches!(click, Click::Left | Click::Right) {
            event.click = Click::Back;
            event.action = self.menu.back.clone()?;
            return Some(event);
        }
        let slot = u8::try_from(slot).ok()?;
        let cell = self.menu.buttons.iter().find(|cell| cell.slot == slot)?;
        if cell.disabled || cell.action.is_empty() || matches!(click, Click::Drag | Click::Drop) {
            return None;
        }
        self.next_click = Instant::now() + Duration::from_millis(cell.cooldown_ms as u64);
        event.slot = Some(slot);
        event.action = cell.action.clone();
        Some(event)
    }
}
