//! Structural Verilog-2001 for the editable circuit, including modified ALU gates.
use crate::{
    alu_table::{complete, FLAGS},
    logic::t,
    model::{Circuit, Kind, NodeId},
};
use std::{collections::HashMap, fmt::Write, path::Path};
pub fn export(path: &Path, c: &Circuit) -> Result<(), String> {
    let s = render(c)?;
    crate::storage::write_bytes(path, s.as_bytes())
}
pub fn render(c: &Circuit) -> Result<String, String> {
    complete(c)?;
    if c.alu64.is_some() {
        return render(&Circuit::alu64_example());
    }
    if !c.nodes.iter().any(|n| n.kind == Kind::Output) {
        return Err(t(
            "Добавьте выход для экспорта в Verilog.",
            "Add an output before exporting Verilog.",
        )
        .into());
    }
    let mut ports = vec![];
    let mut names = HashMap::<NodeId, String>::new();
    if let Some(l) = &c.netlist {
        for (dir, bus, name) in [
            ("input", &l.a, "A"),
            ("input", &l.b, "B"),
            ("input", &l.op, "OP"),
            ("output", &l.result, "R"),
            ("output", &l.high, "HI"),
            ("output", &l.remainder, "REM"),
        ] {
            ports.push(format!("{dir} wire [{}:0] {name}", bus.len() - 1));
            for (i, &id) in bus.iter().enumerate() {
                names.insert(id, format!("{name}[{i}]"));
            }
        }
        for (&id, name) in l.flags.iter().zip(FLAGS) {
            ports.push(format!("output wire {name}"));
            names.insert(id, name.to_string());
        }
    }
    let mut signals = String::new();
    let mut mapping = String::new();
    for n in &c.nodes {
        if names.contains_key(&n.id) {
            continue;
        }
        let name = if matches!(n.kind, Kind::Input | Kind::Output) {
            let dir = if n.kind == Kind::Input {
                "input"
            } else {
                "output"
            };
            let slug: String = n
                .label
                .chars()
                .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
                .collect();
            let suffix = slug.trim_matches('_');
            let mut s = format!(
                "{}_{}",
                if n.kind == Kind::Input { "in" } else { "out" },
                n.id
            );
            if !suffix.is_empty() {
                write!(s, "_{suffix}").unwrap()
            }
            ports.push(format!("{dir} wire {s}"));
            writeln!(mapping, "// {s} = {:?}", n.label).unwrap();
            s
        } else {
            let s = format!("w{}", n.id);
            writeln!(signals, "  wire {s};").unwrap();
            s
        };
        names.insert(n.id, name);
    }
    let mut text = format!(
        "// XOR-112 structural Verilog-2001\n{mapping}module xor112 (\n  {}\n);\n{signals}",
        ports.join(",\n  ")
    );
    let connections: HashMap<_, _> = c.wires.iter().map(|w| ((w.to, w.port), w.from)).collect();
    let kinds: HashMap<_, _> = c.nodes.iter().map(|n| (n.id, n.kind)).collect();
    for id in c.order()? {
        let k = kinds[&id];
        if k == Kind::Input {
            continue;
        }
        let x = &names[&connections[&(id, 0)]];
        let dest = &names[&id];
        let op = match k {
            Kind::Output | Kind::Buffer => {
                writeln!(text, "  assign {dest} = {x};").unwrap();
                continue;
            }
            Kind::Not => {
                writeln!(text, "  assign {dest} = ~{x};").unwrap();
                continue;
            }
            Kind::And | Kind::Nand => "&",
            Kind::Or | Kind::Nor => "|",
            Kind::Xor | Kind::Xnor => "^",
            Kind::Input => unreachable!(),
        };
        let inv = if matches!(k, Kind::Nand | Kind::Nor | Kind::Xnor) {
            "~"
        } else {
            ""
        };
        let y = &names[&connections[&(id, 1)]];
        writeln!(text, "  assign {dest} = {inv}({x} {op} {y});").unwrap();
    }
    text.push_str("endmodule\n");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn named_ports_and_gate_expressions() {
        let mut c = Circuit::half_adder();
        c.nodes[0].label = "module\nendmodule\n".into();
        let s = render(&c).unwrap();
        assert_eq!(s.lines().filter(|x| *x == "endmodule").count(), 1);
        assert!(s.contains("assign w3 = (in_1_module_endmodule ^ in_2_B);"));
        assert!(s.contains("assign w4 = (in_1_module_endmodule & in_2_B);"));
        assert!(s
            .lines()
            .any(|line| line.starts_with("  assign out_5") && line.ends_with(" = w3;")));
        c.wires.pop();
        assert!(render(&c).is_err());
    }
    #[test]
    fn bus_bits_and_edits() {
        let mut c = crate::netlist::build(4);
        let l = c.netlist.clone().unwrap();
        c.wires
            .iter_mut()
            .find(|w| w.to == l.result[2])
            .unwrap()
            .from = l.a[1];
        let s = render(&c).unwrap();
        assert!(s.contains("input wire [3:0] A,"));
        assert!(s.contains("input wire [2:0] OP,"));
        assert!(s.contains("assign R[2] = A[1];"));
        assert!(s.contains("output wire VALID"));
        assert_eq!(s.matches("  assign ").count(), c.nodes.len() - 11);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("alu.v");
        export(&p, &c).unwrap();
        assert_eq!(s, std::fs::read_to_string(p).unwrap());
    }
}
