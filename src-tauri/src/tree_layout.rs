use crate::family_graph::FamilyGraph;
use genealogy_core::model::{Relationship, Role};
use std::collections::{BTreeMap, VecDeque};

pub const PERSON_WIDTH: f32 = 125.0;
pub const PERSON_HEIGHT: f32 = 111.0;
pub const LAYER_HEIGHT: f32 = 177.0;
const STEP: f32 = 147.0;
const HOUSEHOLD_GAP: f32 = 26.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Point(pub f32, pub f32);

#[derive(Debug)]
pub struct PersonNode {
    pub person: usize,
    pub rank: i32,
    pub center: Point,
}

#[derive(Debug)]
pub struct Household {
    pub family: usize,
    pub rank: i32,
    pub joint: Point,
    pub rail: f32,
    pub partners: Vec<usize>,
    pub children: Vec<(usize, Relationship)>,
}

pub struct TreeLayout {
    pub people: Vec<PersonNode>,
    pub households: Vec<Household>,
    pub bands: Vec<Vec<usize>>,
    pub width: f32,
    pub height: f32,
}

pub fn arrange(graph: &FamilyGraph) -> TreeLayout {
    let ids: BTreeMap<_, _> = graph
        .people
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_str(), i))
        .collect();
    let Some(&root) = ids.get(graph.focus_id.as_str()) else {
        return TreeLayout {
            people: vec![],
            households: vec![],
            bands: vec![],
            width: 440.,
            height: 190.,
        };
    };
    let families: Vec<Vec<_>> = graph
        .families
        .iter()
        .map(|family| {
            family
                .data
                .members
                .iter()
                .filter_map(|member| {
                    ids.get(member.person_id.as_str())
                        .map(|&id| (id, member.role, member.relationship))
                })
                .collect()
        })
        .collect();
    let mut links = vec![vec![]; graph.people.len()];
    for (family, members) in families.iter().enumerate() {
        for &(person, role, _) in members {
            links[person].push((family, role));
        }
    }

    let mut ranks = vec![None; graph.people.len()];
    let mut visited = vec![false; families.len()];
    // Lay out disconnected families and unlinked people as well as the focus branch.
    let roots = std::iter::once(root).chain(0..graph.people.len());
    for seed in roots {
        if ranks[seed].is_some() {
            continue;
        }
        let mut queue = VecDeque::from([seed]);
        ranks[seed] = Some(0);
        while let Some(person) = queue.pop_front() {
            for &(family, role) in &links[person] {
                if std::mem::replace(&mut visited[family], true) {
                    continue;
                }
                let parent_rank =
                    ranks[person].unwrap_or_default() - i32::from(role == Role::Child);
                for &(relative, role, _) in &families[family] {
                    if ranks[relative].is_none() {
                        ranks[relative] = Some(parent_rank + i32::from(role == Role::Child));
                        queue.push_back(relative);
                    }
                }
            }
        }
    }

    // Only partners form a household block. Siblings remain independently positioned.
    let mut rows = BTreeMap::<i32, Vec<Vec<usize>>>::new();
    let mut placed = vec![false; ranks.len()];
    for (person, rank) in ranks.iter().copied().enumerate() {
        let Some(rank) = rank else {
            continue;
        };
        if std::mem::replace(&mut placed[person], true) {
            continue;
        }
        let mut block = vec![person];
        let mut offset = 0;
        while let Some(&partner) = block.get(offset) {
            for &(family, role) in &links[partner] {
                if role != Role::Partner {
                    continue;
                }
                for &(other, role, _) in &families[family] {
                    if role == Role::Partner
                        && ranks[other] == Some(rank)
                        && !std::mem::replace(&mut placed[other], true)
                    {
                        block.push(other);
                    }
                }
            }
            offset += 1;
        }
        rows.entry(rank).or_default().push(block);
    }

    let row_extent = |blocks: &[Vec<usize>]| {
        blocks
            .iter()
            .map(|block| block.len() as f32 * STEP)
            .sum::<f32>()
            + blocks.len().saturating_sub(1) as f32 * HOUSEHOLD_GAP
    };
    let initial_width = rows
        .values()
        .map(|row| row_extent(row))
        .fold(400., f32::max)
        + 40.;
    let first = *rows.keys().next().unwrap_or(&0);
    let last = *rows.keys().next_back().unwrap_or(&0);
    let height = (last - first) as f32 * LAYER_HEIGHT + PERSON_HEIGHT + 77.;
    let mut positions = vec![Point::default(); ranks.len()];
    let place_row = |rank: i32, blocks: &[Vec<usize>], positions: &mut [Point]| {
        let mut x = (initial_width - row_extent(blocks)) * 0.5 + STEP * 0.5;
        let y = 38. + (rank - first) as f32 * LAYER_HEIGHT;
        for block in blocks {
            for &person in block {
                positions[person] = Point(x, y);
                x += STEP;
            }
            x += HOUSEHOLD_GAP;
        }
    };
    for (&rank, blocks) in &rows {
        place_row(rank, blocks, &mut positions);
    }

    let neighboring_center = |person: usize, rank: i32, positions: &[Point]| {
        let mut center = 0.;
        let mut count = 0;
        for &(family, _) in &links[person] {
            for &(relative, _, _) in &families[family] {
                if ranks[relative] == Some(rank) {
                    center += positions[relative].0;
                    count += 1;
                }
            }
        }
        (count > 0).then(|| center / count as f32)
    };
    if let Some(blocks) = rows.get_mut(&0) {
        if let Some(index) = blocks.iter().position(|block| block.contains(&root)) {
            let block = blocks.remove(index);
            blocks.insert(blocks.len() / 2, block);
        }
        place_row(0, blocks, &mut positions);
    }

    // A missing parent contributes no anchor. Never mix a partner's provisional
    // x coordinate with evidence about which branch the couple belongs to.
    for _ in 0..3 {
        let sweeps = (first..0)
            .rev()
            .map(|rank| (rank, 1))
            .chain((first + 1..=last).map(|rank| (rank, -1)));
        for (rank, direction) in sweeps {
            let Some(blocks) = rows.get_mut(&rank) else {
                continue;
            };
            let target = |p: usize| neighboring_center(p, rank + direction, &positions);
            let anchor = |block: &Vec<usize>| {
                let mut count = 0;
                let sum = block
                    .iter()
                    .filter_map(|&p| target(p))
                    .inspect(|_| count += 1)
                    .sum::<f32>();
                if count == 0 {
                    positions[block[0]].0
                } else {
                    sum / count as f32
                }
            };
            blocks.sort_by(|a, b| anchor(a).total_cmp(&anchor(b)));
            if direction == -1 {
                for block in blocks.iter_mut() {
                    if block.len() > 2 {
                        // Keep the shared partner between two unions.
                        block.sort_by_key(|&p| {
                            links[p].iter().filter(|(_, r)| *r == Role::Partner).count()
                        });
                        let common = block.pop().unwrap();
                        block.insert(block.len().div_ceil(2), common);
                    } else if block.len() == 2 {
                        if let (Some(a), Some(b)) = (target(block[0]), target(block[1])) {
                            if a > b {
                                block.reverse();
                            }
                        }
                    }
                }
            }
            // Tuck unmarried siblings against their side of the couple.
            // A spouse's ancestors must not land between siblings.
            let mut attached = Vec::new();
            for single in blocks.iter().filter(|b| b.len() == 1) {
                let p = single[0];
                for &(family, role) in &links[p] {
                    if role != Role::Child {
                        continue;
                    }
                    if let Some((owner, left)) =
                        blocks.iter().filter(|b| b.len() > 1).find_map(|b| {
                            let i = b.iter().position(|q| {
                                families[family]
                                    .iter()
                                    .any(|&(r, role, _)| role == Role::Child && r == *q)
                            })?;
                            Some((b[0], i == 0))
                        })
                    {
                        attached.push((p, owner, left));
                        break;
                    }
                }
            }
            if !attached.is_empty() {
                blocks.retain(|b| !attached.iter().any(|(p, _, _)| *p == b[0]));
                let mut ordered = Vec::new();
                for b in blocks.drain(..) {
                    let owner = b[0];
                    let side = |left: bool| {
                        attached
                            .iter()
                            .filter(move |(_, id, l)| *id == owner && *l == left)
                            .map(|(p, _, _)| vec![*p])
                    };
                    ordered.extend(side(true));
                    ordered.push(b);
                    ordered.extend(side(false));
                }
                *blocks = ordered;
            }
            // Project the preferred positions onto the minimum-spacing constraint
            // by pooling adjacent violations. Partners may spread under two branches.
            let mut offsets = Vec::new();
            let mut pools: Vec<(usize, f32, f32)> = Vec::new();
            let mut x = 0.;
            for block in blocks.iter() {
                let mid = anchor(block);
                for (idx, &p) in block.iter().enumerate() {
                    let offset = (idx as f32 - (block.len() - 1) as f32 / 2.) * STEP;
                    let desired = if direction < 0 && block.iter().all(|&id| target(id).is_some()) {
                        target(p).unwrap()
                    } else {
                        mid + offset
                    };
                    let weight = if target(p).is_none() && block.len() == 1 {
                        0.15
                    } else {
                        1.
                    };
                    let mut pool = (1, (desired - x) * weight, weight);
                    while let Some(&(n, sum, w)) = pools.last() {
                        if sum / w <= pool.1 / pool.2 {
                            break;
                        }
                        pools.pop();
                        pool = (n + pool.0, sum + pool.1, w + pool.2);
                    }
                    pools.push(pool);
                    offsets.push((p, x));
                    x += STEP;
                }
                x += HOUSEHOLD_GAP;
            }
            let mut items = offsets.into_iter();
            for (count, sum, w) in pools {
                for (p, x) in items.by_ref().take(count) {
                    positions[p].0 = x + sum / w;
                }
            }
        }
        // Extra passes allow a newly placed sibling to guide the next row.
    }
    let left = positions.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
    let right = positions
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max);
    let width = (right - left + STEP + 50.).max(380.);
    for pos in &mut positions {
        pos.0 += (width - left - right) / 2.;
    }

    let mut people = Vec::new();
    let mut indices = vec![None; ranks.len()];
    for (person, rank) in ranks.iter().enumerate() {
        if let Some(rank) = *rank {
            indices[person] = Some(people.len());
            people.push(PersonNode {
                person,
                rank,
                center: positions[person],
            });
        }
    }
    let mut households = Vec::new();
    for (family, members) in families.iter().enumerate() {
        let mut partners = Vec::new();
        let mut children = Vec::new();
        for &(person, role, relationship) in members {
            let Some(index) = indices[person] else {
                continue;
            };
            match role {
                Role::Partner => partners.push(index),
                Role::Child => children.push((index, relationship)),
            }
        }
        if partners.len() + children.len() < 2 {
            continue;
        }
        let ports: Vec<_> = if partners.is_empty() {
            children.iter().map(|&(i, _)| people[i].center).collect()
        } else {
            partners.iter().map(|&i| people[i].center).collect()
        };
        let x = ports.iter().map(|point| point.0).sum::<f32>() / ports.len() as f32
            + if partners.len() == 1 { 68. } else { 0. };
        let y = ports
            .iter()
            .map(|point| point.1)
            .fold(f32::INFINITY, f32::min)
            + if partners.is_empty() { -22. } else { 31. };
        households.push(Household {
            family,
            rank: partners.first().map_or_else(
                || people[children[0].0].rank - 1,
                |&index| people[index].rank,
            ),
            joint: Point(x, y),
            rail: 0.,
            partners,
            children,
        });
    }
    // Disjoint horizontal tracks prevent unrelated stems from merging.
    let mut tracks = BTreeMap::<i32, Vec<Vec<(f32, f32)>>>::new();
    for home in &mut households {
        let mut span = (home.joint.0, home.joint.0);
        for &(child, _) in &home.children {
            let x = people[child].center.0;
            span = (span.0.min(x), span.1.max(x));
        }
        let lanes = tracks.entry(home.rank).or_default();
        let lane = lanes
            .iter()
            .position(|ranges| {
                ranges
                    .iter()
                    .all(|&(left, right)| span.1 + 4. < left || span.0 > right + 4.)
            })
            .unwrap_or(lanes.len());
        if lane == lanes.len() {
            lanes.push(Vec::new());
        }
        lanes[lane].push(span);
        home.rail = lane as f32;
    }
    for home in &mut households {
        let count = tracks[&home.rank].len() as f32;
        home.rail = (home.rail + 1.) / (count + 1.);
    }
    let mut bands = Vec::<Vec<usize>>::new();
    for row in rows.values() {
        let mut group = Vec::new();
        for block in row {
            let first = block[0];
            if let Some(&last) = group.last() {
                let siblings = links[first].iter().any(|&(f, role)| {
                    role == Role::Child
                        && families[f]
                            .iter()
                            .any(|&(p, r, _)| p == last && r == Role::Child)
                });
                if !siblings
                    || (block.len() > 1
                        && group.len() > 1
                        && group
                            .iter()
                            .any(|&p: &usize| links[p].iter().any(|&(_, r)| r == Role::Partner)))
                {
                    bands.push(std::mem::take(&mut group));
                }
            }
            group.extend(block.iter().copied());
        }
        if !group.is_empty() {
            bands.push(group)
        }
    }
    let bands = bands
        .into_iter()
        .map(|b| b.into_iter().filter_map(|i| indices[i]).collect())
        .collect();
    TreeLayout {
        people,
        bands,
        households,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{family_graph, store::Store};

    #[test]
    fn missing_grandparents_do_not_reverse_branches_or_merge_unrelated_stems() {
        use genealogy_core::model::{Entity, Kind, Member};
        // Two grandparents with both parents known on one side,
        // an unknown mother and a single great-grandfather on the other.
        let mut graph = FamilyGraph {
            focus_id: "0".into(),
            people: (0..16)
                .map(|id| Entity::new(id.to_string(), Kind::Person, id.to_string()))
                .collect(),
            families: vec![],
            details: Default::default(),
            truncated: false,
            sample_events: vec![],
        };
        for (child, parents) in [
            (0, vec![1, 2]),
            (1, vec![3, 4]),
            (2, vec![5, 6]),
            (3, vec![7, 8]),
            (4, vec![9, 10]),
            (5, vec![11, 12]),
            (11, vec![13]),
            (12, vec![14, 15]),
        ] {
            let mut family = Entity::new(format!("f{child}"), Kind::Family, "");
            family.data.members = parents
                .into_iter()
                .map(|p| Member {
                    person_id: p.to_string(),
                    role: Role::Partner,
                    relationship: Relationship::Biological,
                })
                .collect();
            family.data.members.push(Member {
                person_id: child.to_string(),
                role: Role::Child,
                relationship: Relationship::Biological,
            });
            graph.families.push(family);
        }
        for _ in 0..16 {
            graph.people.rotate_left(1);
            graph.families.reverse();
            let layout = arrange(&graph);
            assert_eq!(layout.people.len(), 16);
            for (i, home) in layout.households.iter().enumerate() {
                for other in layout
                    .households
                    .iter()
                    .skip(i + 1)
                    .filter(|o| o.rank == home.rank)
                {
                    let ends = |h: &Household| layout.people[h.children[0].0].center.0;
                    assert_eq!(home.joint.0 < other.joint.0, ends(home) < ends(other));
                    if home.rail == other.rail {
                        assert!(
                            home.joint.0.max(ends(home)) < other.joint.0.min(ends(other))
                                || other.joint.0.max(ends(other)) < home.joint.0.min(ends(home))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn both_parental_households_and_collateral_relatives_are_visible() -> crate::store::Result<()> {
        let temporary = tempfile::tempdir()?;
        let mut store = Store::create(&temporary.path().join("test.oftree"))?;
        store.import_bytes(family_graph::NATIVE_SAMPLE)?;
        let sample = family_graph::native_sample("")?.unwrap();
        let layout = arrange(&sample);
        let node = |name| {
            layout
                .people
                .iter()
                .find(|node| sample.people[node.person].title == name)
                .unwrap()
        };
        assert_eq!(
            node("Vittorio Belli").center.1,
            node("Nora Sereni").center.1
        );
        assert_eq!(
            node("Marta Belli").center.1,
            node("Lidia Valdieri").center.1
        );
        assert_eq!(
            node("Marta Belli").center.1 - node("Nora Sereni").center.1,
            LAYER_HEIGHT
        );
        assert_eq!(
            node("Bianca Belli").center.1 - node("Lidia Valdieri").center.1,
            LAYER_HEIGHT
        );
        let root_household = |partner: &str| {
            layout
                .households
                .iter()
                .find(|unit| {
                    unit.partners
                        .iter()
                        .any(|&i| sample.people[layout.people[i].person].title == partner)
                })
                .unwrap()
        };
        assert_eq!(
            root_household("Vittorio Belli").joint.0 < root_household("Giacomo Valdieri").joint.0,
            node("Leone Belli").center.0 < node("Ada Valdieri").center.0,
            "parents should sit under their own ancestors without crossing the couple's branches"
        );
        let saved = store.list(
            genealogy_core::model::Kind::Person,
            crate::store::Query {
                search: "Bianca Belli".into(),
                ..Default::default()
            },
        )?;
        let saved_graph = store.native_graph(&saved.rows[0].id, usize::MAX)?.unwrap();
        assert_eq!(saved_graph.people.len(), 19);
        assert!(!saved_graph.truncated);
        Ok(())
    }
}
