# What crafting an item makes

A few items' pages have a **Crafting it** panel: the recipe's reagents at the house's lowest
listings now, what the product sells for, and the profit. Only recipes picked by hand are
priced, in `zesquad_core::crafting::RECIPES`; the panel is laid out in `web.rs`.

## The recipes

| Product | Reagents | Skill | Where from |
|---------|----------|-------|------------|
| Cerulean Dye (249409) | 2 Frilled Lichen (249399), 1 Empty Vial (3371) | Alchemy 40 | Wowhead's Forever recipe list (screenshot, 2026-12-01); the vial told apart from Leaded and Crystal Vials by its icon (134864) |
| Arcanite Bar (12360) | 1 Thorium Bar (12359), 1 Arcane Crystal (12363) | Alchemy 275 | Classic's Transmute: Arcanite; not checked on Forever |
| Mooncloth (14342) | 2 Felcloth (14256) | Tailoring 250 | Classic's; not checked on Forever |

Each makes one. Battle.net's API has no recipe data for Forever that zesquad reads, so a recipe
is added by hand, with its source here.

## The figures

All per craft, at the house's latest snapshot:

- **Each reagent**: its lowest listing, or for one vendors sell (the vial) the item data's
  `purchase_price` for its `purchase_quantity`. Not on sale means no total and no profit.
- **Sells for**: the product's lowest listing. Matching it puts a listing first in line (see
  `selling.md`).
- **Profit buying the reagents**: the sale after the house's cut, less the reagents' cost.
- **Gain over selling your own reagents**: the sale after the cut, less what selling the
  auction-house reagents would have left after the cut, less the vendor's. For someone who
  farmed the reagents, this is the question: craft, or sell them as they are?
- **The cut** is 5% of each sale, Classic's for a faction's own house. Not verified on
  Forever. Deposits aren't counted: they come back when an auction sells.

## What it can't know

- **Lowest listings move.** A big batch sells lower than the cheapest listing now, and buying
  many reagents climbs past it. The selling panel's ladder shows how deep each price is.
- **Cooldowns.** Classic's Arcanite and Mooncloth can be made only every few days, which is
  what keeps their price up; the panel prices one craft and says nothing of how often.
- **Skill-ups** (the recipe's colours) are worth something while levelling and aren't counted.
