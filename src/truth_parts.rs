use crate::model::{Circuit, Kind};
use std::collections::{HashMap, HashSet};

impl Circuit {
    /// Independent, undirected connectivity components with at least one output.
    /// Drawing metadata is excluded: it is not needed to evaluate a truth table.
    pub fn truth_components(&self) -> Vec<Circuit> {
        let index: HashMap<_, _> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id, i))
            .collect();
        let mut parent: Vec<_> = (0..self.nodes.len()).collect();
        fn root(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        for w in &self.wires {
            if let (Some(&a), Some(&b)) = (index.get(&w.from), index.get(&w.to)) {
                let a = root(&mut parent, a);
                let b = root(&mut parent, b);
                parent[b] = a;
            }
        }
        let roots: Vec<_> = (0..self.nodes.len())
            .map(|i| root(&mut parent, i))
            .collect();
        let wanted: HashSet<_> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == Kind::Output)
            .map(|(i, _)| roots[i])
            .collect();
        let mut groups = Vec::<Circuit>::new();
        let mut group_index = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            let root = roots[i];
            if !wanted.contains(&root) {
                continue;
            }
            let group = *group_index.entry(root).or_insert_with(|| {
                groups.push(Circuit::default());
                groups.len() - 1
            });
            groups[group].nodes.push(n.clone());
        }
        for &w in &self.wires {
            if let Some(&i) = index.get(&w.from) {
                if let Some(&group) = group_index.get(&roots[i]) {
                    groups[group].wires.push(w);
                }
            }
        }
        for (i, g) in groups.iter_mut().enumerate() {
            let names = g
                .nodes
                .iter()
                .filter(|n| n.kind == Kind::Output)
                .take(3)
                .map(|n| {
                    if n.label.is_empty() {
                        format!("#{}", n.id)
                    } else {
                        n.label.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            g.title = format!("{} {} — {names}", crate::i18n::tr("Схема"), i + 1);
        }
        groups
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_tables_ignore_unrelated_inputs_and_bad_other_components() {
        let mut c = Circuit::half_adder();
        c.insert_template(crate::circuit_examples::Template::FullAdder, 1000., 0.)
            .unwrap();
        for _ in 0..50 {
            c.add(Kind::Input, 0., 0.).unwrap();
        }
        let parts = c.truth_components();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].truth_table().unwrap().rows.len(), 4);
        assert_eq!(parts[1].truth_table().unwrap().rows.len(), 8);
        let disconnected = c.add(Kind::Output, 0., 0.).unwrap();
        let parts = c.truth_components();
        assert_eq!(parts.len(), 3);
        assert!(parts[0].truth_table().is_ok());
        assert_eq!(parts[2].nodes[0].id, disconnected);
        assert!(parts[2].truth_table().is_err());
    }
    #[test]
    fn forty_eight_inputs_can_jump_to_the_last_page() {
        let mut c = Circuit::half_adder();
        for _ in 0..46 {
            c.add(Kind::Input, 0., 0.).unwrap();
        }
        let last = c.truth_table_page(usize::MAX).unwrap();
        assert_eq!(last.total_rows, 1usize << 48);
        assert_eq!(last.rows.len(), 256);
        assert!(last.rows.last().unwrap().0.iter().all(|b| b.is_one()));
        assert_eq!(
            last.rows.last().unwrap().1,
            vec![crate::model::Bit::Zero, crate::model::Bit::One]
        );
    }
}
