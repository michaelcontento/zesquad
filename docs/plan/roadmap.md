# Roadmap: from "a link" to "a thing friends use"

Draft, 2026-11-21. Not committed; a working plan.

## Where we are

The core loop works: make a squad, add characters, get Armory details, automatic tags and
background refresh. Auction prices are a bonus.

What's in the way for a friend group:

1. **Seeing a squad means you can edit it.** Anyone with the link can delete characters, so a
   squad can't be shared widely. This is the real reason for a public/private toggle.
2. **Nobody owns anything.** There's no "my squads"; you find a squad again only if you
   bookmarked it. Each friend types their characters in by hand, or someone types them in for
   them.
3. **The first screen is bare.** The front page is one form and says little about what you get.

## Target experience

You create a squad and drop an invite link in Discord. Four friends click it, log in, and add
their own characters in under two minutes, without you retyping names. Anyone you send the
read-only link to can look but can't change anything.

## Milestones

```
M0 polish quick wins ─┐
                      ├─> M1 Battle.net login ─> M2 members + visibility ─> M3 "my characters"
                      │                                      │
                      └──────── Track A: design ─────────────┼─> Track B: squad features
                                                             ├─> Track C: Discord pings
                                                             └─> Track D: running it for real
```

### M0: small fixes and first impressions

No accounts needed. Broken down in [m0.md](m0.md); approved without bulk adding characters.

M1 and M2 are broken down together in [m1-m2.md](m1-m2.md).

### M1: log in with Battle.net

- Battle.net OAuth (authorization code flow, see `docs/battlenet-api.md`), not email and
  password. Everyone in the group already has an account; we store no passwords, and it unlocks
  M3.
- Tables for users (Battle.net account id, BattleTag) and sessions. Replace the cookie scheme
  in `auth.rs` with real sessions. `ZESQUAD_PASSWORD` stays as an optional gate in front of the
  whole site.
- Squads get an owner. Existing squad links keep working, and an owner can "claim this squad".
- Privacy from the start (EU): store the BattleTag and nothing more; offer "delete my account".

### M2: members, invites and visibility

- Split viewing from editing. Roles: owner, member, viewer.
- Invite link: a separate token that makes you a member when you log in. The owner can make a
  new one, which stops the old one working.
- Visibility, three settings rather than two:
  - **Private**: only members can see the squad.
  - **Unlisted**: anyone with the view link can look but not edit. Today's behaviour minus
    editing; the default.
  - **Public**: listed on the site for anyone to browse.
- Existing squads become unlisted, and their old link becomes the invite link, so current users
  lose nothing.

M1 and M2 only pay off together: login without visibility controls gains friends nothing. Ship
them as one "accounts" release.

### M3: "my characters"

- Read `/profile/user/wow` with the player's token for their characters; "add my characters to
  this squad" as a list to tick.
- A character is marked as belonging to the person who added it, so "only the owner or that
  player can remove it" becomes possible.
- A dashboard: your squads, and your characters across all squads.

## Tracks

**A. Design** (can run alongside M1)
- A small design system: class colours, spacing and type sizes as CSS variables.
- Character cards with portraits (the media endpoint is already fetched).
- Roster as a compact table or as cards; sorting by level, item level, last played.
- Item icons and quality colours on gear.
- Something WoW-ish without copying Blizzard's look.

**B. Squad features** (after M2)
- Make-up summary: tanks, healers and DPS, and which classes are missing.
- Level and item level history, drawn like the auction sparkline.
- Free-text notes per character ("main tank Thursdays").
- A "ready for X" checklist, e.g. level 60 with item level above N.
- Export and import buttons for a squad: download its characters, tags and tag colours as a
  file, and start a new squad (or fill one) from such a file. Covers moving a roster between
  squads or servers, and bulk adding, which M0 left out since most people have about three
  characters.

**C. Discord pings** (high value, small effort)
- A webhook per squad: level-ups, someone reaching max level, a new character joining.
- Brings people back without anyone opening the site.

**D. Running it for real** (before strangers use it)
- Rate limiting on login and on adding characters.
- Backups: documented Litestream setup or nightly copies of the SQLite file.
- A privacy page and a link to the code.
- A cap on squads per user.

**E. Auction house tie-in** (optional)
- Material prices for members' professions; per-user watchlists.
- Only once people actually use `/auctions`.

## Not now

Email accounts, more than one region per squad, comments or chat, native apps.

## Order

M0, then M1 + M2 together as one release with Track A alongside, then M3, then C.

## Open decisions

1. Do people need to log in just to view a squad? Proposed: no, for unlisted and public squads.
2. Can members edit everything, or only their own characters? Proposed: everything, as today;
   lock down later if it causes trouble.
3. Does the shared `ZESQUAD_PASSWORD` stay? Proposed: yes, as an optional gate, no longer the
   main way in.
