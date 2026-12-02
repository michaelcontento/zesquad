//! A character's story, told from its Armory snapshots: levels reached, gear put on for the
//! first time, profession ranks trained. The same events Discord posts about, for every
//! fetch kept.

use std::collections::HashSet;

use crate::armory::{Craft, Item, Profession, craft_gains, new_items};

/// One thing that happened, and when it was first seen (Unix seconds).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub at: i64,
    pub event: Event,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Levelled {
        level: u64,
    },
    /// Uncommon or better gear never worn before, best first.
    Geared {
        gear: Vec<Item>,
    },
    Crafted {
        craft: Craft,
    },
}

/// The events in a character's snapshots from `since` on, newest first. Each list is one
/// endpoint's snapshots, oldest first, with when they were fetched. Earlier snapshots still
/// count as what came before: gear worn before `since` isn't new after it.
#[must_use]
pub fn history(
    levels: &[(i64, u64)],
    equipment: &[(i64, Vec<Item>)],
    professions: &[(i64, Vec<Profession>)],
    since: i64,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    for pair in levels.windows(2) {
        let ((_, was), (at, level)) = (pair[0], pair[1]);
        if level > was {
            entries.push(Entry {
                at,
                event: Event::Levelled { level },
            });
        }
    }
    let mut worn: HashSet<u64> = HashSet::new();
    for (i, (at, gear)) in equipment.iter().enumerate() {
        if i > 0 {
            let gear = new_items(gear, &worn, "uncommon");
            if !gear.is_empty() {
                entries.push(Entry {
                    at: *at,
                    event: Event::Geared { gear },
                });
            }
        }
        worn.extend(gear.iter().filter_map(|item| item.id));
    }
    for pair in professions.windows(2) {
        for craft in craft_gains(&pair[0].1, &pair[1].1) {
            entries.push(Entry {
                at: pair[1].0,
                event: Event::Crafted { craft },
            });
        }
    }
    entries.retain(|e| e.at >= since);
    // Newest first; at the same time, levels before gear before crafts, as the cards read.
    let rank = |e: &Event| match e {
        Event::Crafted { .. } => 2,
        Event::Geared { .. } => 1,
        Event::Levelled { .. } => 0,
    };
    entries.sort_by_key(|e| (std::cmp::Reverse(e.at), rank(&e.event)));
    entries
}

/// What some history adds up to, for a line about it: how many items were put on for the first
/// time, and the newest step in each profession, newest first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    pub new_items: usize,
    pub crafts: Vec<Craft>,
}

/// Sums up `entries`, newest first as [`history`] gives them.
#[must_use]
pub fn summarise(entries: &[Entry]) -> Summary {
    let mut summary = Summary::default();
    for entry in entries {
        match &entry.event {
            Event::Levelled { .. } => {}
            Event::Geared { gear } => summary.new_items += gear.len(),
            Event::Crafted { craft } => {
                if !summary
                    .crafts
                    .iter()
                    .any(|c| c.profession == craft.profession)
                {
                    summary.crafts.push(craft.clone());
                }
            }
        }
    }
    summary
}

/// The ids of the items in `entries` put on at `since` or later.
#[must_use]
pub fn new_since(entries: &[Entry], since: i64) -> HashSet<u64> {
    entries
        .iter()
        .filter(|e| e.at >= since)
        .flat_map(|e| match &e.event {
            Event::Geared { gear } => gear.iter().filter_map(|i| i.id).collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::armory::CraftStep;

    #[test]
    fn sums_up_items_and_the_newest_step_per_profession() {
        let craft = |profession: &str, step| Entry {
            at: 0,
            event: Event::Crafted {
                craft: Craft {
                    profession: profession.into(),
                    step,
                },
            },
        };
        let entries = [
            craft("Tailoring", CraftStep::Rank("Artisan")),
            Entry {
                at: 50,
                event: Event::Geared {
                    gear: vec![item(1, "rare"), item(2, "uncommon")],
                },
            },
            Entry {
                at: 40,
                event: Event::Levelled { level: 30 },
            },
            craft("Tailoring", CraftStep::Rank("Expert")),
            craft("Mining", CraftStep::Rank("Journeyman")),
            Entry {
                at: 10,
                event: Event::Geared {
                    gear: vec![item(3, "rare")],
                },
            },
        ];
        let summary = summarise(&entries);
        assert_eq!(summary.new_items, 3);
        let crafts: Vec<(&str, CraftStep)> = summary
            .crafts
            .iter()
            .map(|c| (c.profession.as_str(), c.step))
            .collect();
        assert_eq!(
            crafts,
            [
                ("Tailoring", CraftStep::Rank("Artisan")),
                ("Mining", CraftStep::Rank("Journeyman"))
            ]
        );
        assert_eq!(new_since(&entries, 20), HashSet::from([1, 2]));
        assert_eq!(summarise(&[]), Summary::default());
    }

    fn item(id: u64, quality: &str) -> Item {
        Item {
            id: Some(id),
            slot: "Head".into(),
            name: format!("Item {id}"),
            quality: quality.into(),
            level: None,
        }
    }

    fn tailoring(skill: u64, max: u64) -> Vec<Profession> {
        vec![Profession {
            name: "Tailoring".into(),
            skill,
            max,
        }]
    }

    #[test]
    fn tells_what_happened_newest_first() {
        let levels = [(10, 11), (20, 11), (30, 12), (40, 13)];
        let equipment = [
            (10, vec![item(1, "uncommon")]),
            (
                30,
                vec![item(1, "uncommon"), item(2, "rare"), item(3, "poor")],
            ),
            // Back into the first piece: not new.
            (35, vec![item(1, "uncommon")]),
        ];
        let professions = [(10, tailoring(70, 75)), (40, tailoring(75, 150))];
        assert_eq!(
            history(&levels, &equipment, &professions, 0),
            [
                Entry {
                    at: 40,
                    event: Event::Levelled { level: 13 }
                },
                Entry {
                    at: 40,
                    event: Event::Crafted {
                        craft: Craft {
                            profession: "Tailoring".into(),
                            step: CraftStep::Rank("Journeyman")
                        }
                    }
                },
                Entry {
                    at: 30,
                    event: Event::Levelled { level: 12 }
                },
                Entry {
                    at: 30,
                    event: Event::Geared {
                        gear: vec![item(2, "rare")]
                    }
                },
            ]
        );
        // From a later time on, only what happened since; the earlier gear still isn't new.
        assert_eq!(
            history(&levels, &equipment, &professions, 35),
            [
                Entry {
                    at: 40,
                    event: Event::Levelled { level: 13 }
                },
                Entry {
                    at: 40,
                    event: Event::Crafted {
                        craft: Craft {
                            profession: "Tailoring".into(),
                            step: CraftStep::Rank("Journeyman")
                        }
                    }
                },
            ]
        );
    }

    #[test]
    fn nothing_kept_is_no_history() {
        assert_eq!(history(&[], &[], &[], 0), []);
    }
}
