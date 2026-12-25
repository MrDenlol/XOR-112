//! XOR-112 native project container. All integers and IEEE-754 coordinates are little endian.
//! Lists and UTF-8 strings start with a u32 count. Versioned independently of the model.
use crate::{
    alu64::{Alu64, Operation, Word64},
    logic::t,
    model::{Bit, Circuit, Comment, Kind, Node, Wire, WirePath, MAX_NODES, MAX_WIRES},
    netlist::{Layout, Section},
};
pub(crate) const MAGIC: &[u8; 8] = b"XOR112\0\x01";
type Result<T> = std::result::Result<T, String>;
fn invalid() -> String {
    t(
        "Повреждённый или несовместимый файл XOR-112 BIN.",
        "Corrupt or incompatible XOR-112 BIN file.",
    )
    .into()
}
const KINDS: [Kind; 10] = [
    Kind::Input,
    Kind::Output,
    Kind::And,
    Kind::Or,
    Kind::Not,
    Kind::Nand,
    Kind::Nor,
    Kind::Xor,
    Kind::Xnor,
    Kind::Buffer,
];
struct Writer(Vec<u8>);
impl Writer {
    fn number(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes())
    }
    fn count(&mut self, len: usize) -> Result<()> {
        self.0
            .extend(u32::try_from(len).map_err(|_| invalid())?.to_le_bytes());
        Ok(())
    }
    fn text(&mut self, s: &str) -> Result<()> {
        self.count(s.len())?;
        self.0.extend(s.as_bytes());
        Ok(())
    }
    fn xy(&mut self, x: f32, y: f32) {
        self.0.extend(x.to_le_bytes());
        self.0.extend(y.to_le_bytes())
    }
    fn wire(&mut self, w: &Wire) {
        self.number(w.from);
        self.number(w.to);
        self.0.push(w.port as u8)
    }
}
pub(crate) fn encode(c: &Circuit) -> Result<Vec<u8>> {
    let mut w = Writer(MAGIC.to_vec());
    w.0.push(c.version as u8);
    w.text(&c.title)?;
    w.count(c.nodes.len())?;
    for n in &c.nodes {
        w.number(n.id);
        w.0.push(KINDS.iter().position(|k| *k == n.kind).unwrap() as u8);
        w.0.push(n.value.is_one() as u8);
        w.xy(n.x, n.y);
        w.text(&n.label)?;
    }
    w.count(c.wires.len())?;
    for v in &c.wires {
        w.wire(v)
    }
    w.count(c.wire_paths.len())?;
    for p in &c.wire_paths {
        w.wire(&p.wire);
        w.count(p.points.len())?;
        for [x, y] in &p.points {
            w.xy(*x, *y)
        }
    }
    w.count(c.comments.len())?;
    for comment in &c.comments {
        w.xy(comment.x, comment.y);
        w.text(&comment.text)?;
    }
    if let Some(a) = &c.alu64 {
        w.number(a.a.0);
        w.number(a.b.0);
        w.0.push(
            Operation::ALL
                .iter()
                .position(|x| *x == a.operation)
                .unwrap() as u8,
        );
    }
    if let Some(l) = &c.netlist {
        w.0.push(l.bits as u8);
        for bus in [
            &l.a,
            &l.b,
            &l.op,
            &l.result,
            &l.high,
            &l.remainder,
            &l.flags,
        ] {
            for &id in bus {
                w.number(id)
            }
        }
        w.count(l.sections.len())?;
        for s in &l.sections {
            w.text(&s.name)?;
            w.number(s.anchor)
        }
    }
    let crc = crc32fast::hash(&w.0);
    w.0.extend(crc.to_le_bytes());
    Ok(w.0)
}
struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (v, rest) = self.0.split_at_checked(N).ok_or_else(invalid)?;
        self.0 = rest;
        v.try_into().map_err(|_| invalid())
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take::<1>()?[0])
    }
    fn number(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn xy(&mut self) -> Result<[f32; 2]> {
        Ok([
            f32::from_le_bytes(self.take()?),
            f32::from_le_bytes(self.take()?),
        ])
    }
    fn wire(&mut self) -> Result<Wire> {
        Ok(Wire {
            from: self.number()?,
            to: self.number()?,
            port: self.byte()? as usize,
        })
    }
    fn count(&mut self, max: usize) -> Result<usize> {
        let n = u32::from_le_bytes(self.take()?) as usize;
        if n > max || n > self.0.len() {
            return Err(invalid());
        }
        Ok(n)
    }
    fn text(&mut self) -> Result<String> {
        let n = self.count(self.0.len())?;
        let (s, rest) = self.0.split_at(n);
        self.0 = rest;
        std::str::from_utf8(s)
            .map(str::to_owned)
            .map_err(|_| invalid())
    }
    fn bus(&mut self, n: usize) -> Result<Vec<u64>> {
        (0..n).map(|_| self.number()).collect()
    }
}
pub(crate) fn decode(bytes: &[u8]) -> Result<Circuit> {
    if bytes.len() < 13 || !bytes.starts_with(MAGIC) {
        return Err(invalid());
    }
    let (main, crc) = bytes.split_at(bytes.len() - 4);
    if crc != crc32fast::hash(main).to_le_bytes() {
        return Err(invalid());
    }
    let mut r = Reader(&main[MAGIC.len()..]);
    let mut c = Circuit {
        version: r.byte()? as u32,
        title: r.text()?,
        ..Default::default()
    };
    for _ in 0..r.count(MAX_NODES)? {
        let id = r.number()?;
        let kind = *KINDS.get(r.byte()? as usize).ok_or_else(invalid)?;
        let value = match r.byte()? {
            0 => Bit::Zero,
            1 => Bit::One,
            _ => return Err(invalid()),
        };
        let [x, y] = r.xy()?;
        c.nodes.push(Node {
            id,
            kind,
            value,
            x,
            y,
            label: r.text()?,
        });
    }
    for _ in 0..r.count(MAX_WIRES)? {
        c.wires.push(r.wire()?)
    }
    for _ in 0..r.count(MAX_WIRES)? {
        let wire = r.wire()?;
        let points = (0..r.count(256)?)
            .map(|_| r.xy())
            .collect::<Result<Vec<_>>>()?;
        c.wire_paths.push(WirePath { wire, points });
    }
    for _ in 0..r.count(1024)? {
        let [x, y] = r.xy()?;
        c.comments.push(Comment {
            x,
            y,
            text: r.text()?,
        })
    }
    match c.version {
        1 => {}
        2 => {
            c.alu64 = Some(Alu64 {
                a: Word64(r.number()?),
                b: Word64(r.number()?),
                operation: *Operation::ALL.get(r.byte()? as usize).ok_or_else(invalid)?,
            })
        }
        3 => {
            let bits = r.byte()? as usize;
            if !(2..=64).contains(&bits) {
                return Err(invalid());
            }
            let mut l = Layout {
                bits,
                a: r.bus(bits)?,
                b: r.bus(bits)?,
                op: r.bus(3)?,
                result: r.bus(bits)?,
                high: r.bus(bits)?,
                remainder: r.bus(bits)?,
                flags: r.bus(6)?,
                sections: vec![],
            };
            for _ in 0..r.count(32)? {
                l.sections.push(Section {
                    name: r.text()?,
                    anchor: r.number()?,
                })
            }
            c.netlist = Some(l)
        }
        _ => return Err(invalid()),
    }
    if !r.0.is_empty() {
        return Err(invalid());
    }
    c.validate()?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_files_round_trip_and_check_integrity() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Данные.BIN");
        let mut c = Circuit::half_adder();
        c.comments.push(Comment {
            x: -1.25,
            y: 10.,
            text: "Проверка".into(),
        });
        c.wire_paths.push(WirePath {
            wire: c.wires[0],
            points: vec![[1., 2.], [3., 5.]],
        });
        for model in [c, crate::netlist::build(4), Circuit::legacy_alu64_example()] {
            crate::storage::save(&p, &model).unwrap();
            let mut bytes = std::fs::read(&p).unwrap();
            assert!(bytes.starts_with(MAGIC));
            assert_eq!(crate::storage::load(&p).unwrap(), model);
            for len in [0, 8, 12, bytes.len() - 1] {
                assert!(decode(&bytes[..len]).is_err())
            }
            bytes[10] ^= 1;
            assert!(decode(&bytes).is_err());
        }
    }
}
