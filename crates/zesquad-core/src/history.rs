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
    /// The first fetch zesquad kept, at that level.
    FirstSeen {
        level: Option<u64>,
    },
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

/// The events in a character's snapshots, newest first. Each list is one endpoint's
/// snapshots, oldest first, with when they were fetched.
#[must_use]
pub fn history(
    levels: &[(i64, u64)],
    equipment: &[(i64, Vec<Item>)],
    professions: &[(i64, Vec<Profession>)],
) -> Vec<Entry> {
    let mut entries = Vec::new();
    let first = [
        levels.first().map(|l| l.0),
        equipment.first().map(|e| e.0),
        professions.first().map(|p| p.0),
    ]
    .into_iter()
    .flatten()
    .min();
    if let Some(at) = first {
        let level = levels.first().filter(|l| l.0 == at).map(|l| l.1);
        entries.push(Entry {
            at,
            event: Event::FirstSeen { level },
        });
    }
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
    // Newest first; at the same time, levels before gear before crafts, as the cards read.
    let rank = |e: &Event| match e {
        Event::FirstSeen { .. } => 3,
        Event::Crafted { .. } => 2,
        Event::Geared { .. } => 1,
        Event::Levelled { .. } => 0,
    };
    entries.sort_by_key(|e| (std::cmp::Reverse(e.at), rank(&e.event)));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::armory::CraftStep;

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
            history(&levels, &equipment, &professions),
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
                Entry {
                    at: 10,
                    event: Event::FirstSeen { level: Some(11) }
                },
            ]
        );
    }

    #[test]
    fn nothing_kept_is_no_history() {
        assert_eq!(history(&[], &[], &[]), []);
    }
}
