//! Things related to crafting while inside of a container.
//!
//! See [`Client::open_crafting_table_at`].
//!
//! [`Client::open_crafting_table_at`]: crate::Client::open_crafting_table_at

use std::ops::{Deref, RangeInclusive};

use azalea_registry::{
    holder::{
        RegistryType,
        default::{VANILLA_REGISTRY_CONTENTS, VANILLA_TAGS},
    },
    item::ItemStack,
};
use thiserror::Error;

use crate::{
    container::{
        OpenContainerError,
        handle::{ContainerError, ContainerHandle, ContainerHandleRef},
        slot_ref::SlotRef,
    },
    error::MissingComponentError,
    inventory::{self, Menu, operations::ClickOperation},
    registry::{
        HolderSet,
        builtin::{ItemKind, MenuKind},
        holder::{
            recipe::{Ingredient, RecipeData, ShapedRecipePattern},
            tags::TagContents,
        },
    },
};

/// A reference to an open crafting table, or the player's inventory when being
/// used for crafting.
///
/// This type can technically contain any type of container, but it'll always
/// error if it's neither of the above menu kinds.
///
/// This is typically created with [`Client::open_crafting_table_at`].
///
/// Note that [`PlayerInventoryHandleRef`] also has a craft function similar to
/// [`CraftingHandleRef::craft`].
///
/// Also see [`ContainerHandle`] and [`CraftingHandleRef`].
///
/// [`Client::open_crafting_table_at`]: crate::Client::open_crafting_table_at
/// [`PlayerInventoryHandleRef`]: crate::container::player::PlayerInventoryHandleRef
pub struct CraftingHandle(pub CraftingHandleRef);
/// A reference to an open crafting table, or the player's inventory when being
/// used for crafting.
///
/// This will not close automatically on drop.
///
/// Also see [`CraftingHandle`] and [`ContainerHandleRef`].
pub struct CraftingHandleRef(pub ContainerHandleRef);

/// Internal crafting function.
pub(crate) async fn craft(
    container: &ContainerHandleRef,
    result: impl Into<HolderSet<ItemKind>>,
) -> Result<ItemStack, CraftingError> {
    let menu = container.menu()?;

    // make sure we return a good error by checking this first
    let _ = CraftingSlotsInfo::for_menu(menu.kind())?;

    let solved = solve_recipe(
        result,
        &menu,
        // the recipe registry is unsynchronized :woozy:
        &VANILLA_REGISTRY_CONTENTS.recipe,
        &VANILLA_TAGS,
    )?;

    for operation in solved.clicks {
        // yea there's no delays lol
        container.click(operation);
    }

    // make sure we have an reference point that considers the clicks we've done

    // ... wait up to 10 seconds for the server to update our inventory. maybe
    // we should make this timeout configurable?
    if container.wait_for_change().await?.is_none() {
        return Err(CraftingError::Timeout);
    }
    // wait an extra tick to be safe :)
    container.client.wait_ticks(1).await;

    let result_slot = container.slot_ref_for(solved.result_slot);
    let result_item = result_slot.item()?;

    if result_item.is_empty() {
        return Err(CraftingError::NoResult);
    }

    result_slot.shift_click();
    if container.wait_for_change().await?.is_none() {
        return Err(CraftingError::Timeout);
    }

    Ok(result_item)
}

fn solve_recipe(
    result: impl Into<HolderSet<ItemKind>>,
    menu: &Menu,
    recipe_registry: &RegistryType<RecipeData>,
    tags: &TagContents,
) -> Result<ClickOperations, CraftingError> {
    let result = result.into();
    for candidate_result in result.into_iter(tags) {
        let Some(recipe) = recipe_registry.get(candidate_result.into()) else {
            continue;
        };
        let Ok(clicks) = clicks_to_craft_recipe(menu, tags, recipe) else {
            continue;
        };

        return Ok(clicks);
    }

    Err(CraftingError::MissingIngredients)
}

impl CraftingHandleRef {
    /// Craft an item based on its vanilla recipe, and wait until our inventory
    /// changes.
    ///
    /// This has no delays during crafting; all required clicks are performed in
    /// the same tick. This is fine for vanilla, but note that this may be
    /// undesirable when playing on a server with an anticheat.
    ///
    /// ```
    /// # use azalea::{container::crafting::CraftingError, prelude::*};
    /// # async fn example(bot: &Client) -> Result<(), CraftingError> {
    /// if let Some(crafting_table_pos) = bot.find_block(BlockKind::Chest)? {
    ///     if let Ok(crafting_table) = bot.open_crafting_table_at(crafting_table_pos).await {
    ///         crafting_table.craft(items::PLANKS).await?;
    ///         crafting_table.craft(ItemKind::CraftingTable).await?;
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn craft(
        &self,
        result: impl Into<HolderSet<ItemKind>>,
    ) -> Result<ItemStack, CraftingError> {
        craft(&self.0, result).await
    }
}
impl CraftingHandle {
    /// Explicitly close the crafting table.
    pub fn close(self) {}
}
impl Deref for CraftingHandle {
    type Target = CraftingHandleRef;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Deref for CraftingHandleRef {
    type Target = ContainerHandleRef;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for CraftingHandle {
    fn drop(&mut self) {
        self.send_close();
    }
}
impl From<ContainerHandle> for CraftingHandle {
    fn from(handle: ContainerHandle) -> Self {
        Self(handle.get_ref_without_closing().into())
    }
}
impl From<ContainerHandleRef> for CraftingHandleRef {
    fn from(handle: ContainerHandleRef) -> Self {
        Self(handle)
    }
}

fn clicks_to_craft_recipe(
    menu: &Menu,
    tags: &TagContents,
    recipe: &RecipeData,
) -> Result<ClickOperations, CraftingError> {
    match recipe {
        RecipeData::CraftingShaped { pattern, .. } => clicks_to_craft_shaped(menu, tags, pattern),
        RecipeData::CraftingShapeless { ingredients, .. } => clicks_to_craft(
            menu,
            tags,
            &ingredients.iter().map(Into::into).collect::<Box<_>>(),
        ),
        _ => Err(CraftingError::UnknownRecipeKind),
    }
}
fn clicks_to_craft_shaped(
    menu: &Menu,
    tags: &TagContents,
    shaped: &ShapedRecipePattern,
) -> Result<ClickOperations, CraftingError> {
    let mut ingredients = Vec::new();
    for (y, row_items) in shaped.pattern.iter().enumerate() {
        for (x, key) in row_items.chars().enumerate() {
            if key == ' ' {
                continue;
            }
            // in theory this should never happen with a correct server and in
            // reality, we probably should just make this state impossible to
            // construct? vanilla might check this when deserializing, i don't
            // remember
            let ingredient = shaped
                .key
                .get(&key)
                .ok_or(CraftingError::MissingIngredients)?;
            ingredients.push(PlacedIngredient {
                ingredient,
                x_y: Some((x, y)),
            });
        }
    }

    clicks_to_craft(menu, tags, &ingredients)
}

#[derive(Clone, Debug)]
struct PlacedIngredient<'a> {
    ingredient: &'a Ingredient,
    /// `None` for unshaped
    x_y: Option<(usize, usize)>,
}
impl<'a> From<&'a Ingredient> for PlacedIngredient<'a> {
    fn from(ingredient: &'a Ingredient) -> Self {
        Self {
            ingredient,
            x_y: None,
        }
    }
}
fn clicks_to_craft(
    menu: &Menu,
    tags: &TagContents,
    ingredients: &[PlacedIngredient],
) -> Result<ClickOperations, CraftingError> {
    let kind = menu.kind();

    let menu_info = CraftingSlotsInfo::for_menu(kind)?;

    let mut clicks = Vec::new();

    let mut ingredients = ingredients.to_vec();
    let mut ordered_ingredients = Vec::new();

    let mut slots = Vec::new();
    for (slot_offset, slot) in menu_info.grid_slots.enumerate() {
        if !menu.slot(slot).unwrap().is_empty() {
            // make sure the crafting grid is empty
            clicks.push(ClickOperation::shift_click(slot))
            // yeahh this means we aren't considering these extra slots for
            // crafting but like whatever. they shouldn't be putting items here
            // anyway
        }

        slots.push(slot);

        let (x, y) = (
            slot_offset % menu_info.grid_width,
            slot_offset / menu_info.grid_width,
        );
        if let Some(ingredient_idx) = ingredients.iter().position(|i|
                // None means we just use the first possible ingredient. it's used for unshaped recipes
                i.x_y.map(|(i_x, i_y)| i_x == x && i_y == y).unwrap_or(true))
        {
            let ingredient = ingredients.remove(ingredient_idx).ingredient;
            ordered_ingredients.push(Some(ingredient));
        } else {
            ordered_ingredients.push(None);
            continue;
        };
    }

    if !ingredients.is_empty() {
        return Err(CraftingError::UnusedIngredients);
    }

    let candidate_slots = menu.player_slots_range();
    let mut candidate_slots_usage = vec![0; candidate_slots.clone().count()].into_boxed_slice();

    for (ingredient, dst) in ordered_ingredients.iter().zip(slots) {
        let Some(ingredient) = ingredient else {
            continue;
        };

        let mut found_matching_item = false;

        for (src, slot_usage) in candidate_slots
            .clone()
            .zip(candidate_slots_usage.iter_mut())
        {
            let item = menu.slot(src).unwrap();
            if !ingredient.allowed.contains(item.kind(), tags) {
                continue;
            }
            // don't use slots that we ran out of
            if *slot_usage == item.count() {
                continue;
            }

            *slot_usage += 1;
            found_matching_item = true;

            clicks.push(ClickOperation::left_click(src));
            clicks.push(ClickOperation::right_click(dst));
            clicks.push(ClickOperation::left_click(src));

            break;
        }

        if !found_matching_item {
            return Err(CraftingError::MissingIngredients);
        }
    }

    Ok(ClickOperations {
        clicks: clicks.into(),
        result_slot: menu_info.result,
    })
}

#[derive(Debug)]
struct ClickOperations {
    clicks: Box<[ClickOperation]>,
    result_slot: usize,
}

struct CraftingSlotsInfo {
    result: usize,
    grid_slots: RangeInclusive<usize>,
    grid_width: usize,
}
impl CraftingSlotsInfo {
    fn for_menu(kind: Option<MenuKind>) -> Result<Self, CraftingError> {
        let Some(kind) = kind else {
            return Ok(Self {
                result: inventory::Player::CRAFT_RESULT_SLOT,
                grid_slots: inventory::Player::CRAFT_SLOTS,
                grid_width: 2,
            });
        };

        Ok(match kind {
            MenuKind::Crafting => Self {
                result: Menu::CRAFTING_RESULT_SLOT,
                grid_slots: Menu::CRAFTING_GRID_SLOTS,
                grid_width: 3,
            },
            _ => return Err(CraftingError::NotACraftingMenu),
        })
    }
}

pub struct CandidateSlots {
    pub slots: Vec<SlotRef>,
}

#[derive(Error, Debug)]
pub enum CraftingError {
    #[error("Missing ingredients for recipe")]
    MissingIngredients,
    #[error("This type of recipe can't be crafted")]
    UnknownRecipeKind,
    #[error("Not in a crafting menu")]
    NotACraftingMenu,
    #[error("Not enough space for all crafting ingredients")]
    UnusedIngredients,

    #[error("No item appeared after placing the ingredients")]
    NoResult,

    #[error("Nothing changed in our inventory after crafting")]
    Timeout,

    #[error(transparent)]
    Container(#[from] ContainerError),
}
impl From<MissingComponentError> for CraftingError {
    fn from(e: MissingComponentError) -> Self {
        Self::Container(e.into())
    }
}
impl From<OpenContainerError> for CraftingError {
    fn from(e: OpenContainerError) -> Self {
        Self::Container(e.into())
    }
}
