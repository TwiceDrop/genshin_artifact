use super::{Families, Node, Piece, SetName};
use crate::{input::Slot, panel::Stat};

fn members(nodes: &[Node<'_>], index: usize, out: &mut Vec<usize>) {
    let node = &nodes[index];
    if let Some(children) = node.children {
        for child in children {
            members(nodes, child, out);
        }
    } else {
        out.push(node.item.id as usize);
    }
}

#[test]
fn repeated_set_families_cover_every_build_once_including_split_wildcards() {
    // Five different sets and three pieces of each set in each slot. Each
    // set pattern has exactly 3^5 distinct id tuples. Both one-pair and
    // all-singleton families exceed the chunk budget and need splitting.
    const SETS: [&str; 5] = [
        "BlizzardStrayer",
        "EmblemOfSeveredFate",
        "GladiatorsFinale",
        "Instructor",
        "NoblesseOblige",
    ];
    const WIDTH: usize = 15;
    let gear: [_; 5] = [
        Slot::Flower,
        Slot::Feather,
        Slot::Sand,
        Slot::Goblet,
        Slot::Head,
    ]
    .map(|slot| {
        (0..WIDTH)
            .rev()
            .map(|j| Piece {
                id: (slot as usize * WIDTH + j) as u64,
                slot,
                set: SetName::from(SETS[j % SETS.len()]),
                rolls: vec![(Stat::ElementalMastery, (j / 5) as f64)],
            })
            .collect::<Vec<_>>()
    });
    let pools = gear.each_ref().map(|slot| slot.iter().collect());
    let families = Families::new(&pools, vec![Stat::ElementalMastery], None);
    let mut seen = vec![false; WIDTH.pow(5)];
    let mut counts = [0usize; 7];
    while let Some(family) = families.next() {
        let pools = family.roots.map(|id| {
            let mut items = Vec::new();
            members(&families.nodes, id, &mut items);
            items
        });
        let mut count = 0;
        for mut ordinal in 0..pools.iter().map(Vec::len).product::<usize>() {
            let mut sets = [0; 5];
            let mut code = 0;
            let mut freq = [0; 5];
            for (slot, pool) in pools.iter().enumerate() {
                let id = pool[ordinal % pool.len()];
                ordinal /= pool.len();
                code = code * WIDTH + id % WIDTH;
                sets[slot] = id % SETS.len();
                freq[sets[slot]] += 1;
            }
            // A free slot contributes no set bonus exactly when its set
            // occurs once. Derive this directly from the concrete build.
            if (0..5).any(|i| (freq[sets[i]] == 1) != (family.free & (1 << i) != 0)) {
                continue;
            }
            freq.sort_unstable();
            let shape = match freq {
                [1, 1, 1, 1, 1] => 0,
                [0, 1, 1, 1, 2] => 1,
                [0, 0, 1, 1, 3] => 2,
                [0, 0, 0, 1, 4] => 3,
                [0, 0, 0, 0, 5] => 4,
                [0, 0, 1, 2, 2] => 5,
                [0, 0, 0, 2, 3] => 6,
                _ => unreachable!(),
            };
            counts[shape] += 1;
            assert!(!seen[code]);
            seen[code] = true;
            count += 1;
        }
        assert_eq!(count, family.size);
    }
    assert!(seen.into_iter().all(|hit| hit));
    assert_eq!(
        counts,
        [120, 1200, 600, 100, 5, 900, 200].map(|n| n * 3usize.pow(5))
    );
}
