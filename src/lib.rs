use horizon_mod_sdk::{
    Mod, Registration, chat, game,
    input::{self, Event, ScreenKind},
    storage, ui,
};

const FILE: &str = "settings.txt";
const KEY: &str = "toggle";
const LABELS: [&str; 10] = [
    "Tool Swap", "Swap for hostile mobs", "Switch back afterwards", "Save nearly broken tools",
    "Sword", "Pickaxe", "Axe", "Shovel", "Hoe", "Shears",
];
const MOBS: [&str; 24] = [
    "zombie", "husk", "drowned", "skeleton", "stray", "bogged", "creeper", "spider", "cave_spider",
    "enderman", "witch", "slime", "magma_cube", "blaze", "ghast", "phantom", "pillager",
    "vindicator", "evoker", "ravager", "guardian", "wither_skeleton", "piglin_brute", "warden",
];

struct ToolSwap {
    on: [bool; 10],
    swapped: Option<(u32, u32)>,
    idle: u32,
    wait: u32,
}

fn short(id: &str) -> &str {
    let id = id.split('[').next().unwrap_or(id);
    id.rsplit(':').next().unwrap_or(id)
}

fn tools_for(block: &str) -> &'static [usize] {
    let b = short(block);
    let has = |words: &[&str]| words.iter().any(|w| b.contains(w));
    if b == "cobweb" {
        &[4, 9]
    } else if b.ends_with("_leaves") {
        &[9, 8]
    } else if b.ends_with("_wool") {
        &[9]
    } else if has(&["redstone", "sandstone", "_ore", "brick"]) {
        &[5]
    } else if has(&["_log", "_wood", "planks", "_stem", "hyphae", "chest", "crafting_table", "bookshelf", "barrel", "pumpkin", "melon", "ladder", "_sign"]) {
        &[6]
    } else if has(&["dirt", "grass_block", "sand", "gravel", "clay", "snow", "mud", "soul_soil", "podzol", "mycelium", "farmland", "concrete_powder"]) {
        &[7]
    } else if has(&["hay_block", "sponge", "sculk", "wart_block", "dried_kelp", "moss", "target", "shroomlight"]) {
        &[8]
    } else if has(&["stone", "deepslate", "obsidian", "netherrack", "terracotta", "concrete", "anvil", "furnace", "amethyst", "basalt", "granite", "diorite", "andesite", "tuff", "calcite", "prismarine", "quartz", "copper", "iron", "gold_block", "diamond_block", "ice", "rail", "hopper", "cauldron", "debris", "purpur"]) {
        &[5]
    } else {
        &[]
    }
}

fn tier(id: &str) -> u8 {
    match short(id).split('_').next().unwrap_or("") {
        "netherite" => 6,
        "diamond" => 5,
        "iron" => 4,
        "copper" => 3,
        "stone" => 2,
        "golden" => 1,
        _ => 0,
    }
}

impl ToolSwap {
    fn swap(&mut self, kinds: &[usize]) {
        let current = game::selected_slot();
        let stacks = game::stacks();
        let best = kinds.iter().filter(|&&k| self.on[k]).find_map(|&k| {
            let name = LABELS[k].to_lowercase();
            let end = if k == 9 { name } else { format!("_{name}") };
            stacks
                .iter()
                .filter(|s| s.slot < 9 && short(&s.id).ends_with(end.as_str()))
                .filter(|s| !self.on[3] || s.max_damage == 0 || s.max_damage.saturating_sub(s.damage) > 10)
                .map(|s| (tier(&s.id), s.slot == current, s.slot))
                .max()
        });
        let Some((_, _, slot)) = best else { return };
        if slot != current && input::select_hotbar(slot).is_ok() {
            let back = self.swapped.map_or(current, |(back, _)| back);
            self.swapped = Some((back, slot));
        }
    }

    fn toggle(&mut self, i: usize) {
        self.on[i] = !self.on[i];
        let text: String = self.on.iter().map(|&v| if v { '1' } else { '0' }).collect();
        let _ = storage::set(FILE, text.as_bytes());
    }

    fn announce(&mut self) {
        self.toggle(0);
        chat::show(if self.on[0] { "Tool Swap: on" } else { "Tool Swap: off" });
    }

    fn page(&self) {
        let widgets: Vec<ui::WidgetV3> = LABELS
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let state = if self.on[i] { "ON" } else { "OFF" };
                ui::WidgetV3::Button(ui::ButtonWidget { id: i as u32, label: format!("{label}: {state}") })
            })
            .collect();
        ui::set_settings_v3(&widgets);
    }
}

impl Mod for ToolSwap {
    fn init() -> Result<(Self, Registration), String> {
        input::register_key(KEY, "Turn Tool Swap on or off", "key.keyboard.v")?;
        let mut on = [true; 10];
        if let Some(text) = storage::get(FILE).and_then(|v| String::from_utf8(v).ok()) {
            for (value, c) in on.iter_mut().zip(text.chars()) {
                *value = c == '1';
            }
        }
        let state = ToolSwap { on, swapped: None, idle: 0, wait: 10 };
        Ok((state, Registration::new().on_tick().command("toolswap")))
    }

    fn tick(&mut self, _tick: u64) {
        for event in input::poll() {
            if let Event::KeyDown(name) = event {
                if name == KEY {
                    self.announce();
                }
            }
        }
        if !matches!(input::current_screen(), ScreenKind::Playing) {
            return;
        }
        let down = |key: &str| input::mapping(key).is_some_and(|m| m.down);
        if down("key.attack") {
            self.idle = 0;
            if !self.on[0] || down("key.sneak") {
                return;
            }
            if let Some(mob) = game::entities(5.0).into_iter().find(|e| e.targeted) {
                if self.on[1] && MOBS.contains(&short(&mob.kind)) {
                    self.wait = 40;
                    self.swap(&[4, 6]);
                }
            } else if let Some(hit) = game::raycast(5.0) {
                self.wait = 10;
                self.swap(tools_for(&hit.block));
            }
        } else if let Some((back, chosen)) = self.swapped {
            self.idle += 1;
            if self.idle >= self.wait {
                self.swapped = None;
                if self.on[2] && game::selected_slot() == chosen {
                    let _ = input::select_hotbar(back);
                }
            }
        }
    }

    fn command(&mut self, _name: &str, _args: &str) -> Result<Option<String>, String> {
        self.announce();
        Ok(None)
    }

    fn ui_select(&mut self, id: u32, _row: u32) {
        if (id as usize) < LABELS.len() {
            self.toggle(id as usize);
            self.page();
        }
    }

    fn ui_settings_opened(&mut self) {
        self.page();
    }
}

horizon_mod_sdk::export_mod!(ToolSwap);
