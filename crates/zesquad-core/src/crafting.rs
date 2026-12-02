//! What crafting an item costs and makes, for a few recipes picked by hand: what the reagents
//! cost at the auction house (or a vendor) against what the product sells for. See
//! `docs/crafting.md`.

/// Where a reagent comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Bought at the auction house, or farmed and sold there.
    AuctionHouse,
    /// Sold by vendors: the item data's `purchase_price`.
    Vendor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reagent {
    pub item: u32,
    pub count: u64,
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    pub product: u32,
    /// Units one craft makes.
    pub makes: u64,
    pub profession: &'static str,
    /// The skill to learn it.
    pub skill: u32,
    pub reagents: &'static [Reagent],
}

const fn ah(item: u32, count: u64) -> Reagent {
    Reagent {
        item,
        count,
        source: Source::AuctionHouse,
    }
}

const fn vendor(item: u32, count: u64) -> Reagent {
    Reagent {
        item,
        count,
        source: Source::Vendor,
    }
}

/// The recipes priced, by product. Where each comes from is in `docs/crafting.md`.
pub const RECIPES: &[Recipe] = &[
    // Cerulean Dye: 2 Frilled Lichen and an Empty Vial.
    Recipe {
        product: 249_409,
        makes: 1,
        profession: "Alchemy",
        skill: 40,
        reagents: &[ah(249_399, 2), vendor(3371, 1)],
    },
    // Arcanite Bar (Transmute: Arcanite): a Thorium Bar and an Arcane Crystal.
    Recipe {
        product: 12360,
        makes: 1,
        profession: "Alchemy",
        skill: 275,
        reagents: &[ah(12359, 1), ah(12363, 1)],
    },
    // Mooncloth: 2 Felcloth.
    Recipe {
        product: 14342,
        makes: 1,
        profession: "Tailoring",
        skill: 250,
        reagents: &[ah(14256, 2)],
    },
];

/// The recipe that makes `product`, if it's one priced.
#[must_use]
pub fn recipe_for(product: u32) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.product == product)
}

/// The auction house's cut of a sale, in percent: Classic's 5% for a faction's own house. Not
/// verified on Forever.
pub const CUT_PERCENT: u64 = 5;

/// What a sale at `price` leaves after the house's cut, rounded up as the cut is rounded down.
/// Exact for any price: hundreds and the rest are cut apart, so nothing overflows.
#[must_use]
pub fn after_cut(price: u64) -> u64 {
    price - (price / 100 * CUT_PERCENT + price % 100 * CUT_PERCENT / 100)
}

/// One craft, priced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Costing {
    /// Each reagent with its price for one; `None` when it isn't known (not on sale).
    pub reagents: Vec<(Reagent, Option<u64>)>,
    /// All the reagents for one craft, when every price is known.
    pub cost: Option<u64>,
    /// What one craft's products sell for, before the house's cut.
    pub sells_for: Option<u64>,
    /// Buying the reagents and selling the product: what's left after the cut, less the cost.
    pub buying: Option<i64>,
    /// Crafting from reagents of your own instead of selling them (and buying the vendor's):
    /// the product's sale after the cut less what the reagents' sales would have left.
    pub own: Option<i64>,
}

/// Prices one craft of `recipe`, with `price` giving a unit's price for a reagent (the lowest
/// listing, or a vendor's) and `product` a unit of the product's.
#[must_use]
pub fn cost(
    recipe: &Recipe,
    price: impl Fn(&Reagent) -> Option<u64>,
    product: Option<u64>,
) -> Costing {
    let reagents: Vec<(Reagent, Option<u64>)> =
        recipe.reagents.iter().map(|r| (*r, price(r))).collect();
    let each = |given: fn(&Reagent, u64) -> u64| -> Option<u64> {
        reagents
            .iter()
            .map(|(r, p)| p.map(|p| given(r, p).saturating_mul(r.count)))
            .try_fold(0u64, |sum, p| p.map(|p| sum.saturating_add(p)))
    };
    let cost = each(|_, p| p);
    // Your own reagents would have fetched their price after the cut; the vendor's cost the same.
    let forgone = each(|r, p| match r.source {
        Source::AuctionHouse => after_cut(p),
        Source::Vendor => p,
    });
    let sells_for = product.map(|p| p.saturating_mul(recipe.makes));
    let net = sells_for.map(after_cut);
    let less = |a: Option<u64>, b: Option<u64>| {
        a.zip(b).map(|(a, b)| {
            i64::try_from(a).unwrap_or(i64::MAX) - i64::try_from(b).unwrap_or(i64::MAX)
        })
    };
    Costing {
        buying: less(net, cost),
        own: less(net, forgone),
        reagents,
        cost,
        sells_for,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn every_recipe_is_found_by_its_product_once() {
        for r in RECIPES {
            assert_eq!(recipe_for(r.product), Some(r));
            assert!(r.makes > 0 && !r.reagents.is_empty());
        }
        assert_eq!(recipe_for(2589), None);
    }

    #[test]
    fn a_craft_is_priced_buying_or_using_your_own() {
        // Cerulean Dye at 93s 78c; Frilled Lichen at 42s, the vial 4c from a vendor.
        let dye = recipe_for(249_409).unwrap();
        let price = |r: &Reagent| Some(if r.item == 249_399 { 4_200 } else { 4 });
        let c = cost(dye, price, Some(9_378));
        assert_eq!(c.cost, Some(8_404));
        assert_eq!(c.sells_for, Some(9_378));
        // 9,378 less the 5% cut (468) is 8,910.
        assert_eq!(c.buying, Some(8_910 - 8_404));
        // Two lichen would have left 3,990 each after the cut.
        assert_eq!(c.own, Some(8_910 - 2 * 3_990 - 4));
        assert_eq!(
            c.reagents,
            [(dye.reagents[0], Some(4_200)), (dye.reagents[1], Some(4))]
        );
    }

    #[test]
    fn a_price_missing_leaves_the_profit_unknown() {
        let mooncloth = recipe_for(14342).unwrap();
        let c = cost(mooncloth, |_| None, Some(100_000));
        assert_eq!((c.cost, c.buying, c.own), (None, None, None));
        assert_eq!(c.sells_for, Some(100_000));
        let c = cost(mooncloth, |_| Some(10), None);
        assert_eq!((c.cost, c.buying), (Some(20), None));
    }

    #[test]
    fn a_loss_is_negative() {
        let arcanite = recipe_for(12360).unwrap();
        let c = cost(arcanite, |_| Some(10_000), Some(10_000));
        assert_eq!(c.buying, Some(9_500 - 20_000));
    }

    proptest! {
        #[test]
        fn the_cut_is_five_percent_rounded_down_at_any_price(price in any::<u64>()) {
            let cut = u128::from(price) * u128::from(CUT_PERCENT) / 100;
            prop_assert_eq!(u128::from(after_cut(price)), u128::from(price) - cut);
        }

        #[test]
        fn absurd_prices_saturate_instead_of_overflowing(
            reagent in any::<u64>(),
            product in any::<u64>(),
        ) {
            for recipe in RECIPES {
                let c = cost(recipe, |_| Some(reagent), Some(product));
                prop_assert!(c.cost.is_some() && c.sells_for.is_some());
            }
        }
    }
}
