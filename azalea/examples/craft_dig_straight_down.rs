//! Go to 0 0, and assuming there's a crafting table and chest with planks
//! nearby, make a wooden pickaxe and start digging straight down.
//!
//! The bot will probably die before reaching bedrock, but who knows!!!

use std::sync::Arc;

use azalea::{
    pathfinder::goals::{RadiusGoal, XZGoal},
    prelude::*,
};
use parking_lot::Mutex;

#[derive(Clone, Component, Default)]
struct State {
    pub started: Arc<Mutex<bool>>,
}

#[tokio::main]
async fn main() -> AppExit {
    let account = Account::offline("bot");

    azalea::ClientBuilder::new()
        .set_handler(handle)
        .start(account, "localhost")
        .await
}

async fn handle(bot: Client, event: Event, state: State) -> eyre::Result<()> {
    match event {
        Event::Chat(m) => {
            if m.sender() == Some(bot.username()) {
                return Ok(());
            };
            if m.content() == "go" {
                {
                    // make sure we only start once
                    let mut lock = state.started.lock();
                    if *lock {
                        return Ok(());
                    };
                    *lock = true;
                }

                if let Err(e) = run(bot).await {
                    println!("{e}");
                }
                *state.started.lock() = false;
            }
        }
        _ => {}
    }

    Ok(())
}

async fn run(bot: Client) -> eyre::Result<()> {
    bot.chat("ok!");
    bot.goto(XZGoal::new(0, 0).with_radius(5)).await;

    let Some(chest_pos) = bot.find_block(BlockKind::Chest)? else {
        bot.chat("couldn't find a chest :(");
        return Ok(());
    };
    let Some(crafting_table_pos) = bot.find_block(BlockKind::CraftingTable)? else {
        bot.chat("couldn't find a crafting table :(");
        return Ok(());
    };

    bot.goto(RadiusGoal::new(chest_pos, 4.)).await;
    let chest = bot.open_container_at(chest_pos).await?;
    chest.take(items::PLANKS, 5).await?;
    chest.close();

    bot.goto(RadiusGoal::new(crafting_table_pos, 4.)).await;
    let crafting_table = bot.open_crafting_table_at(crafting_table_pos).await?;
    crafting_table.craft(ItemKind::Stick).await?;
    let pickaxe = crafting_table.craft(ItemKind::WoodenPickaxe).await?;

    crafting_table.close();

    bot.hold(pickaxe.kind())?;

    loop {
        bot.mine(bot.block_pos()?.down(1)).await;
    }
}
