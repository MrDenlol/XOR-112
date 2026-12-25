//! Exhaustive binary logic tools. Each column packs 64 input assignments per word.
use crate::model::{Bit, Circuit, Kind, Node, NodeId, Wire};
use std::collections::{HashMap, HashSet};
use Kind::*;
pub fn t(ru: &'static str, en: &'static str) -> &'static str {
    if crate::i18n::is_english() {
        en
    } else {
        ru
    }
}
pub type Result<T> = std::result::Result<T, String>;
pub fn gates(c: &Circuit) -> usize {
    c.nodes
        .iter()
        .filter(|n| !matches!(n.kind, Input | Output))
        .count()
}
fn pins(c: &Circuit, k: Kind) -> Vec<&Node> {
    c.nodes.iter().filter(|n| n.kind == k).collect()
}
fn names(nodes: &[&Node]) -> Vec<String> {
    let mut seen = HashSet::new();
    nodes
        .iter()
        .map(|n| {
            let s = n.label.trim();
            let mut name = if s.is_empty() {
                format!("#{}", n.id)
            } else {
                s.to_owned()
            };
            while !seen.insert(name.clone()) {
                name.push_str(&format!(" #{}", n.id));
            }
            name
        })
        .collect()
}
pub fn bit(row: usize, n: usize, i: usize) -> bool {
    row & (1 << (n - i - 1)) != 0
}
pub struct Table {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    cols: Vec<Vec<u64>>,
}
impl Table {
    pub fn rows(&self) -> usize {
        1 << self.inputs.len()
    }
    pub fn at(&self, r: usize, i: usize) -> bool {
        self.cols[i][r / 64] & (1 << (r % 64)) != 0
    }
    pub fn forms(&self, i: usize) -> Result<[String; 2]> {
        if self.inputs.len() > 10 {
            return Err(t(
                "Для совершенных форм доступно до 10 входов.",
                "Canonical forms support up to 10 inputs.",
            )
            .into());
        }
        let mut terms = [vec![], vec![]];
        for r in 0..self.rows() {
            let one = self.at(r, i);
            let lits = self
                .inputs
                .iter()
                .enumerate()
                .map(|(j, name)| {
                    let label = if name.contains([' ', '&', '|', '(', ')', '!', '¬'])
                        || name == "0"
                        || name == "1"
                    {
                        format!("{name:?}")
                    } else {
                        name.clone()
                    };
                    if bit(r, self.inputs.len(), j) == one {
                        label
                    } else {
                        format!("¬{label}")
                    }
                })
                .collect::<Vec<_>>();
            terms[usize::from(!one)]
                .push(format!("({})", lits.join(if one { " & " } else { " | " })));
        }
        Ok([
            if terms[0].is_empty() {
                "0".into()
            } else {
                terms[0].join(" | ")
            },
            if terms[1].is_empty() {
                "1".into()
            } else {
                terms[1].join(" & ")
            },
        ])
    }
}
struct Net<'a> {
    order: Vec<NodeId>,
    nodes: HashMap<NodeId, &'a Node>,
    ports: HashMap<(NodeId, usize), NodeId>,
    input: Vec<&'a Node>,
    output: Vec<&'a Node>,
    values: HashMap<NodeId, Vec<u64>>,
}
impl<'a> Net<'a> {
    fn new(c: &'a Circuit) -> Result<Self> {
        if c.alu64.is_some() || c.netlist.is_some() || c.nodes.len() > 4096 {
            return Err(t(
                "Выберите обычную схему до 4096 элементов без АЛУ.",
                "Use a regular circuit with up to 4096 elements and no ALU.",
            )
            .into());
        }
        let input = pins(c, Input);
        let output = pins(c, Output);
        if input.is_empty() || input.len() > 16 || output.is_empty() || output.len() > 64 {
            return Err(t(
                "Нужно от 1 до 16 входов и от 1 до 64 выходов.",
                "Requires 1–16 inputs and 1–64 outputs.",
            )
            .into());
        }
        c.validate()?;
        if c.nodes.iter().map(|n| n.kind.inputs()).sum::<usize>() != c.wires.len() {
            return Err(t(
                "Подключите все входные контакты схемы.",
                "Connect all input pins first.",
            )
            .into());
        }
        let mut net = Self {
            input,
            output,
            order: c.order()?,
            nodes: c.nodes.iter().map(|n| (n.id, n)).collect(),
            ports: c.wires.iter().map(|w| ((w.to, w.port), w.from)).collect(),
            values: HashMap::new(),
        };
        let width = net.input.len();
        let rows = 1usize << width;
        let words = rows.div_ceil(64);
        for (i, n) in net.input.iter().enumerate() {
            let mut v = vec![0; words];
            for r in 0..rows {
                if bit(r, width, i) {
                    v[r / 64] |= 1u64 << (r % 64)
                }
            }
            net.values.insert(n.id, v);
        }
        for &id in &net.order {
            let k = net.nodes[&id].kind;
            if k == Input {
                continue;
            }
            let a = &net.values[&net.ports[&(id, 0)]];
            let b = if k.inputs() == 2 {
                &net.values[&net.ports[&(id, 1)]]
            } else {
                a
            };
            let mut v: Vec<u64> = a
                .iter()
                .zip(b)
                .map(|(&x, &y)| match k {
                    And => x & y,
                    Or => x | y,
                    Xor => x ^ y,
                    Not => !x,
                    Nand => !(x & y),
                    Nor => !(x | y),
                    Xnor => !(x ^ y),
                    _ => x,
                })
                .collect();
            if rows < 64 {
                v[0] &= (1u64 << rows) - 1
            }
            net.values.insert(id, v);
        }
        Ok(net)
    }
    fn table(&self) -> Table {
        Table {
            inputs: names(&self.input),
            outputs: names(&self.output),
            cols: self
                .output
                .iter()
                .map(|n| self.values[&n.id].clone())
                .collect(),
        }
    }
}
pub fn table(c: &Circuit) -> Result<Table> {
    Ok(Net::new(c)?.table())
}

pub struct Comparison {
    pub left: Table,
    pub right: Table,
    pub inputs: Vec<usize>,
    pub outputs: Vec<usize>,
    pub differences: Vec<(usize, usize)>,
}
fn mapping(left: &[String], right: &[String]) -> Vec<usize> {
    left.iter()
        .map(|s| right.iter().position(|v| s == v))
        .collect::<Option<_>>()
        .unwrap_or_else(|| (0..left.len()).collect())
}
pub fn compare(a: &Circuit, b: &Circuit) -> Result<Comparison> {
    let left = table(a)?;
    let right = table(b)?;
    let n = left.inputs.len();
    if n != right.inputs.len() || left.outputs.len() != right.outputs.len() {
        return Err(t(
            "Число входов и число выходов должны совпадать у обеих схем.",
            "Both circuits must have equal input counts and equal output counts.",
        )
        .into());
    }
    let inputs = mapping(&left.inputs, &right.inputs);
    let outputs = mapping(&left.outputs, &right.outputs);
    let mut differences = vec![];
    for r in 0..left.rows() {
        let mut rr = 0;
        for (i, &j) in inputs.iter().enumerate() {
            if bit(r, n, i) {
                rr |= 1 << (n - 1 - j)
            }
        }
        if outputs
            .iter()
            .enumerate()
            .any(|(i, &j)| left.at(r, i) != right.at(rr, j))
        {
            differences.push((r, rr))
        }
    }
    Ok(Comparison {
        left,
        right,
        inputs,
        outputs,
        differences,
    })
}

// The builder interns commutative gates and discards unused branches on completion.
#[derive(Default)]
struct Builder {
    c: Circuit,
    cache: HashMap<(Kind, NodeId, NodeId), NodeId>,
}
impl Builder {
    fn pin(&mut self, kind: Kind, label: &str, value: Bit) -> NodeId {
        let id = self.c.nodes.len() as u64 + 1;
        self.c.nodes.push(Node {
            id,
            kind,
            label: label.into(),
            x: 0.,
            y: 0.,
            value,
        });
        id
    }
    fn wire(&mut self, from: NodeId, to: NodeId, port: usize) {
        self.c.wires.push(Wire { from, to, port })
    }
    fn gate(&mut self, k: Kind, a: NodeId, b: NodeId) -> NodeId {
        let key = (k, a.min(b), a.max(b));
        if let Some(&v) = self.cache.get(&key) {
            return v;
        }
        let id = self.pin(k, "", Bit::Zero);
        self.wire(a, id, 0);
        if k.inputs() == 2 {
            self.wire(b, id, 1)
        }
        self.cache.insert(key, id);
        id
    }
    fn inv(&mut self, x: NodeId) -> NodeId {
        self.gate(Not, x, x)
    }
    // A complemented gate can be emitted directly. finish() removes the old
    // producer if nothing else consumes it, otherwise shared fan-out is retained.
    fn simplified(&mut self, k: Kind, a: NodeId, b: NodeId) -> NodeId {
        if k == Not {
            let producer = self.c.nodes[a as usize - 1].kind;
            let inverted = match producer {
                And => Nand,
                Or => Nor,
                Nand => And,
                Nor => Or,
                Xor => Xnor,
                Xnor => Xor,
                _ => return self.inv(a),
            };
            let mut ports = self.c.wires.iter().rev().filter(|w| w.to == a);
            let x = ports.next().unwrap().from;
            let y = ports.next().unwrap().from;
            return self.gate(inverted, x, y);
        }
        self.gate(k, a, b)
    }
    fn basis(&mut self, g: Kind, k: Kind, a: NodeId, b: NodeId) -> NodeId {
        if k == Not {
            return self.gate(g, a, a);
        }
        if matches!(k, Xor | Xnor) {
            let h = self.gate(g, a, b);
            let u = self.gate(g, a, h);
            let v = self.gate(g, b, h);
            let w = self.gate(g, u, v);
            return if (g == Nand) == (k == Xor) {
                w
            } else {
                self.gate(g, w, w)
            };
        }
        if k == g {
            return self.gate(g, a, b);
        }
        if (k == And && g == Nand) || (k == Or && g == Nor) {
            let v = self.gate(g, a, b);
            return self.gate(g, v, v);
        }
        let x = self.gate(g, a, a);
        let y = self.gate(g, b, b);
        let v = self.gate(g, x, y);
        if matches!(k, Nand | Nor) {
            self.gate(g, v, v)
        } else {
            v
        }
    }
    fn finish(mut self, labels: &[String], results: &[NodeId]) -> Result<Circuit> {
        for (s, &id) in labels.iter().zip(results) {
            let out = self.pin(Output, s, Bit::Zero);
            self.wire(id, out, 0);
        }
        let mut keep: HashSet<_> = self
            .c
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, Input | Output))
            .map(|n| n.id)
            .collect();
        for w in self.c.wires.iter().rev() {
            if keep.contains(&w.to) {
                keep.insert(w.from);
            }
        }
        self.c.nodes.retain(|n| keep.contains(&n.id));
        self.c.wires.retain(|w| keep.contains(&w.to));
        self.c.validate()?;
        Ok(self.c)
    }
    // Shannon expansion, skipping irrelevant inputs and recognizing complementary halves.
    fn synth(&mut self, vars: &[NodeId], bits: &[bool]) -> NodeId {
        let x = vars[0];
        if vars.len() == 2 {
            let gate = match bits {
                [true, true, true, false] => Some(Nand),
                [true, false, false, false] => Some(Nor),
                [true, false, false, true] => Some(Xnor),
                _ => None,
            };
            if let Some(k) = gate {
                return self.gate(k, x, vars[1]);
            }
        }
        let (lo, hi) = bits.split_at(bits.len() / 2);
        let constant = |v: &[bool]| v.iter().all(|&a| a == v[0]).then_some(v[0]);
        match (constant(lo), constant(hi)) {
            (Some(a), Some(b)) => match (a, b) {
                (false, true) => x,
                (true, false) => self.inv(x),
                (false, false) => self.gate(Xor, x, x),
                (true, true) => self.gate(Xnor, x, x),
            },
            (Some(a), None) => {
                let h = self.synth(&vars[1..], hi);
                if a {
                    let nx = self.inv(x);
                    self.gate(Or, nx, h)
                } else {
                    self.gate(And, x, h)
                }
            }
            (None, Some(b)) => {
                let l = self.synth(&vars[1..], lo);
                if b {
                    self.gate(Or, x, l)
                } else {
                    let nx = self.inv(x);
                    self.gate(And, nx, l)
                }
            }
            _ => {
                let l = self.synth(&vars[1..], lo);
                if lo == hi {
                    return l;
                }
                if lo.iter().zip(hi).all(|(a, b)| a != b) {
                    return self.gate(Xor, x, l);
                }
                let h = self.synth(&vars[1..], hi);
                let nx = self.inv(x);
                let u = self.gate(And, nx, l);
                let v = self.gate(And, x, h);
                self.gate(Or, u, v)
            }
        }
    }
}
pub fn build(inputs: &[String], outputs: &[String], rows: &[Vec<bool>]) -> Result<Circuit> {
    if !(1..=8).contains(&inputs.len())
        || !(1..=4).contains(&outputs.len())
        || rows.len() != 1 << inputs.len()
        || rows.iter().any(|r| r.len() != outputs.len())
    {
        return Err(t("Проверьте размер таблицы.", "Check the table dimensions.").into());
    }
    let mut b = Builder::default();
    b.c.title = t("Схема по таблице", "Circuit from table").into();
    let vars: Vec<_> = inputs.iter().map(|s| b.pin(Input, s, Bit::Zero)).collect();
    let results: Vec<_> = (0..outputs.len())
        .map(|i| b.synth(&vars, &rows.iter().map(|r| r[i]).collect::<Vec<_>>()))
        .collect();
    let c = b.finish(outputs, &results)?;
    let v = table(&c)?;
    if rows
        .iter()
        .enumerate()
        .any(|(i, r)| r.iter().enumerate().any(|(j, &bit)| bit != v.at(i, j)))
    {
        return Err(verification_error());
    }
    Ok(c)
}
fn verification_error() -> String {
    t(
        "Проверка результата не пройдена. Исходная схема сохранена на холсте.",
        "Verification failed. The canvas is unchanged.",
    )
    .into()
}

fn rewrite(net: &Net, basis: Option<Kind>, reverse: Option<bool>) -> Result<Circuit> {
    let mut b = Builder::default();
    let mut ids = HashMap::new();
    let mut vars = vec![];
    for n in &net.input {
        let id = b.pin(Input, &n.label, n.value);
        ids.insert(n.id, id);
        vars.push(id);
    }
    let mut results = vec![];
    if let Some(rev) = reverse {
        if rev {
            vars.reverse()
        }
        for n in &net.output {
            let bits = (0..1usize << vars.len())
                .map(|i| {
                    let r = if rev {
                        i.reverse_bits() >> (usize::BITS - vars.len() as u32)
                    } else {
                        i
                    };
                    net.values[&n.id][r / 64] & (1 << (r % 64)) != 0
                })
                .collect::<Vec<_>>();
            results.push(b.synth(&vars, &bits));
        }
    } else {
        let mut known = HashMap::<&[u64], NodeId>::new();
        for n in &net.input {
            known.insert(&net.values[&n.id], ids[&n.id]);
        }
        for &id in &net.order {
            let k = net.nodes[&id].kind;
            if k == Input {
                continue;
            }
            let x = ids[&net.ports[&(id, 0)]];
            let y = if k.inputs() == 2 {
                ids[&net.ports[&(id, 1)]]
            } else {
                x
            };
            let v = if matches!(k, Output | Buffer) {
                x
            } else if let Some(g) = basis {
                b.basis(g, k, x, y)
            } else if let Some(&v) = known.get(net.values[&id].as_slice()) {
                v
            } else {
                let v = b.simplified(k, x, y);
                known.insert(&net.values[&id], v);
                v
            };
            ids.insert(id, v);
        }
        results.extend(net.output.iter().map(|n| ids[&n.id]));
    }
    b.finish(
        &net.output
            .iter()
            .map(|n| n.label.clone())
            .collect::<Vec<_>>(),
        &results,
    )
}
pub fn transform(c: &Circuit, basis: Option<Kind>) -> Result<Option<Circuit>> {
    if !matches!(basis, None | Some(Nand | Nor)) {
        return Err(t("Выберите NAND или NOR.", "Choose NAND or NOR.").into());
    }
    let net = Net::new(c)?;
    let mut best = rewrite(&net, basis, None)?;
    if basis.is_none() {
        if net.input.len() <= 10 {
            for reverse in [false, true] {
                let alt = rewrite(&net, None, Some(reverse))?;
                if gates(&alt) < gates(&best) {
                    best = alt
                }
            }
        }
        if gates(&best) >= gates(c) {
            return Ok(None);
        }
    }
    best.title = c.title.clone();
    best.comments = c.comments.clone();
    if table(&best)?.cols != net.table().cols {
        return Err(verification_error());
    }
    Ok(Some(best))
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Expr {
    Var(usize),
    Val(bool),
    Op(KindKey, Box<Expr>, Box<Expr>),
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum KindKey {
    Neg,
    Buf,
    Conj,
    Disj,
    Parity,
}
use Expr::*;
use KindKey::*;
fn op(k: KindKey, a: Expr, b: Expr) -> Expr {
    Op(k, Box::new(a), Box::new(b))
}
fn neg(a: Expr) -> Expr {
    op(Neg, a, Val(false))
}
fn repr(e: &Expr, labels: &[String]) -> String {
    match e {
        Var(i) => {
            let l = &labels[*i];
            if l.contains([' ', '&', '|', '(', ')', '!', '¬']) || l == "0" || l == "1" {
                format!("{l:?}")
            } else {
                l.clone()
            }
        }
        Val(v) => u8::from(*v).to_string(),
        Op(Neg, a, _) => format!("¬{}", repr(a, labels)),
        Op(Buf, a, _) => format!("BUF({})", repr(a, labels)),
        Op(k, a, b) => format!(
            "({} {} {})",
            repr(a, labels),
            match k {
                Conj => "&",
                Disj => "|",
                _ => "XOR",
            },
            repr(b, labels)
        ),
    }
}
fn expression(net: &Net, id: NodeId, left: &mut usize, depth: usize) -> Result<Expr> {
    if depth > 64 || *left == 0 {
        return Err(t(
            "Для разбора выберите выход с выражением до 256 узлов и 64 уровней.",
            "For a walkthrough choose an expression up to 256 nodes and 64 levels.",
        )
        .into());
    }
    *left -= 1;
    let k = net.nodes[&id].kind;
    if k == Input {
        return Ok(Var(net.input.iter().position(|n| n.id == id).unwrap()));
    }
    let a = expression(net, net.ports[&(id, 0)], left, depth + 1)?;
    if k == Not {
        return Ok(neg(a));
    }
    if k == Output {
        return Ok(a);
    }
    if k == Buffer {
        return Ok(op(Buf, a, Val(false)));
    }
    let b = expression(net, net.ports[&(id, 1)], left, depth + 1)?;
    let e = op(
        match k {
            And | Nand => Conj,
            Or | Nor => Disj,
            _ => Parity,
        },
        a,
        b,
    );
    Ok(if matches!(k, Nand | Nor | Xnor) {
        neg(e)
    } else {
        e
    })
}
fn same(a: &Expr, b: &Expr) -> bool {
    fn normalized(x: &Expr) -> Expr {
        if let Op(k, l, r) = x {
            let a = normalized(l);
            let b = normalized(r);
            if !matches!(k, Neg | Buf) && a > b {
                op(*k, b, a)
            } else {
                op(*k, a, b)
            }
        } else {
            x.clone()
        }
    }
    normalized(a) == normalized(b)
}
fn complementary(a: &Expr, b: &Expr) -> bool {
    matches!(a,Op(Neg,x,_) if same(x,b)) || matches!(b,Op(Neg,x,_) if same(x,a))
}
fn rule(k: KindKey, a: &Expr, b: &Expr) -> Option<(&'static str, Expr)> {
    if k == Buf {
        return Some((t("Тождество буфера", "Buffer identity"), a.clone()));
    }
    if k == Neg {
        return match a {
            Val(v) => Some((t("Отрицание константы", "Negating a constant"), Val(!v))),
            Op(Neg, x, _) => Some((t("Двойное отрицание", "Double negation"), *x.clone())),
            Op(p @ (Conj | Disj), x, y)
                if matches!(**x, Op(Neg, _, _)) && matches!(**y, Op(Neg, _, _)) =>
            {
                Some((
                    t("Закон де Моргана", "De Morgan’s law"),
                    op(
                        if *p == Conj { Disj } else { Conj },
                        neg(*x.clone()),
                        neg(*y.clone()),
                    ),
                ))
            }
            _ => None,
        };
    }
    if same(a, b) {
        return Some(if k == Parity {
            (t("XOR одинаковых значений", "XOR cancellation"), Val(false))
        } else {
            (t("Идемпотентность", "Idempotence"), a.clone())
        });
    }
    if complementary(a, b) {
        return Some((t("Закон дополнения", "Complement law"), Val(k != Conj)));
    }
    for (x, y) in [(a, b), (b, a)] {
        if let Val(v) = x {
            if k == Parity && *v {
                return Some((t("XOR с единицей", "XOR with one"), neg(y.clone())));
            }
            if (k == Conj && !*v) || (k == Disj && *v) {
                return Some((t("Закон доминирования", "Domination"), x.clone()));
            }
            return Some((t("Нейтральный элемент", "Identity law"), y.clone()));
        }
        if k == Parity {
            continue;
        }
        let dual = if k == Conj { Disj } else { Conj };
        if let Op(p, u, v) = y {
            if *p != dual {
                continue;
            }
            if same(x, u) || same(x, v) {
                return Some((t("Поглощение", "Absorption"), x.clone()));
            }
            if let Op(q, i, j) = x {
                if *q != dual {
                    continue;
                }
                for (common, r) in [(u, v), (v, u)] {
                    for (other, s) in [(i, j), (j, i)] {
                        if same(common, other) {
                            return Some((
                                t("Распределительный закон", "Distributive law"),
                                op(dual, *common.clone(), op(k, *s.clone(), *r.clone())),
                            ));
                        }
                    }
                }
            }
        }
    }
    None
}
fn once(e: &mut Expr) -> Option<&'static str> {
    if let Op(k, a, b) = e {
        if let Some(law) = once(a).or_else(|| once(b)) {
            return Some(law);
        }
        if let Some((law, s)) = rule(*k, a, b) {
            *e = s;
            return Some(law);
        }
    }
    None
}
pub fn explain(c: &Circuit, out: usize) -> Result<Vec<(&'static str, String)>> {
    let net = Net::new(c)?;
    let names = names(&net.input);
    let output = net
        .output
        .get(out)
        .ok_or(t("Выберите выход", "Choose an output"))?;
    let mut e = expression(&net, output.id, &mut 256, 0)?;
    let mut steps = vec![(
        t("Исходное выражение", "Original expression"),
        repr(&e, &names),
    )];
    while let Some(law) = once(&mut e) {
        steps.push((law, repr(&e, &names)))
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn verify(c: &Circuit) {
        let net = table(c).unwrap();
        for p in 0..net.rows().div_ceil(256) {
            let t = c.truth_table_page(p).unwrap();
            for (r, (_, out)) in t.rows.iter().enumerate() {
                for (i, b) in out.iter().enumerate() {
                    assert_eq!(net.at(t.start_row + r, i), b.is_one())
                }
            }
        }
    }
    #[test]
    fn basis_truth_and_sharing() {
        let mut c = Circuit::half_adder();
        for k in [And, Or, Not, Xor, Xnor, Nand, Nor, Buffer] {
            let g = c.add(k, 0., 0.).unwrap();
            for port in 0..k.inputs() {
                c.connect(1 + port as u64, g, port).unwrap()
            }
            let out = c.add(Output, 0., 0.).unwrap();
            c.connect(g, out, 0).unwrap();
        }
        for source in [
            c,
            Circuit::full_adder(),
            Circuit::mux8(),
            Circuit::majority(),
        ] {
            verify(&source);
            for k in [Nand, Nor] {
                let b = transform(&source, Some(k)).unwrap().unwrap();
                assert!(b
                    .nodes
                    .iter()
                    .all(|n| matches!(n.kind, Input | Output) || n.kind == k));
                assert!(compare(&source, &b).unwrap().differences.is_empty());
                verify(&b);
            }
        }
    }
    fn labels(n: usize) -> Vec<String> {
        (0..n)
            .map(|i| ((b'A' + i as u8) as char).to_string())
            .collect()
    }
    #[test]
    fn every_three_variable_function() {
        for v in 0..256 {
            let rows = (0..8).map(|i| vec![v & (1 << i) != 0]).collect::<Vec<_>>();
            let c = build(&labels(3), &["Y".into()], &rows).unwrap();
            verify(&c);
            if let Some(b) = transform(&c, None).unwrap() {
                assert!(gates(&b) < gates(&c));
                assert!(compare(&b, &c).unwrap().differences.is_empty());
            }
        }
    }
    #[test]
    fn multiple_columns_and_limits() {
        let rows = (0..256usize)
            .map(|i| vec![i % 3 == 0, i.count_ones() == 4, i % 7 == 3, i > 100])
            .collect::<Vec<_>>();
        let mut c = build(&labels(8), &labels(4), &rows).unwrap();
        verify(&c);
        for _ in 0..8 {
            c.add(Input, 0., 0.).unwrap();
        }
        assert_eq!(table(&c).unwrap().rows(), 65536);
        assert!(table(&c).unwrap().forms(0).is_err());
        c.add(Input, 0., 0.).unwrap();
        assert!(table(&c).is_err());
        assert!(build(&[], &[], &[]).is_err());
        assert!(table(&Circuit::default()).is_err());
        let mut broken = Circuit::half_adder();
        broken.wires.pop();
        assert!(transform(&broken, None).is_err());
    }
    #[test]
    fn canonical_forms_and_matching() {
        let c = build(
            &labels(2),
            &["F".into()],
            &[vec![false], vec![true], vec![false], vec![false]],
        )
        .unwrap();
        assert_eq!(
            table(&c).unwrap().forms(0).unwrap(),
            ["(¬A & B)", "(A | B) & (¬A | B) & (¬A | ¬B)"]
        );
        let mut b = c.clone();
        b.nodes.swap(0, 1);
        assert!(compare(&c, &b).unwrap().differences.is_empty());
        b.nodes[0].label = "A".into();
        b.nodes[1].label = "B".into();
        assert_eq!(compare(&c, &b).unwrap().differences, [(1, 1), (2, 2)]);
        assert!(compare(&c, &Circuit::half_adder()).is_err());
        for v in [true, false] {
            let c = build(&labels(1), &["Y".into()], &[vec![v], vec![v]]).unwrap();
            assert_eq!(
                table(&c).unwrap().forms(0).unwrap()[usize::from(v)],
                u8::from(v).to_string()
            );
        }
    }
    #[test]
    fn complemented_gate_and_archive_round_trip() {
        let mut b = Builder::default();
        let a = b.pin(Input, "A", Bit::One);
        let x = b.pin(Input, "B", Bit::One);
        let g = b.gate(And, a, x);
        let y = b.inv(g);
        let c = b.finish(&["F".into()], &[y]).unwrap();
        let r = transform(&c, None).unwrap().unwrap();
        assert_eq!(gates(&r), 1);
        assert!(r.nodes.iter().any(|n| n.kind == Nand));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("simplified.binary");
        std::fs::write(&path, serde_json::to_vec(&r).unwrap()).unwrap();
        let reopened = crate::storage::load(&path).unwrap();
        assert_eq!(r, reopened);
        verify(&reopened);
    }
    #[test]
    fn distributivity_steps_and_reduction() {
        let mut b = Builder::default();
        let a = b.pin(Input, "A", Bit::One);
        let x = b.pin(Input, "B", Bit::Zero);
        let nx = b.inv(x);
        let p = b.gate(And, a, x);
        let q = b.gate(And, a, nx);
        let y = b.gate(Or, p, q);
        let c = b.finish(&["F".into()], &[y]).unwrap();
        let steps = explain(&c, 0).unwrap();
        assert_eq!(steps.len(), 4);
        assert_eq!(steps.last().unwrap().1, "A");
        let reduced = transform(&c, None).unwrap().unwrap();
        assert_eq!(gates(&reduced), 0);
        assert_eq!(reduced.nodes[0].value, Bit::One);
        assert!(transform(&reduced, None).unwrap().is_none());
        assert!(compare(&c, &reduced).unwrap().differences.is_empty());
    }
}
