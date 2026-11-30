# What to list an item at

An item's page starts with three prices to list it at, fast, typical and patient, the way
in-game helpers such as TSM or Goldwright suggest them, but from the hourly snapshots rather
than a scan. This explains how they're made and what they can't know.
(`zesquad_core::pricing`, laid out in `web.rs`.)

## The model

Commodities are bought by quantity, cheapest first. A listing at a price sells once every unit
under it is bought. So two things decide how long a listing waits:

- **What's ahead of it**: the units on sale under its price now. The house's latest dump has
  every auction (kept packed to estimate sales, see *Sales* in `design.md`), so the page reads
  the item's auctions from it and stacks them into a **ladder**: each price, its units, and how
  many are cheaper.
- **How fast buyers get through them**: the item's units bought an hour, from the sales
  estimated over the two weeks of snapshots kept, once six hours are compared.

`n` units ahead at `r` an hour is about `n / r` hours.

## The three prices

Each price undercuts a step of the ladder by a copper, the dearest step buyers would reach
within a time:

| Pace | Waits behind at most | Reads as |
|------|----------------------|----------|
| Fast | an hour of buying | gone this session |
| Typical | eight hours | gone by tomorrow |
| Patient | a day | the most it's likely to fetch |

- **Never dearer than buyers pay.** Each comparison of two dumps records the dearest unit that
  sold (`auction_sales.high`): for a commodity, how far up the ladder buying reached that hour.
  Steps above most hours' reach (the 90th percentile over two weeks) are someone's wishful
  listing, and a target only for nobody, so they're left out. Without it a slow day's patient
  price would undercut a 9g listing of a 1s item.
- **Without sales known**, only the fast price: undercutting the cheapest is the one thing
  that's sure to put a listing first in line.
- Two paces landing on the same step show once.
- **A vendor paying as much** is said: listing below what a vendor pays only costs the deposit.

Under the prices, the ladder's cheapest steps (down to the dearest pick and a few more), with
how long buyers take to reach each and which pick undercuts it.

## What it can't know

- **Others list under you.** The wait is the best case: new cheaper listings go ahead. For
  busy items the fast price is the safe one.
- **The sales are estimates.** Cancelled commodity auctions are left out when a cheaper one
  stayed up untouched (cheapest-first buying couldn't have reached them), but cancelling the
  cheapest still looks like a sale, so busy items read somewhat high. Before 2026-11-30 every
  cancel counted; those figures were dropped.
- **Gear isn't bought cheapest first.** Buyers pick a piece, its stats and level, so the ladder
  is a guide and the waits are rough.
- **Deposits and the house's cut aren't counted.** Their rules on Forever aren't verified.
- **The house's dump is up to an hour old**, and the page says when it was made.
