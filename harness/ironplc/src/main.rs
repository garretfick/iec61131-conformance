//! Runs every `<name>.st` + `<name>.trace` pair under a directory against the
//! IronPLC VM and reports pass/fail per cycle.
//!
//! Usage:
//!   conformance-ironplc [--ironplcc PATH] [--record] [--verbose] DIR_OR_FILE...
//!
//! `--record` prints, for each test, the record lines the VM actually
//! produced (same format as the .trace body) instead of comparing. It is how
//! the `conformance/undefined/*.trace` files were produced.
//!
//! Exit status: 0 when every conformant test passes (implementation-defined
//! traces never fail the run), 1 otherwise, 2 on a harness error.

mod trace;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ironplc_container::Container;
use ironplc_vm::{Clock, Vm, VmBuffers};
use ironplc_vm_variables::{Value as VmValue, ValueType, Variable, Variables};
use trace::{Expected, Status, Trace, Value};

/// Nanoseconds in one millisecond: a trace gives durations in milliseconds,
/// `VmValue::Duration` holds nanoseconds.
const NANOS_PER_MS: i128 = 1_000_000;

/// A clock that never advances: task execution time is not under test and
/// a constant clock disables the watchdog (see ironplc `vm/src/clock.rs`).
struct FrozenClock;
impl Clock for FrozenClock {
    fn now(&mut self) -> Duration {
        Duration::ZERO
    }
}

struct Options {
    ironplcc: PathBuf,
    record: bool,
    verbose: bool,
    paths: Vec<PathBuf>,
}

fn parse_args() -> Options {
    let mut o = Options {
        ironplcc: PathBuf::from("ironplcc"),
        record: false,
        verbose: false,
        paths: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--ironplcc" => o.ironplcc = PathBuf::from(args.next().expect("--ironplcc PATH")),
            "--record" => o.record = true,
            "--verbose" | "-v" => o.verbose = true,
            _ => o.paths.push(PathBuf::from(a)),
        }
    }
    if o.paths.is_empty() {
        eprintln!("usage: conformance-ironplc [--ironplcc PATH] [--record] [-v] DIR_OR_FILE...");
        std::process::exit(2);
    }
    o
}

fn collect_tests(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(p: &Path, out: &mut Vec<PathBuf>) {
        if p.is_dir() {
            let mut entries: Vec<_> = fs::read_dir(p).unwrap().flatten().map(|e| e.path()).collect();
            entries.sort();
            for e in entries {
                walk(&e, out);
            }
        } else if p.extension().map(|e| e == "st").unwrap_or(false) {
            out.push(p.to_path_buf());
        }
    }
    for p in paths {
        walk(p, &mut out);
    }
    out
}

/// The value a trace input stands for, as `Variable::write` takes it. The
/// API checks the kind and range against the variable's type; the harness
/// only adds SPEC.md's rule that a bit string literal has exactly the digits
/// of its type (2 for BYTE, 4 for WORD, 8 for DWORD).
fn input_value(var: &Variable, v: &Value) -> Result<VmValue, String> {
    Ok(match v {
        Value::Bool(b) => VmValue::Bool(*b),
        Value::Int(i) => VmValue::Int(i128::from(*i)),
        Value::Time(ms) => VmValue::Duration(i128::from(*ms) * NANOS_PER_MS),
        Value::Bits { v, digits } if bit_digits(var.value_type()) == Some(*digits) => {
            VmValue::Bits(*v)
        }
        Value::Real { v, .. } => VmValue::Real(*v),
        Value::Str(bytes) => VmValue::String(bytes.iter().map(|&b| char::from(b)).collect()),
        Value::Bits { .. } | Value::Any => {
            return Err(format!(
                "cannot store {v} into {} : {}",
                var.name(),
                var.type_name()
            ))
        }
    })
}

/// The number of hex digits a bit string of the given type is written with.
fn bit_digits(t: Option<ValueType>) -> Option<usize> {
    match t? {
        ValueType::Byte => Some(2),
        ValueType::Word => Some(4),
        ValueType::Dword => Some(8),
        ValueType::Lword => Some(16),
        _ => None,
    }
}

/// A value read from the VM as trace text (SPEC.md "Values"), which is also
/// what `ironplcvm run --dump-vars` prints: `TRUE`, `-5`, `16#00FF`,
/// `T#300ms`, `'ab$20c'`. A value that cannot be read shows as `<reason>`,
/// which no expected value matches.
fn render(var: &Variable, value: Result<VmValue, impl std::fmt::Display>) -> String {
    let t = var.value_type();
    match value {
        Err(e) => format!("<{e}>"),
        Ok(VmValue::Bool(true)) => "TRUE".into(),
        Ok(VmValue::Bool(false)) => "FALSE".into(),
        Ok(VmValue::Int(i)) => i.to_string(),
        Ok(VmValue::Bits(b)) => format!("16#{b:0w$X}", w = bit_digits(t).unwrap_or(16)),
        // A REAL is widened exactly, so narrowing it back gives the shortest
        // text that reads back as the same REAL.
        Ok(VmValue::Real(r)) if t == Some(ValueType::Real) => format!("{}", r as f32),
        Ok(VmValue::Real(r)) => format!("{r}"),
        Ok(VmValue::Duration(ns)) if t == Some(ValueType::Ltime) => {
            format!("LTIME#{}ms", ns / NANOS_PER_MS)
        }
        Ok(VmValue::Duration(ns)) => format!("T#{}ms", ns / NANOS_PER_MS),
        Ok(VmValue::String(s)) => {
            let latin1: Option<Vec<u8>> = s.chars().map(|c| u8::try_from(c).ok()).collect();
            match latin1 {
                Some(bytes) => trace::encode_string_literal(&bytes),
                None => format!("<{s:?} has a character beyond U+00FF>"),
            }
        }
        Ok(other) => format!("<{other:?}>"),
    }
}

enum Outcome {
    Pass,
    Fail(Vec<String>),
    /// implementation-defined trace that matched / differed
    Same,
    Differs(Vec<String>),
    Error(String),
}

fn run_test(st: &Path, opts: &Options) -> Outcome {
    let trace_path = st.with_extension("trace");
    let text = match fs::read_to_string(&trace_path) {
        Ok(t) => t,
        Err(e) => return Outcome::Error(format!("cannot read {}: {e}", trace_path.display())),
    };
    let trace: Trace = match trace::parse(&text) {
        Ok(t) => t,
        Err(e) => return Outcome::Error(format!("{}: {e}", trace_path.display())),
    };

    // Compile with the ironplcc CLI, so the harness tests the shipped
    // compiler and not an in-process build of it. ironplcc defaults to
    // strict ed.2; the suite is written against ed.3, so ask for strict
    // ed.3 (ed.3 syntax such as CONTINUE, no vendor extensions).
    let tmp = std::env::temp_dir().join(format!(
        "iec61131-conformance-{}-{}.iplc",
        std::process::id(),
        st.file_stem().unwrap().to_string_lossy()
    ));
    let out = match Command::new(&opts.ironplcc)
        .arg("compile")
        .arg("--dialect")
        .arg("iec61131-3-ed3")
        .arg("--output")
        .arg(&tmp)
        .arg(st)
        .output()
    {
        Ok(o) => o,
        Err(e) => return Outcome::Error(format!("cannot run {}: {e}", opts.ironplcc.display())),
    };
    if !out.status.success() {
        // A program the compiler rejects is a failed test, not a harness error:
        // every conformant program is valid IEC 61131-3.
        let msg = format!(
            "ironplcc failed to compile the program:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        return match trace.status {
            Status::Conformant => Outcome::Fail(vec![msg]),
            Status::ImplementationDefined => Outcome::Differs(vec![msg]),
        };
    }
    let bytes = fs::read(&tmp).expect("container written");
    let _ = fs::remove_file(&tmp);
    let container = match Container::read_from(&mut bytes.as_slice()) {
        Ok(c) => c,
        Err(e) => return Outcome::Error(format!("container read: {e}")),
    };
    // Variables are reached by name and by value through
    // ironplc-vm-variables, so the harness knows nothing of slots, the data
    // region or the debug section.
    let vars = match Variables::new(&container) {
        Ok(v) => v,
        Err(e) => return Outcome::Error(e.to_string()),
    };
    // `find` finds program and global variables alike. A SPEC.md version 2
    // name `inst.var` is looked up as `var`: IronPLC runs a single program
    // instance (ironplc#1613), so there is no ambiguity to resolve.
    let resolve = |name: &str| -> Result<Variable, String> {
        let bare = name.rsplit('.').next().unwrap_or(name);
        vars.find(bare).map_err(|e| format!("{name}: {e}"))
    };
    let inputs: Vec<Variable> = match trace.inputs.iter().map(|n| resolve(n)).collect() {
        Ok(v) => v,
        Err(e) => return Outcome::Error(e),
    };
    let outputs: Vec<Variable> = match trace.outputs.iter().map(|n| resolve(n)).collect() {
        Ok(v) => v,
        Err(e) => return Outcome::Error(e),
    };

    let mut bufs = VmBuffers::from_container(&container);
    let mut running = match Vm::new().load(&container, &mut bufs) {
        Ok(ready) => match ready.start() {
            Ok(r) => r,
            Err(ctx) => return Outcome::Error(format!("VM start trap: {}", ctx.trap)),
        },
        Err(trap) => return Outcome::Error(format!("VM load trap: {trap}")),
    };

    let mut clock = FrozenClock;
    let mut problems: Vec<String> = Vec::new();
    let mut recorded: Vec<String> = Vec::new();

    for rec in &trace.records {
        for (name, value) in &rec.inputs {
            let var = &inputs[trace.inputs.iter().position(|n| n == name).unwrap()];
            let written = input_value(var, value)
                .and_then(|v| var.write(&mut running, &v).map_err(|e| e.to_string()));
            if let Err(e) = written {
                return Outcome::Error(format!("cycle {}: write {name}: {e}", rec.cycle));
            }
        }
        let uptime = Duration::from_millis(rec.cycle * trace.period_ms);
        let scans_before = running.scan_count();
        let result = running.run_round(uptime, &mut clock);

        let input_part: String = rec
            .inputs
            .iter()
            .map(|(n, v)| format!(" {n}={v}"))
            .collect();

        match result {
            Err(ctx) => {
                let msg = format!("{}", ctx.trap);
                recorded.push(format!("{}{} => trap   # {msg}", rec.cycle, input_part));
                match &rec.expected {
                    Expected::Trap => {}
                    Expected::Outputs(_) => problems.push(format!(
                        "cycle {} (trace line {}): unexpected trap: {msg}",
                        rec.cycle, rec.line
                    )),
                }
                break;
            }
            Ok(()) => {
                if running.scan_count() == scans_before {
                    return Outcome::Error(format!(
                        "cycle {}: the VM ran no scan at t={uptime:?} (is the program freewheeling?)",
                        rec.cycle
                    ));
                }
                // keyed by the trace's own output names (`inst.var` in a
                // version 2 trace resolves to the bare `var` entry)
                let actual: Vec<(String, String)> = outputs
                    .iter()
                    .zip(trace.outputs.iter())
                    .map(|(var, trace_name)| {
                        (trace_name.to_ascii_lowercase(), render(var, var.read(&running)))
                    })
                    .collect();
                let out_part: String = actual.iter().map(|(n, v)| format!(" {n}={v}")).collect();
                recorded.push(format!("{}{} =>{}", rec.cycle, input_part, out_part));
                match &rec.expected {
                    Expected::Trap => problems.push(format!(
                        "cycle {} (trace line {}): expected a trap, VM completed the cycle with{}",
                        rec.cycle, rec.line, out_part
                    )),
                    Expected::Outputs(exp) => {
                        for (name, value) in exp {
                            if *value == Value::Any {
                                continue;
                            }
                            let got = &actual.iter().find(|(n, _)| n == name).unwrap().1;
                            let lreal = outputs
                                .iter()
                                .zip(trace.outputs.iter())
                                .any(|(var, tn)| {
                                    tn.eq_ignore_ascii_case(name)
                                        && var.value_type() == Some(ValueType::Lreal)
                                });
                            if !value.matches(got, lreal) {
                                problems.push(format!(
                                    "cycle {} (trace line {}): {name} expected {value}, got {got}",
                                    rec.cycle, rec.line
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    if opts.record {
        for l in &recorded {
            println!("{l}");
        }
    }
    match (trace.status, problems.is_empty()) {
        (Status::Conformant, true) => Outcome::Pass,
        (Status::Conformant, false) => Outcome::Fail(problems),
        (Status::ImplementationDefined, true) => Outcome::Same,
        (Status::ImplementationDefined, false) => Outcome::Differs(problems),
    }
}

fn main() {
    let opts = parse_args();
    let tests = collect_tests(&opts.paths);
    let (mut pass, mut fail, mut same, mut differs, mut errors) = (0, 0, 0, 0, 0);
    for st in &tests {
        let name = st.display();
        if opts.record {
            println!("### {name}");
        }
        match run_test(st, &opts) {
            Outcome::Pass => {
                pass += 1;
                println!("PASS    {name}");
            }
            Outcome::Same => {
                same += 1;
                println!("SAME    {name} (implementation-defined)");
            }
            Outcome::Fail(p) => {
                fail += 1;
                println!("FAIL    {name}");
                for l in p {
                    println!("        {l}");
                }
            }
            Outcome::Differs(p) => {
                differs += 1;
                println!("DIFFERS {name} (implementation-defined)");
                for l in p {
                    println!("        {l}");
                }
            }
            Outcome::Error(e) => {
                errors += 1;
                println!("ERROR   {name}: {e}");
            }
        }
        if opts.verbose {
            println!();
        }
    }
    println!(
        "\n{} tests: {pass} pass, {fail} fail, {same} same, {differs} differs, {errors} error",
        tests.len()
    );
    if fail > 0 || errors > 0 {
        std::process::exit(1);
    }
}
