use azalea_buf::AzBuf;
use azalea_codec::Codec;
use azalea_registry_builtin::builtin::{ItemKind, MobEffect, Potion, RecipeSerializer};
use indexmap::IndexMap;

use crate::{
    HolderSet,
    item::{
        components::{FireworkExplosionShape, TrimPattern, patch::DataComponentPatch},
        template::ItemStackTemplate,
    },
};

#[derive(Clone, Debug, Codec)]
#[codec(tag = "type", tag_as = RecipeSerializer)]
#[codec(default_snake_case_key)]
pub enum RecipeData {
    CraftingShaped {
        #[codec(flatten)]
        common_info: CommonInfo,
        #[codec(flatten)]
        book_info: CraftingBookInfo,
        #[codec(flatten)]
        pattern: ShapedRecipePattern,
        result: ItemStackTemplate,
    },
    CraftingShapeless {
        #[codec(flatten)]
        common_info: CommonInfo,
        #[codec(flatten)]
        book_info: CraftingBookInfo,
        result: ItemStackTemplate,
        ingredients: Vec<Ingredient>,
    },
    CraftingDye {
        #[codec(flatten)]
        common_info: CommonInfo,
        #[codec(flatten)]
        book_info: CraftingBookInfo,
        target: Ingredient,
        dye: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingImbue {
        #[codec(flatten)]
        common_info: CommonInfo,
        #[codec(flatten)]
        book_info: CraftingBookInfo,
        source: Ingredient,
        material: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingTransmute {
        #[codec(flatten)]
        common_info: CommonInfo,
        #[codec(flatten)]
        book_info: CraftingBookInfo,
        input: Ingredient,
        material: Ingredient,
        #[codec(optional, default = MinMaxBounds::from(1))]
        material_count: MinMaxBounds<i32>,
        result: TransmuteResult,
        #[codec(optional)]
        add_material_count_to_result: bool,
    },
    CraftingDecoratedPot {
        back: Ingredient,
        left: Ingredient,
        right: Ingredient,
        front: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingSpecialBookcloning {
        source: Ingredient,
        material: Ingredient,
        #[codec(optional, default = MinMaxBounds::new(0, 2))]
        allowed_generations: MinMaxBounds<i32>,
        result: ItemStackTemplate,
    },
    CraftingSpecialMapextending {
        map: Ingredient,
        material: Ingredient,
        result: TransmuteResult,
    },
    CraftingSpecialFireworkRocket {
        shell: Ingredient,
        fuel: Ingredient,
        star: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingSpecialFireworkStar {
        shapes: IndexMap<FireworkExplosionShape, Ingredient>,
        trail: Ingredient,
        twinkle: Ingredient,
        fuel: Ingredient,
        dye: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingSpecialFireworkStarFade {
        target: Ingredient,
        dye: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingSpecialBannerduplicate {
        banner: Ingredient,
        result: ItemStackTemplate,
    },
    CraftingSpecialShielddecoration {
        banner: Ingredient,
        target: Ingredient,
        result: ItemStackTemplate,
    },
    #[codec(unit)]
    CraftingSpecialRepairitem,
    Smelting(CookingRecipe),
    Blasting(CookingRecipe),
    Smoking(CookingRecipe),
    CampfireCooking(CookingRecipe),
    Stonecutting(SingleItemRecipe),
    SmithingTransform {
        #[codec(flatten)]
        common_info: CommonInfo,
        template: Ingredient,
        base: Ingredient,
        addition: Ingredient,
        result: ItemStackTemplate,
    },
    Brewing {
        input: PotionIngredient,
        reagent: PotionIngredient,
        output: ItemStackTemplate,
    },
    SmithingTrim {
        #[codec(flatten)]
        common_info: CommonInfo,
        template: Ingredient,
        base: Ingredient,
        addition: Ingredient,
        pattern: TrimPattern,
    },
}

#[derive(Clone, Debug, Codec)]
pub struct CommonInfo {
    #[codec(optional, default = true)]
    pub show_notification: bool,
}

#[derive(Clone, Debug, Codec, Default, PartialEq)]
pub struct BookInfo<C: Codec + Default + azalea_codec::Defaultable> {
    #[codec(optional)]
    pub category: C,
    #[codec(optional)]
    pub group: String,
}
azalea_codec::impl_defaultable!(<C: Codec + Default + azalea_codec::Defaultable + PartialEq> for BookInfo<C>);
#[derive(Clone, Debug, Default, Codec, PartialEq, Eq)]
#[codec(default_snake_case_key)]
pub enum CraftingBookCategory {
    Building,
    Redstone,
    Equipment,
    #[default]
    Misc,
}
azalea_codec::impl_defaultable!(CraftingBookCategory);
pub type CraftingBookInfo = BookInfo<CraftingBookCategory>;

#[derive(Clone, Debug, Default, Codec, PartialEq, Eq)]
#[codec(default_snake_case_key)]
pub enum CookingBookCategory {
    Food,
    Blocks,
    #[default]
    Misc,
}
azalea_codec::impl_defaultable!(CookingBookCategory);
pub type CookingBookInfo = BookInfo<CookingBookCategory>;

#[derive(Clone, Debug, Codec)]
pub struct ShapedRecipePattern {
    pub key: IndexMap<char, Ingredient>,
    pub pattern: Vec<String>,
}

#[derive(AzBuf, Codec, Clone, Debug, PartialEq)]
#[codec(transparent)]
pub struct Ingredient {
    pub allowed: HolderSet<ItemKind>,
}

#[derive(Codec, Clone, Debug, PartialEq)]
#[codec(try_from = ItemKind)]
pub struct TransmuteResult {
    #[codec(optional)]
    pub id: Option<ItemKind>,
    #[codec(optional, default = 1)]
    pub count: i32,
    #[codec(optional)]
    pub components: DataComponentPatch,
}
impl From<ItemKind> for TransmuteResult {
    fn from(item: ItemKind) -> Self {
        Self {
            id: Some(item),
            count: 1,
            components: Default::default(),
        }
    }
}

#[derive(Codec, Clone, Debug)]
pub struct CookingRecipe {
    #[codec(flatten)]
    pub common_info: CommonInfo,
    #[codec(flatten)]
    pub book_info: CookingBookInfo,

    pub ingredient: Ingredient,
    pub result: ItemStackTemplate,
    #[codec(optional)]
    pub experience: f32,
    pub cookingtime: i32,
}

#[derive(Codec, Clone, Debug)]
pub struct SingleItemRecipe {
    #[codec(flatten)]
    pub common_info: CommonInfo,
    pub ingredient: Ingredient,
    pub result: ItemStackTemplate,
}

#[derive(Codec, Clone, Debug, PartialEq, Default)]
#[codec(try_from = N)]
pub struct MinMaxBounds<N: Clone> {
    pub min: Option<N>,
    pub max: Option<N>,
}
azalea_codec::impl_defaultable!(<N: Clone + Codec + Default + PartialEq> for MinMaxBounds<N>);
impl<N: Clone> MinMaxBounds<N> {
    pub const ANY: Self = Self {
        min: None,
        max: None,
    };

    pub fn new(min: impl Into<Option<N>>, max: impl Into<Option<N>>) -> Self {
        Self {
            min: min.into(),
            max: max.into(),
        }
    }
}
impl<N: Clone> From<N> for MinMaxBounds<N> {
    fn from(exact: N) -> Self {
        Self {
            min: Some(exact.clone()),
            max: Some(exact),
        }
    }
}

#[derive(Codec, Clone, Debug)]
pub struct PotionIngredient {
    pub item: Ingredient,
    #[codec(optional)]
    pub potion_contents: Option<PotionsPredicate>,
}
#[derive(Codec, Clone, Debug)]
pub struct PotionsPredicate {
    #[codec(optional)]
    pub potions: Option<HolderSet<Potion>>,
    #[codec(optional)]
    pub effects: Option<CollectionPredicate<MobEffectsPredicate>>,
}
#[derive(Codec, Clone, Debug)]
pub struct CollectionPredicate<E: Codec> {
    #[codec(optional)]
    pub contains: Option<Vec<E>>,
    #[codec(optional)]
    pub count: Option<Vec<CollectionCountsPredicateEntry<E>>>,
    pub size: MinMaxBounds<i32>,
}

#[derive(Codec, Clone, Debug)]
pub struct CollectionCountsPredicateEntry<E: Codec> {
    pub test: E,
    pub count: MinMaxBounds<i32>,
}

#[derive(Codec, Clone, Debug)]
#[codec(transparent)]
pub struct MobEffectsPredicate {
    pub items: IndexMap<MobEffect, MobEffectInstancePredicate>,
}
#[derive(Codec, Clone, Debug)]
pub struct MobEffectInstancePredicate {
    #[codec(optional)]
    pub amplifier: MinMaxBounds<i32>,
    #[codec(optional)]
    pub duration: MinMaxBounds<i32>,
    #[codec(optional)]
    pub ambient: bool,
    #[codec(optional)]
    pub visible: bool,
}
