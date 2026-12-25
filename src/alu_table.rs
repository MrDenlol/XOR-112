//! Evaluate one page in parallel. Each bit in a u64 represents a separate assignment.
use crate::{
    alu64::{Alu64, Operation, Word64},
    logic::t,
    model::{Circuit, Kind, NodeId},
};
use std::collections::{HashMap, HashSet};

pub const FLAGS: [&str; 6] = ["CARRY", "BORROW", "OVERFLOW", "DIV0", "BAD_OP", "VALID"];
pub fn mask(n: usize) -> u64 {
    u64::MAX >> (64 - n)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Address {
    pub a: u64,
    pub b: u64,
    pub op: u8,
}
impl Address {
    pub fn step(self, bits: usize, fixed: bool, back: bool) -> Option<Self> {
        let mut next = self;
        let edge = if back { 0 } else { mask(bits) };
        let shift = |v: u64| {
            if back {
                v.wrapping_sub(1)
            } else {
                v.wrapping_add(1)
            }
        };
        if !fixed {
            if self.op != if back { 0 } else { 7 } {
                next.op = shift(self.op as u64) as u8;
                return Some(next);
            }
            next.op = if back { 7 } else { 0 };
        }
        if self.b != edge {
            next.b = shift(self.b);
            return Some(next);
        }
        if self.a == edge {
            return None;
        }
        next.b = edge ^ mask(bits);
        next.a = shift(self.a);
        Some(next)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Row {
    pub input: Address,
    pub r: u64,
    pub hi: u64,
    pub rem: u64,
    pub flags: [bool; 6],
}
pub(crate) fn check_buses(c: &Circuit) -> Result<(), String> {
    let Some(l) = &c.netlist else { return Ok(()) };
    let pins: HashMap<_, _> = c.nodes.iter().map(|n| (n.id, n.kind)).collect();
    let mut seen = HashSet::new();
    for (bus, kind) in [
        (&l.a, Kind::Input),
        (&l.b, Kind::Input),
        (&l.op, Kind::Input),
        (&l.result, Kind::Output),
        (&l.high, Kind::Output),
        (&l.remainder, Kind::Output),
        (&l.flags, Kind::Output),
    ] {
        if bus
            .iter()
            .any(|id| pins.get(id) != Some(&kind) || !seen.insert(*id))
        {
            return Err(t(
                "Нарушена шина АЛУ. Проверьте входы, выходы и флаги.",
                "Incomplete ALU bus. Check inputs, outputs and flags.",
            )
            .into());
        }
    }
    Ok(())
}
pub(crate) fn complete(c: &Circuit) -> Result<(), String> {
    c.validate()?;
    check_buses(c)?;
    if c.nodes.iter().map(|n| n.kind.inputs()).sum::<usize>() != c.wires.len() {
        return Err(t(
            "Подключите все входные контакты схемы.",
            "Connect all input pins first.",
        )
        .into());
    }
    Ok(())
}
struct Program {
    words: Vec<u64>,
    gates: Vec<(usize, Kind, usize, usize)>,
    inputs: [Vec<usize>; 3],
    outputs: [Vec<usize>; 4],
}
pub struct Engine {
    pub bits: usize,
    pub current: Address,
    pub extra: usize,
    program: Option<Program>,
}
impl Engine {
    pub fn new(c: &Circuit) -> Result<Self, String> {
        complete(c)?;
        if let Some(alu) = &c.alu64 {
            return Ok(Self {
                bits: 64,
                current: Address {
                    a: alu.a.0,
                    b: alu.b.0,
                    op: Operation::ALL
                        .iter()
                        .position(|op| *op == alu.operation)
                        .unwrap() as u8,
                },
                extra: 0,
                program: None,
            });
        }
        let l = c
            .netlist
            .as_ref()
            .ok_or(t("Выберите схему АЛУ.", "Select an ALU circuit."))?;
        let ids: HashMap<NodeId, usize> =
            c.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let indices = |bus: &Vec<NodeId>| bus.iter().map(|id| ids[id]).collect::<Vec<_>>();
        let inputs = [indices(&l.a), indices(&l.b), indices(&l.op)];
        let outputs = [
            indices(&l.result),
            indices(&l.high),
            indices(&l.remainder),
            indices(&l.flags),
        ];
        let read = |bus: &[usize]| {
            bus.iter().enumerate().fold(0u64, |acc, (j, &i)| {
                acc | ((c.nodes[i].value.is_one() as u64) << j)
            })
        };
        let current = Address {
            a: read(&inputs[0]),
            b: read(&inputs[1]),
            op: read(&inputs[2]) as u8,
        };
        let words = c
            .nodes
            .iter()
            .map(|n| if n.value.is_one() { u64::MAX } else { 0 })
            .collect();
        let mut ports = vec![[0, 0]; c.nodes.len()];
        for w in &c.wires {
            ports[ids[&w.to]][w.port] = ids[&w.from]
        }
        let mut gates = Vec::with_capacity(c.nodes.len());
        let mut count = 0;
        for id in c.order()? {
            let i = ids[&id];
            let k = c.nodes[i].kind;
            if k == Kind::Input {
                count += 1;
                continue;
            }
            let [a, b] = ports[i];
            gates.push((i, k, a, b))
        }
        Ok(Self {
            bits: l.bits,
            current,
            extra: count - (2 * l.bits + 3),
            program: Some(Program {
                words,
                gates,
                inputs,
                outputs,
            }),
        })
    }
    pub fn page(&mut self, first: Address, fixed: bool) -> Vec<Row> {
        let mut rows: Vec<_> =
            std::iter::successors(Some(first), |r| r.step(self.bits, fixed, false))
                .take(64)
                .map(|input| Row {
                    input,
                    ..Default::default()
                })
                .collect();
        if let Some(p) = &mut self.program {
            for (bus, ids) in p.inputs.iter().enumerate() {
                for (j, &idx) in ids.iter().enumerate() {
                    p.words[idx] = rows.iter().enumerate().fold(0, |acc, (k, r)| {
                        let v = [r.input.a, r.input.b, r.input.op as u64][bus];
                        acc | (((v >> j) & 1) << k)
                    });
                }
            }
            for &(i, kind, ai, bi) in &p.gates {
                let (a, b) = (p.words[ai], p.words[bi]);
                p.words[i] = match kind {
                    Kind::And => a & b,
                    Kind::Or => a | b,
                    Kind::Xor => a ^ b,
                    Kind::Not => !a,
                    Kind::Nand => !(a & b),
                    Kind::Nor => !(a | b),
                    Kind::Xnor => !(a ^ b),
                    Kind::Buffer | Kind::Output => a,
                    Kind::Input => unreachable!(),
                }
            }
            for (j, row) in rows.iter_mut().enumerate() {
                let read = |bus: usize| {
                    p.outputs[bus]
                        .iter()
                        .enumerate()
                        .fold(0u64, |acc, (k, &i)| acc | (((p.words[i] >> j) & 1) << k))
                };
                row.r = read(0);
                row.hi = read(1);
                row.rem = read(2);
                let flags = read(3);
                row.flags = std::array::from_fn(|i| flags >> i & 1 != 0);
            }
        } else {
            for row in &mut rows {
                let Address { a, b, op } = row.input;
                if let Some(&operation) = Operation::ALL.get(op as usize) {
                    let r = Alu64 {
                        a: Word64(a),
                        b: Word64(b),
                        operation,
                    }
                    .evaluate();
                    row.r = r.low;
                    row.hi = r.high;
                    row.rem = r.remainder;
                    row.flags = [
                        r.carry,
                        r.borrow,
                        r.overflow,
                        r.divide_by_zero,
                        false,
                        !r.divide_by_zero,
                    ];
                } else {
                    row.flags[4] = true
                }
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_boundaries() {
        for n in [32, 64] {
            let max = mask(n);
            for fixed in [false, true] {
                let addr = Address {
                    a: max - 1,
                    b: max,
                    op: 7,
                };
                let next = addr.step(n, fixed, false).unwrap();
                assert_eq!(
                    (next.a, next.b, next.op),
                    (max, 0, if fixed { 7 } else { 0 })
                );
                assert_eq!(next.step(n, fixed, true), Some(addr));
                assert_eq!(
                    Address {
                        a: max,
                        b: max,
                        op: 7
                    }
                    .step(n, fixed, false),
                    None
                );
                assert_eq!(Address::default().step(n, fixed, true), None);
            }
        }
    }
    #[test]
    fn real_widths_and_legacy() {
        for n in [32, 64, 0] {
            let mut c = if n == 0 {
                Circuit::legacy_alu64_example()
            } else {
                crate::netlist::build(n)
            };
            let mut engine = Engine::new(&c).unwrap();
            let max = mask(engine.bits);
            let page = engine.page(
                Address {
                    a: max,
                    b: 0,
                    op: 0,
                },
                false,
            );
            assert_eq!(page.len(), 64);
            assert_eq!(page[3].flags, [false, false, false, true, false, false]);
            assert_eq!(page[5].flags, [false, false, false, false, true, false]);
            assert_eq!((page[8].r, page[8].hi), (0, 1));
            assert_eq!((page[18].r, page[18].hi), (max - 1, 1));
            assert_eq!((page[19].r, page[19].rem), (max / 2, 1));
            assert_eq!(page[20].r, mask(engine.bits / 2));
            assert_eq!(
                engine
                    .page(
                        Address {
                            a: max,
                            b: max,
                            op: 7
                        },
                        false
                    )
                    .len(),
                1
            );
            let row = engine.page(Address { a: 1, b: 2, op: 1 }, true)[0];
            assert_eq!(row.r, max);
            assert!(row.flags[1]);
            if let Some(l) = &c.netlist {
                let id = l.result[0];
                let source = l.a[0];
                c.wires.iter_mut().find(|w| w.to == id).unwrap().from = source;
                c.prune_wire_paths();
                let mut edited = Engine::new(&c).unwrap();
                assert_eq!(edited.page(Address { a: 1, b: 1, op: 0 }, true)[0].r, 3);
            }
        }
    }
}
