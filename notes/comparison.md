# Differential run: IronPLC vs matiec vs RuSTy (and Beremiz)

Updated: 2026-11-07. The same `.st` + `.trace` pairs across the pinned
runtimes below; missing evidence is shown as ERROR, not inferred from
another runtime. See `notes/fuzz-2026-11-07.md` for the latest search.

## Runtimes actually run

| runtime | version | how it was driven |
|---|---|---|
| IronPLC | commit `f94e8e7`, workspace 0.259.0, `ironplcc compile` + `ironplc_vm` and `ironplc_vm_variables` crates | `harness/ironplc` (Rust): inputs written and outputs read by name and value through `ironplc_vm_variables` per cycle, `run_round(uptime_us)` with simulated time |
| OpenPLC's matiec | OpenPLC_v3 commit `b5d4135`, `utils/matiec_src` (an older matiec snapshot), its `iec2c` and `lib` | `harness/matiec` with `--iec2c`/`--matiec-lib` pointing at the fork |
| STruC++ | Autonomy-Logic/STruCpp commit `225c93e` (v1.0.0), the ST to C++14 compiler of OpenPLC Runtime v4, built from source | `harness/strucpp` (Python): generated C++ driver, `IECVar::set/get`, `__CURRENT_TIME_NS` set per step |
| matiec (iec2c) | commit `dd35fae` (2026-11-15), built from source with `./configure && make` after `apt-get install flex` | `harness/matiec/run.py`: `iec2c -I lib prog.st` on the test plus a generated `CONFIGURATION` (one task, `INTERVAL := T#<period>ms`), a generated C driver sets `__CURRENT_TIME` and the `RES0__INST0.<VAR>.value` fields, calls `config_run__(tick)` once per record |
| 4diac | Eclipse 4diac IDE 3.3.0 (its Structured Text compiler, run headless through the `fordiac.*` Ant tasks) and FORTE 3.3.0 built as a shared library with CMake | `harness/4diac` (Python): each PROGRAM rewritten as a basic function block (`.fbt`, inputs/outputs/internals, the body as the algorithm of the state entered on `REQ`), FUNCTIONs as `.fct`, exported to C++ by the IDE, a generated driver fires `REQ` once per record against libforte; no clock (nothing in its scope reads one) |
| rk | adclz/rk commit `84b343d` (2026-12-06), Rust (Salsa, HIR/MIR), compiles a workspace to a WebAssembly component; built from source with `cargo build --release -p rk` | `harness/rk` (Rust): writes an rk workspace (`USING` lines for the `Std.*` namespaces prepended, a one-task CONFIGURATION appended to a bare PROGRAM), runs `rk compile`, extracts and hosts the scheduled core module on wasmtime 50.0.1 (the version `rk test` uses) with a simulated WASI monotonic clock, runs the program bodies in `rk.schedule` order, variables by name through rk's `debug_format` crate |
| RuSTy (plc) | commit `1c4371b` (2026-12-03), built with LLVM 21 from apt.llvm.org (`LLVM_SYS_211_PREFIX`, `LLVM_CONFIG`); stdlib built with `--features mock_time` | `harness/rusty/run.py`: the program is renamed `conf_prog`, ST accessor functions are appended, `plc -c` with the stdlib `.st` declarations as `-i` includes, a C driver calls `__mock_time_set_ns(cycle * period)` then the accessors. Note: in this build `TIME` is a 32-bit millisecond count (`ET` is `i32` in the IR) |
| truST | johannesPettersson80/trust-platform commit `a41c95a` (2026-12-07), Rust; compiles Structured Text to native code through its test harness, with the native toolchain folder of `scripts/native/build_toolchain_libraries.sh`; built from source with `cargo build --release -p trust-runtime --example conformance_driver` | `harness/trust/run.py`: truST's `conformance_driver` reads one record per line, writes the inputs, runs one scan at `cycle * period_ms` and prints the outputs; a CONFIGURATION runs with its own tasks |

Commands (from the suite root, `ironplc-src` symlink pointing at the IronPLC checkout):

```sh
cd harness/ironplc && cargo build --release && cd ../..
./harness/ironplc/target/release/iec61131-conformance-ironplc \
    --ironplcc ironplc-src/compiler/target/release/ironplcc --record conformance
python3 -I harness/matiec/run.py --iec2c /path/to/matiec/iec2c \
    --matiec-lib /path/to/matiec/lib --record conformance
python3 -I harness/rusty/run.py --plc /path/to/rusty/target/release/plc \
    --rusty-src /path/to/rusty --record conformance
```

Full outputs: `notes/evidence/ironplc-run.txt`, `notes/evidence/matiec-run.txt`,
`notes/evidence/rusty-run.txt`.

## Beremiz: not run, and why

The Beremiz repository (`github.com/beremiz/beremiz`, cloned) does have a
command-line entry point, `Beremiz_cli.py` (`build`, `transfer`, `run`,
with a `fake_wx` shim so wxPython is not needed to build). It was not used
for the differential run for three reasons:

1. its input is a Beremiz project directory (`plc.xml`, PLCopen XML), not a
   bare `.st` file; Beremiz generates the ST itself from the XML, so a
   PLCopen wrapper around each test would have been needed;
2. its compiler for the ST part is matiec's `iec2c`, the exact binary already
   run above, with Beremiz's own standard library (`NativeLib`) added; the
   function block semantics exercised here (`timer.txt`, `counter.txt`,
   `edge_detection.txt`, `bistable.txt` in `matiec/lib`) are matiec's;
3. its runtime (`targets/plc_main_head.c`) reads `__CURRENT_TIME` from the
   wall clock through `PLC_GetTime` and runs the task loop in real time;
   there is no simulated-time entry point, so a per-cycle trace could not be
   reproduced deterministically without patching its runtime.

So "matiec" below is, for the tested semantics, also what Beremiz executes.
A Beremiz run with a PLCopen wrapper and a patched `PLC_GetTime` is the
obvious next step and would only add coverage of Beremiz's task loop.

## Results

Legend: PASS/FAIL for `status: conformant` traces; SAME/DIFFERS for
`status: implementation-defined` traces, which record IronPLC's behaviour
when each trace was authored.
The table and the totals are generated from `notes/evidence/*-run.txt` by
`python3 -I harness/summarize.py` (the parenthesis gives the mismatching
cycles, or the stage that failed); only the `note` column is written by
hand and describes the versions at the time each observation was recorded.
See the verdict and evidence for the current result. CI checks the table is
in sync with the evidence.

<!-- results:begin -->

| test | IronPLC | matiec | OpenPLC's matiec | STruC++ | RuSTy | 4diac | rk | truST | note |
|---|---|---|---|---|---|---|---|---|---|
| timers/ton | PASS | PASS | PASS | PASS | **FAIL** (cycle 4) | **ERROR** (see evidence) | PASS | PASS | RuSTy raises Q one cycle late: Q = (elapsed > PT), not >= (other runtimes #1) |
| timers/tof | PASS | PASS | PASS | PASS | **FAIL** (cycles 5, 12) | **ERROR** (see evidence) | PASS | PASS | IronPLC starts an off-delay at power-up with IN never TRUE (findings #1); RuSTy drops Q one cycle late (other runtimes #1) |
| timers/tp | PASS | PASS | PASS | PASS | **FAIL** (cycles 4-8, 16) | **ERROR** (see evidence) | PASS | PASS | IronPLC retriggers while IN stays TRUE, and keeps ET = PT after the pulse with IN FALSE (findings #2, #3); RuSTy's pulse is one cycle long and, after a pulse that ended with IN already FALSE, the block is dead until IN goes TRUE then FALSE again (other runtimes #2) |
| edge/r_trig | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS |  |
| edge/f_trig | PASS | PASS | **FAIL** (cycle 0) | **FAIL** (cycle 0) | **FAIL** (cycle 0) | **ERROR** (see evidence) | PASS | PASS | ed.3 table 45 declares `VAR M : BOOL;` (FALSE) and its NOTE gives Q = TRUE on a first execution with CLK FALSE (findings #6, corrected 2026-11-02 after adclz/rk#117); runtimes that start M at TRUE report no edge at cycle 0 (IronPLC: ironplc#2565) |
| edge/sr_rs | PASS | PASS | PASS | PASS | **FAIL** (compile) | **ERROR** (see evidence) | PASS | PASS | RuSTy names the bistable inputs `SET1`/`RESET` and `SET`/`RESET1` instead of the standard `S1`/`R` and `S`/`R1` (ed.3 table 42), so a conformant program does not compile (other runtimes #3) |
| edge/power_on_clk_true | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | R_TRIG fires on a first evaluation with CLK TRUE, as the NOTE under ed.3 table 45 says; F_TRIG reports nothing whatever its initial M |
| counters/ctu | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | CV past PV depends on PVmax, which the NOTE under ed.3 table 46 leaves implementer specific: IronPLC and RuSTy count to 4, the others stop at PV; CV is not checked on that cycle (findings #7) |
| counters/ctd | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | CV below 0 depends on PVmin (implementer specific, NOTE under ed.3 table 46): IronPLC and RuSTy go to -1, the others stop at 0; CV is not checked on that cycle |
| counters/ctud | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | as ctd for CV below 0 (PVmin implementer specific, not checked); priorities (R over LD over counting) and the cancelling of simultaneous edges agree on all runtimes |
| counters/ctd_bounds | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | IronPLC wraps -32768 to 32767 on a CD edge (findings #9, ironplc#2332) |
| counters/ctud_bounds | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | IronPLC wraps 32767 to -32768 on a CU edge (findings #9) |
| control-flow/if_case | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| control-flow/for_exit | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| control-flow/while | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| control-flow/nested_exit | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| control-flow/case_expr | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| pou/function_call | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| pou/fb_two_instances | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS |  |
| pou/fb_input_retention | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS |  |
| pou/fb_input_defaults | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS |  |
| pou/function_var_not_retained | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| pou/fb_var_temp | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | IronPLC: VAR_TEMP in an FB is P9999 not implemented (findings #10, ironplc#1969) |
| pou/fb_en_eno | **FAIL** (compile) | PASS | PASS | **FAIL** (cycles 1-5) | **FAIL** (cycles 0-5) | **ERROR** (see evidence) | **FAIL** (cycles 0-5) | PASS | COUNT declares EN and ENO itself (ed.2 2.5.2.1a, ed.3 6.6.1.5) and ENO is read with `ENO =>` in the call (issue #16). IronPLC rejects the declaration `EN : BOOL`, EN being reserved (P0002, findings #14); RuSTy and rk accept it but run the body whatever EN is and leave ENO FALSE (RuSTy #5, rk #6); STruC++ declares its own ENO as well and the C++ does not build (STruC++ #21); matiec, its fork and truST pass |
| ops/precedence | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| ops/std_functions | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS |  |
| ops/std_functions_ext | PASS | PASS | PASS | PASS | **FAIL** (compile) | **FAIL** (see evidence) | **FAIL** (compile) | PASS | IronPLC passes since 0.252.0 (MAX and MIN with three inputs were P4018, findings #11, fixed by ironplc#2551); RuSTy: formal argument names on a standard function (`LIMIT(MN := ..)`) are E048 "Could not resolve reference to MN" (other runtimes #4) |
| ops/conversions | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| ops/time_arith | PASS | PASS | PASS | PASS | PASS | **FAIL** (see evidence) | PASS | PASS | matiec emits `_____time_add`/`_____time_sub` for `+`/`-` on TIME (`print_binary_function` adds `___` to a name that already starts with `__`), a symbol that does not exist, so on `3a41303` the program never builds (beremiz/matiec#40, PR #45; fixed upstream in 45f5f27); `T#1h2m3s4ms` was 1 ns short with #40 fixed (beremiz/matiec#44, seen on macOS arm64), and 7a86468 now rounds literal nanoseconds to the nearest: c316fe5 passes on Linux x86-64 |
| ops/literals | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| ops/bit_ops | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| data/array_internal | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| data/array_init | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| data/struct_internal | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | IronPLC: assigning a structure to a structure-typed field (`r.tl := q`) is P9999 not implemented (findings #13, ironplc#2550) |
| data/enum | PASS | PASS | PASS | PASS | PASS | **FAIL** (see evidence) | **FAIL** (compile) | PASS | 4diac: the forte_ng exporter rejects enumerated data types (4diac item 10) |
| ops/real_arith | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | binary32 arithmetic within the 1e-6 tolerance of SPEC.md |
| ops/real_functions | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | SQRT ABS EXP LN SIN COS |
| ops/real_power | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | EXPT and ** |
| ops/real_conversions | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | IronPLC truncates REAL_TO_INT and LREAL_TO_DINT instead of rounding to nearest (findings #16, ironplc#1813) |
| ops/real_compare | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |  |
| ops/lreal_precision | PASS | PASS | PASS | PASS | **FAIL** (cycles 0-3) | PASS | **FAIL** (cycles 0-3) | PASS | binary64 within 1e-12; RuSTy evaluates the untyped literals of `1.0E15 + 1.0` as REAL before widening, giving 999999986991104 (other runtimes #6) |
| strings/literals_escapes | PASS | PASS | PASS | PASS | PASS | PASS | **FAIL** (compile) | PASS |  |
| strings/declared_length | PASS | **FAIL** (compile) | **FAIL** (compile) | **FAIL** (cycles 0-1) | PASS | **ERROR** (see evidence) | **FAIL** (compile) | PASS | matiec: a `STRING[n]` variable is parsed but then "not declared in this scope" (stage3 visitors for `single_byte_string_var_declaration_c` are commented out; beremiz/matiec#42) |
| strings/functions | PASS | PASS | **FAIL** (cycles 0-3) | PASS | PASS | **FAIL** (cycle 3) | **FAIL** (compile) | PASS | matiec `3a41303`: `REPLACE(IN1, IN2, L, P)` copies only min(LEN(IN2), L) characters of IN2 (`__replace`, `iec_std_functions.h`), so with L = 1 'hYllo' instead of 'hYYllo' (beremiz/matiec#41, fixed upstream in 4454518 from PR #46) |
| strings/compare | PASS | PASS | **FAIL** (cycles 0-1) | PASS | PASS | PASS | PASS | PASS |  |
| strings/concat_assign | PASS | PASS | PASS | PASS | PASS | PASS | **FAIL** (compile) | PASS |  |
| config/globals_external | PASS | PASS | PASS | PASS | **ERROR** (configuration) | **ERROR** (configuration) | PASS | PASS | SPEC version 2; RuSTy's harness does not take configurations (RuSTy compiles one program) |
| config/two_periods | **FAIL** (compile) | PASS | PASS | PASS | **ERROR** (configuration) | **ERROR** (configuration) | PASS | PASS | IronPLC: one program instance only (findings #18, ironplc#1613) |
| config/priority_order | **FAIL** (compile) | PASS | **FAIL** (cycles 0-3) | **FAIL** (cycles 0-3) | **ERROR** (configuration) | **ERROR** (configuration) | PASS | PASS | matiec `3a41303` ran the tasks of a resource in declaration order, ignoring PRIORITY (`RES0_run__` in the generated res0.c; beremiz/matiec#43, PR #48), so the reader saw g one step late; fixed upstream in 7a7f933, the OpenPLC fork still does it |
| config/global_exchange | **FAIL** (compile) | PASS | PASS | PASS | **ERROR** (configuration) | **ERROR** (configuration) | PASS | PASS |  |
| config/event_single | **FAIL** (compile) | PASS | PASS | **ERROR** (SINGLE not driven) | **ERROR** (configuration) | **ERROR** (configuration) | PASS | PASS | IronPLC: P4047 SINGLE not supported (findings #18); matiec: an R_TRIG on the SINGLE input, one run per rising edge |
| undefined/int_overflow | SAME | SAME | SAME | SAME | SAME | SAME | SAME | **DIFFERS** (cycle 1) | all three wrap in two's complement |
| undefined/div_zero | SAME | SAME | SAME | SAME | SAME | **DIFFERS** (cycle 2) | SAME | SAME | IronPLC: VM trap "divide by zero"; matiec and RuSTy: native integer division, the process receives SIGFPE (the drivers report it as `trap`). All stop the scan; none computes `MOD`. matiec's `/` is a bare C division, so on AArch64 it returns 0 instead of trapping (beremiz/matiec#38, fix in PR #47); its `MOD` and `DIV()` are guarded |
| undefined/eval_order | SAME | SAME | SAME | SAME | SAME | **ERROR** (see evidence) | SAME | SAME | all three evaluate the left operand of `-` first |
| undefined/for_bound_modified | SAME | SAME | SAME | SAME | SAME | **DIFFERS** (cycles 0, 2) | **DIFFERS** (cycles 0, 2) | **DIFFERS** (compile) | all three re-read the final value on every iteration |
| undefined/ctu_pv_zero | SAME | **DIFFERS** (cycles 1-3) | **DIFFERS** (cycles 1-3) | **DIFFERS** (cycles 1-3) | SAME | **ERROR** (see evidence) | SAME | SAME | IronPLC counts (CV = 1, 2) with Q always TRUE; matiec never counts because `CV < PV` is false at PV = 0, Q always TRUE. Same Q, different CV |
| undefined/ton_pt_change | SAME | **DIFFERS** (cycles 5-11) | **DIFFERS** (cycles 5-11) | **DIFFERS** (cycles 5-11) | **DIFFERS** (cycles 3, 5-9) | **ERROR** (see evidence) | **DIFFERS** (cycles 5-8) | **DIFFERS** (cycles 5-9) | IronPLC and matiec raise Q as soon as PT drops below the elapsed time and keep Q TRUE when PT is later raised; but IronPLC's ET keeps climbing to the new PT (400..800 ms) while matiec freezes ET at the old PT (200 ms) once Q has risen. RuSTy is a third behaviour: Q is recomputed every cycle as elapsed > PT, so raising PT makes Q fall again (cycles 5 to 9) and it rises once more at 800 ms |
| undefined/for_var_after_loop | SAME | SAME | SAME | SAME | SAME | SAME | SAME | SAME | all leave the control variable at the first value that failed the test (n + 1), or at its initial value when the body never ran |
| undefined/timer_pt_zero | **DIFFERS** (cycle 0) | **DIFFERS** (cycle 0) | **DIFFERS** (cycle 0) | **DIFFERS** (cycle 0) | **DIFFERS** (cycle 0) | **ERROR** (see evidence) | **DIFFERS** (cycle 0) | **DIFFERS** (cycles 0-1, 3, 5-6) | with PT = 0 IronPLC switches one cycle after the edge, matiec and RuSTy on the edge's cycle; the recorded cycle-0 difference is findings #1 (TOF at power-up), the rest agrees (findings #12) |
| undefined/abs_int_min | SAME | SAME | SAME | SAME | SAME | SAME | SAME | **DIFFERS** (cycle 1) | ABS(-32768) and -(-32768) wrap to -32768 on all |
| undefined/dint_to_int_overflow | SAME | SAME | SAME | SAME | SAME | SAME | SAME | **DIFFERS** (cycle 1) | out-of-range *_TO_* truncate in two's complement on all |
| undefined/array_out_of_bounds | SAME | **DIFFERS** (cycle 2) | **DIFFERS** (cycle 2) | SAME | **DIFFERS** (cycle 2) | **DIFFERS** (see evidence) | SAME | SAME | IronPLC traps ("array index out of bounds"); matiec and RuSTy have no check and read past the array, both give v=4 (findings #15) |
| undefined/real_div_zero | SAME | SAME | SAME | SAME | SAME | **DIFFERS** (cycles 1-3) | SAME | **DIFFERS** (cycle 1) | inf, -inf, NaN on all, no trap (findings #17) |
| undefined/real_to_int_ties | **DIFFERS** (cycles 1, 3) | **DIFFERS** (cycles 1, 3) | **DIFFERS** (cycles 1, 3) | **DIFFERS** (cycles 0-4) | **DIFFERS** (cycles 0-4) | **DIFFERS** (cycles 1, 3) | **DIFFERS** (cycles 1, 3) | **DIFFERS** (cycles 1, 3) | three behaviours: IronPLC truncates (3.5 -> 3), matiec rounds half to even (3.5 -> 4, ed.2 2.5.1.5.1), RuSTy rounds half away from zero (2.5 -> 3, -2.5 -> -3) |
| undefined/string_truncate | SAME | **DIFFERS** (compile) | **DIFFERS** (compile) | SAME | SAME | **ERROR** (see evidence) | **DIFFERS** (compile) | **DIFFERS** (compile) | IronPLC truncates to the declared length; matiec cannot declare `STRING[n]` (see declared_length) |
| undefined/string_conversions | SAME | SAME | SAME | **ERROR** (build) | SAME | **DIFFERS** (see evidence) | **DIFFERS** (compile) | SAME | plain decimal, leading minus, on all |
| undefined/tasks_same_priority | **DIFFERS** (compile) | SAME | SAME | SAME | **ERROR** (configuration) | **ERROR** (configuration) | SAME | SAME | records matiec (IronPLC cannot run two instances): declaration order |
| control-flow/continue | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | ed.3 CONTINUE: matiec and the fork have it; IronPLC (findings #20) and STruC++ (STruC++ #10) do not parse it |
| control-flow/for_step | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | negative BY, overshooting BY, empty range: all agree |
| control-flow/return | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | RETURN in an FB and in a function, on all |
| data/array_2d | PASS | PASS | **FAIL** (compile) | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | two-dimensional array and array of a named array type with a nested initialiser: IronPLC accepts the nested initialiser since ironplc#2751 (findings #22), the OpenPLC fork crashes on it (fork #6) |
| data/array_of_struct | PASS | PASS | **FAIL** (compile) | PASS | PASS | PASS | PASS | PASS | structure initialisers inside an array initialiser: IronPLC (findings #22) and the OpenPLC fork (fork #7) reject the syntax |
| data/defaults | PASS | PASS | PASS | PASS | **FAIL** (cycles 0-1) | **ERROR** (see evidence) | **FAIL** (compile) | PASS | default initial values: STruC++ (STruC++ #9, STruCpp#260) and RuSTy (RuSTy #7, PLC-lang/rusty#2039) start a subrange at 0 instead of its lower limit; everything else agrees |
| ops/date_time | PASS | PASS | PASS | **FAIL** (cycles 0-1) | PASS | PASS | **FAIL** (compile) | PASS | IronPLC and the OpenPLC fork compute all of table 30; upstream matiec `3a41303` did not build (`_____time_sub`, beremiz/matiec#40, fixed upstream in 45f5f27); STruC++ types `TOD - TOD` as TOD (STruC++ #8, STruCpp#259) |
| ops/trunc | PASS | PASS | PASS | PASS | PASS | **FAIL** (see evidence) | PASS | PASS | TRUNC toward zero on all |
| pou/fb_in_out | **FAIL** (compile) | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | IronPLC does not lower VAR_IN_OUT of an FB (findings #21); upstream matiec builds the function with VAR_IN_OUT only where an implicit declaration is not an error (matiec #13, beremiz/matiec#49) |
| pou/fb_method | PASS | **FAIL** (compile) | **FAIL** (compile) | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | ed.3 METHOD, both PUBLIC since issue #15 (without an access specifier a method is PROTECTED and not callable from main, ed.3 table 53): STruC++, RuSTy, rk and truST pass; IronPLC (findings #20) and both matiecs are ed.2 |
| pou/function_input_default | PASS | PASS | PASS | PASS | PASS | **FAIL** (cycles 0-2) | PASS | PASS | IronPLC requires every function input (P4018, findings #23, ironplc#2552); the others apply the initial value |
| pou/function_var_output | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | function VAR_OUTPUT read with `=>`: all agree; upstream matiec builds it with an implicit-declaration warning (matiec #13) |
| undefined/short_circuit | SAME | **DIFFERS** (cycles 0-2) | **DIFFERS** (cycles 0-2) | SAME | SAME | **ERROR** (see evidence) | SAME | **DIFFERS** (cycles 0-2) | records IronPLC (full evaluation); both matiecs short-circuit (fork #8), STruC++ and RuSTy evaluate fully |
| undefined/subrange_out_of_range | SAME | SAME | SAME | SAME | SAME | **ERROR** (see evidence) | **DIFFERS** (cycle 1) | **DIFFERS** (cycle 1) | records IronPLC: stored unchecked; same on all that run it |
| ops/limit_inverted | PASS | **FAIL** (cycles 0-1, 5) | **FAIL** (cycles 0-1, 5) | PASS | **FAIL** (cycles 1, 5) | **ERROR** (see evidence) | PASS | PASS | LIMIT with MN > MX follows MIN(MAX(IN, MN), MX): IronPLC only; matiec (matiec #14, beremiz/matiec#50), its fork (fork #9), STruC++ (STruC++ #13) and RuSTy (RuSTy #8, PLC-lang/rusty#2040) test MN first and return it. Found by tools/fuzz |
| ops/std_functions_expr | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | MUX, SEL and NOT on expressions: STruC++ does not compile MUX with expression inputs nor NOT of an AND of comparisons (STruC++ #11, #12, STruCpp#262, #263); the others agree. Found by tools/fuzz |
| ops/bit_expr_operands | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | NOT, SHL, ROL, ROR on bit-string expressions: all agree. Found by tools/fuzz |
| ops/bit_literals | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | untyped 16# literals as BYTE/WORD values: IronPLC types them ANY_INT and rejects every use (findings #26, ironplc#2554); the others accept them. Found by tools/fuzz |
| ops/shl_width | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | SHL truncates to its input's width: IronPLC shifts in a 32-bit slot and masks only at the store, so SHR/OR of a SHL result sees the lost bits (findings #25, ironplc#2553); the others agree. Found by tools/fuzz |
| ops/time_functions | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | **FAIL** (compile) | PASS | MIN/MAX/LIMIT/SEL/MUX/LT on TIME: IronPLC rejects MIN, MAX and LIMIT on TIME (findings #27, ironplc#2555); upstream matiec `3a41303` did not build the `a + b` (#40, fixed upstream in 45f5f27); both matiecs, STruC++ and RuSTy agree. Found by tools/fuzz |
| ops/time_mul | PASS | **FAIL** (cycles 0-4) | **FAIL** (cycles 0-4) | PASS | PASS | **FAIL** (see evidence) | **FAIL** (compile) | PASS | TIME * n with large products: matiec's __time_mul overflows a 32-bit int (matiec #15, beremiz/matiec#51; upstream builds TIME arithmetic since 45f5f27 and gives the same values as the fork, fork #10); IronPLC, STruC++ and RuSTy agree. Found by tools/fuzz |
| ops/mux_types | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | MUX on UINT/BYTE/WORD/BOOL/TIME (table 32: ANY): rk has no unsigned or bit-string MUX overload (rk item 9); 4diac has no func_MUX.h (4diac item 3) |
| ops/div_call_divisor | PASS | **ERROR** (build) | **ERROR** (build) | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | `a / BUMP(calls)` and `a MOD BUMP(calls)` with BUMP's VAR_IN_OUT: one call each. matiec and its fork generate the MOD divisor twice and the C does not link (matiec item 16, fix in beremiz/matiec#47); 4diac has no VAR_IN_OUT on a function. Found in the review of beremiz/matiec#47 |
| ops/std_formal_order | PASS | PASS | PASS | PASS | **FAIL** (compile) | **FAIL** (see evidence) | **FAIL** (compile) | PASS | LIMIT, SEL, MUX called formally with the arguments in another order: STruC++ passes them in written order (STruC++ #14); 4diac names the parameters differently (4diac item 5, 4diac-ide#3132); RuSTy rejects formal names on standard functions (rusty#2035, expected). Found by tools/fuzz |
| pou/inout_call_in_std_arg | PASS | **ERROR** (build) | **ERROR** (build) | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | a VAR_IN_OUT / VAR_OUTPUT call as argument of ABS, MIN, SEL, MUX and of another function: matiec and its fork never generate its wrapper and do not link (matiec item 17, beremiz/matiec#55, fork item 12); 4diac has no VAR_IN_OUT on a function. Found by tools/fuzz |
| strings/compare_le_ge | PASS | PASS | **FAIL** (cycles 0-1) | PASS | PASS | PASS | PASS | PASS | <= and >= between STRING variables: STruC++ has no such operators on IECStringVar (STruC++ #16); the OpenPLC fork compares only up to the shorter length, so 'abc' <= 'ab' (fork #1). Found by tools/fuzz |
| strings/len_int | PASS | PASS | PASS | PASS | PASS | PASS | **FAIL** (compile) | PASS | LEN combined with negative INTs (MAX, MIN, >): STruC++'s LEN is size_t, so MAX(LEN(''), -11) is -11 (STruC++ #15); rk's LEN is UDINT and MAX(LEN(s), i0) is ambiguous (rk #3). Found by tools/fuzz |
| ops/minmax_ext_expr | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | three-input MIN/MAX with an INT expression first, second or last: STruC++ builds only with the expression last (its variadic overload needs the first two C++ types equal, STruC++ #20); rk has two-input MIN/MAX only (adclz/rk#116). Found by tools/fuzz (`calls`, seed 166) |
| strings/concat_ext | PASS | PASS | PASS | **FAIL** (compile) | PASS | PASS | PASS | PASS | CONCAT with three and four STRING variables: IronPLC registers CONCAT with two inputs, P4018 (finding 28, ironplc#2624); STruC++'s variadic overload takes IECString, not the IECStringVar it generates (STruC++ #19); rk declares a two-input CONCAT |
| strings/find_int | PASS | PASS | **FAIL** (cycles 0-1) | PASS | PASS | PASS | **FAIL** (compile) | PASS | FIND as a signed INT in MAX, MIN, > and -: STruC++'s FIND is size_t, so MAX(FIND(src,part), -11) is -11 (STruC++ #15); the OpenPLC fork returns 4 instead of 0 for an absent IN2 (already documented); rk's FIND is UDINT and MAX is ambiguous |
| strings/insert_positions | PASS | PASS | PASS | PASS | PASS | PASS | **FAIL** (compile) | PASS | INSERT(src, part, P) for P = 1, 2, 4, 5 on variables: STruC++ inserts before character P instead of after it (STruC++ #17); rk's P is UDINT and an INT is refused |
| strings/min_max_limit | PASS | PASS | PASS | PASS | **ERROR** (build) | PASS | PASS | PASS | MIN, MAX, LIMIT on STRING variables (ANY_ELEMENTARY, table 32): IronPLC restricts them to ANY_NUM, P4026 (finding 27); STruC++'s string classes lack the ANY_ELEMENTARY trait (STruC++ #18); RuSTy declares them on ANY_ELEMENTARY but its stdlib has no STRING variant, so `MIN__STRING` is undefined at link time (RuSTy #9); rk has no STRING overloads |
| pou/inout_array_element | **FAIL** (compile) | **ERROR** (build) | **ERROR** (build) | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | `BUMP(arr[i], 5)` and `BUMP(n := arr[3], d := 1)`, n a VAR_IN_OUT: IronPLC P9999, only a named variable is passed by reference (finding 29, ironplc#2615); matiec and its fork print the subscripts bare in the call wrapper (`tabledata__`, matiec item 18, beremiz/matiec#53, fork item 13); 4diac has no VAR_IN_OUT on a function. Found by tools/fuzz (`array_calls`) |
| pou/output_array_element | PASS | **ERROR** (build) | **ERROR** (build) | PASS | PASS | PASS | PASS | PASS | `m => arr[i]` and `m => arr[3]` on a function's VAR_OUTPUT: matiec and its fork print the subscripts bare in the call wrapper (matiec item 18, beremiz/matiec#53, fork item 13); a function block's output to an element builds. Found by tools/fuzz (`array_calls`) |
| data/struct_element_copy | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | `pts[i] := p` and `c := pts[i]` with copy semantics: IronPLC P9999, whole-element assignment of an array of structures (findings #30, open issue ironplc#1471). Found by tools/fuzz (profile `structs`) |
| data/struct_init | PASS | PASS | **FAIL** (compile) | PASS | PASS | PASS | PASS | PASS | member initial value in the TYPE, partial initialiser with a BOOL member out of order: the OpenPLC fork rejects every non-integer literal in a structure initialiser (fork item 14). Found by tools/fuzz |
| pou/inout_struct_field | **FAIL** (compile) | **ERROR** (build) | **ERROR** (build) | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | `BUMP(p.x, 5)`, `BUMP(pa[i].x, 1)`: IronPLC P9999 (findings #29, ironplc#2615); matiec and its fork build invalid C for the member of an element (matiec item 18, beremiz/matiec#53; fork item 13); 4diac has no VAR_IN_OUT on a function |
| pou/output_struct_field | PASS | **ERROR** (build) | **ERROR** (build) | PASS | PASS | PASS | PASS | PASS | `m => p.y`, `m => pa[i].y`: matiec and its fork build invalid C for the member of an element (matiec item 18, beremiz/matiec#53; fork item 13) |
| ops/mux_nested_selector | PASS | PASS | PASS | PASS | **FAIL** (compile) | **ERROR** (see evidence) | PASS | PASS | MUX whose selector is a MUX call: RuSTy's `plc` crashes (SIGSEGV in LLVM; its IR is invalid, RuSTy #10); 4diac has no func_MUX.h (4diac item 3). Found by tools/fuzz |
| ops/time_literal_ms | PASS | PASS | **FAIL** (cycles 0-1) | PASS | PASS | PASS | PASS | PASS | `T#4748ms`, `T#3496ms`, `T#4ms`: the OpenPLC fork's literal macro truncates long double seconds, so they read 1 ms short on x86-64 too (fork item 4, beremiz/matiec#44); upstream rounds since 7a86468. Found by tools/fuzz (`time`) |
| strings/compare_prefix | PASS | PASS | **FAIL** (cycles 0-1) | PASS | PASS | PASS | PASS | PASS | = and <> with a prefix: the OpenPLC fork compares only up to the shorter length, so 'ab' = 'abc' is TRUE (fork item 1). Found by tools/fuzz (`strings`) |
| ops/not_compare | PASS | **FAIL** (cycles 0-1) | **FAIL** (cycles 0-1) | PASS | PASS | PASS | PASS | PASS | `(NOT b) = c` on BYTE and WORD: both matiecs print `~b == c`, and C promotes `b` to `int`, so `NOT 16#00` is -1, not 16#FF (matiec item 19, beremiz/matiec#54, fork item 15). Found by tools/fuzz (`wide`) |
| data/enum_qualified | PASS | PASS | PASS | PASS | PASS | **FAIL** (see evidence) | PASS | PASS | trace pending verification (notes/verification.md V-07); IronPLC takes Type#value in an initial value but not in an assignment (syntax error at the `#`); STruC++ does not lex `#` in Type#value; 4diac: the IDE does not export the program |
| data/long_types | PASS | PASS | PASS | PASS | PASS | **ERROR** (see evidence) | PASS | PASS | trace pending verification (V-04); STruC++ does not lex the negative typed literal LINT#-1; the 4diac harness has no LINT |
| data/var_constant | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | trace pending verification (V-08) |
| ops/bcd_conversions | **FAIL** (compile) | PASS | PASS | **ERROR** (build) | **FAIL** (compile) | PASS | **FAIL** (compile) | PASS | trace pending verification (V-05, including the function names): IronPLC, STruC++, RuSTy and rk do not declare UINT_TO_BCD_WORD / WORD_BCD_TO_UINT |
| ops/compare_extensible | **FAIL** (compile) | PASS | PASS | PASS | PASS | PASS | **FAIL** (compile) | PASS | trace pending verification (V-02); IronPLC takes two inputs only for GT and the other comparisons; rk has no GT, GE, EQ, LE, LT functions (only the operators) |
| ops/mod_negative | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS | trace pending verification (V-03); every runtime truncates toward zero |
| ops/move | PASS | PASS | PASS | PASS | **FAIL** (compile) | **FAIL** (see evidence) | PASS | PASS | trace pending verification (V-06); RuSTy's compiler panics on MOVE of a STRING (expression_generator.rs:3119); rk's MOVE returns no value; 4diac: the IDE does not export the program |
| pou/fb_edge_inputs | **FAIL** (compile) | **FAIL** (compile) | **FAIL** (compile) | **FAIL** (compile) | **FAIL** (compile) | **ERROR** (see evidence) | PASS | PASS | trace pending verification (V-01); matiec and the OpenPLC fork accept R_EDGE but reject `IF r` (not BOOL); IronPLC drops the R_EDGE / F_EDGE inputs (P4002 undefined input); STruC++ and RuSTy do not parse R_EDGE; the 4diac harness has no FUNCTION_BLOCK |

Totals (117 tests, 99 with `status: conformant`): conformant tests passed, IronPLC 88/99; matiec 87/99; OpenPLC's matiec 76/99; STruC++ 90/99; RuSTy 78/99; 4diac 49/99; rk 81/99; truST 99/99. 31 of the 117 tests have the same result on all eight runtimes.

<!-- results:end -->

## Where the two runtimes disagree with each other, in one line each

Items 1–4 and 7 below no longer reproduce on IronPLC 0.259.0.
The table and recorded output above show the current outcomes.

1. **TOF at power-up with IN = FALSE**: IronPLC Q = TRUE for PT; matiec Q = FALSE.
2. **TP with IN held TRUE after the pulse**: IronPLC restarts the pulse every PT (free-running oscillator); matiec waits for a new rising edge.
3. **TP ET after the pulse ends with IN FALSE**: IronPLC holds PT; matiec returns to 0.
4. **F_TRIG first evaluation with CLK FALSE**: matiec Q = TRUE, as ed.3 table 45 and its NOTE say; IronPLC Q = FALSE (its M starts at TRUE).
5. **CTU above PV, CTD/CTUD below 0**: IronPLC keeps counting to the INT bounds; matiec stops at PV and at 0 (hence also no count at PV = 0). Both are permitted: PVmax and PVmin are implementer specific (NOTE under ed.3 table 46).
6. **TON ET after PT is raised past a Q that already rose**: IronPLC ET follows elapsed time up to the new PT; matiec holds the old PT.
7. **Counters at the INT bounds**: IronPLC wraps (CTD at -32768 gives 32767, CTUD at 32767 gives -32768), a defect whatever the limits; matiec stays at the bound.
8. **`+` and `-` on TIME**: matiec `3a41303`'s generated C does not build (`_____time_add`); IronPLC computes them. Fixed upstream in 45f5f27 (beremiz/matiec#40 is still open), which computes them too.
9. **Timers with PT = 0**: IronPLC switches one cycle after the input edge, matiec on the edge's own cycle.
10. **`STRING[n]` declarations**: matiec rejects them after parsing ("not declared in this scope", beremiz/matiec#42); IronPLC and RuSTy accept them.
11. **`REPLACE` with L shorter than IN2**: matiec inserts only L characters of IN2 (beremiz/matiec#41); IronPLC inserts all of IN2 as table 34 says. Fixed upstream in 4454518 (PR #46), with dd4e0b9 bounding the copy to STR_MAX_LEN.
12. **Task priority**: matiec runs the tasks of a resource in declaration order and ignores PRIORITY (beremiz/matiec#43); IronPLC's VM orders by priority but compiles a single instance, so the comparison is between matiec and the standard's text here. Fixed upstream in 7a7f933 (#43 closed, from PR #48): `config/priority_order` passes.
13. **Functions with VAR_OUTPUT or VAR_IN_OUT call an undeclared function** (beremiz/matiec#49): for such a function matiec emits a per-call `static inline` wrapper (`__MAIN_DIVMOD1`) outside the `#ifndef __POUS_INIT_ONLY__` guard, while the function's prototype is inside it; `config.c` includes `POUS.c` with that macro defined, so the wrapper calls `___DIVMOD` before any declaration (`pou/function_var_output`, `pou/fb_in_out` (`SWAP`), `undefined/short_circuit`). With gcc 13 (CI) that is a warning and the three tests run correctly; with clang, or gcc 14 where implicit declarations are errors, the build fails, as with beremiz/matiec#39. The OpenPLC fork has no guard.
14. **`LIMIT` with MN > MX returns MN** (beremiz/matiec#50): matiec's `LIMIT` tests `IN <= MN` first, so `LIMIT(5, 3, 1)` is 5 where the standard's formula `MIN(MAX(IN, MN), MX)` (ed.3 table 32) gives 1; IronPLC follows the formula (`ops/limit_inverted`, found by `tools/fuzz`; the suite's other LIMIT tests keep MN <= MX). The OpenPLC fork (item 9), STruC++ (item 13) and RuSTy (item 8) do the same.
15. **`TIME * n` overflows a 32-bit intermediate** (beremiz/matiec#51): `lib/C/iec_std_lib.h` `__time_mul` computes `(int)((LREAL)IN1.tv_nsec * IN2)`, so once the nanosecond part times the factor exceeds 2^31 (`T#700ms * 4`, `T#999ms * 3`) the product is wrong (`ops/time_mul`: T#-2147ms instead of T#2800ms, as the out-of-range conversion of 2.8e9 ns gives INT_MIN, -2.147483648 s; `T#71487ms * 44` is T#3121852ms, 3124 s minus the same 2.147483648 s, instead of T#3145428ms). Upstream builds it since 45f5f27 (#40) and gives exactly the fork's values; `__time_mul` is unchanged at c316fe5 (96aa700 changed only the literal macros). Found by `tools/fuzz` (profile `time`).
16. **The divisor of `MOD` is generated twice** (fix proposed in beremiz/matiec#47): stage 4 prints `MOD` as `((b == 0)?0:(a % b))`, so `b` is evaluated twice; when `b` is a call to a function with VAR_OUTPUT or VAR_IN_OUT, each pass numbers a new wrapper (`__MAIN_BUMP3`, `__MAIN_BUMP4`, see item 13) but only one is generated, and the C does not link (`ops/div_call_divisor`); any other call in the divisor would run twice. The `/` operator is unguarded (bare C division, #38), so its divisor is generated once; the first version of #47 guarded it the same way and had the same defect (found in its review), the current one prints `__div_<type>(a, b)` and `__mod_<type>(a, b)` and passes the test. The OpenPLC fork has the same `MOD`. Still so at c316fe5 (#47 open).
17. **A call with VAR_IN_OUT or VAR_OUTPUT inside the argument of another call does not link** (beremiz/matiec#55): `ABS(BUMP(n))`, `MIN(i0, BUMP(n))`, `SEL`, `MUX`, `*_TO_*`, or a user function's input: `generate_c_st` numbers and calls the call's per-call wrapper (`__MAIN_BUMP1`), but `generate_c_inlinefcall.cc` never visits the arguments of a call (its `parameter_assignment->accept` is commented out), so the wrapper is not generated (`pou/inout_call_in_std_arg`; as an operand, `i0 + BUMP(n)`, it works). Because the wrapper generator numbers only the calls it visits, the next call's wrapper is emitted under the skipped number, so that later call does not link either (fuzz `struct_calls` seed 634: `__MAIN_F_DM1` nested, `__MAIN_F_TICK2` referenced, only `__MAIN_F_TICK1` defined). A fix that visits the calls nested in each argument, in parameter order, with a non-printing finder passes the test and changes no other result. Found by `tools/fuzz` (profile `calls`). The OpenPLC fork has the same behaviour.
18. **An array element as a function's VAR_IN_OUT or VAR_OUTPUT does not build** (beremiz/matiec#53): `BUMP(arr[i], 5)` and `DIVMOD(a := x, b := 4, m => arr[i])` give invalid C, "`__ARRAY_OF_INT_3` has no member named `tabledata__`" (`pou/inout_array_element`, `pou/output_array_element`); a literal subscript gives `table__ULINT_LITERAL(0)` (fuzz seed 13, `a0[0]`). The per-call wrapper of item 13 prints the element with `generate_c_inlinefcall_c::visit(array_variable_c)`, which writes `.table` and then visits the subscript list, but that class has no `visit(subscript_list_c)` (`generate_c_st.cc` has one, printing `[(i) - (lo)]`), so the subscripts are printed bare after `table`. A member of an element, `BUMP(pa[i].x, 1)` or `m => pa[i].y`, fails the same way (`pou/inout_struct_field`, `pou/output_struct_field`); a member of a plain structured variable builds. A function block's output to an element, `d(x := 3, y => arr[i])`, builds and runs. Found by `tools/fuzz` (profile `array_calls`). The OpenPLC fork fails too ("assignment to expression with array type").
19. **NOT on a BYTE or WORD compared directly is an `int`** (beremiz/matiec#54): stage 4 prints `NOT b` as `~(b)`, so in `(NOT b) = c` C's integer promotion widens `b` to `int` first and `~0x00` is -1, while `c` is 255; the comparison is FALSE where the standard's BYTE `NOT 16#00 = 16#FF` is TRUE (ed.3 table 33; `ops/not_compare`, also `<>`, and WORD). Stored first (`x := NOT b`), the value is truncated to the variable's type, so `ops/bit_ops` passes; `ops/bit_expr_operands` compares `a AND b` with `NOT (NOT a OR NOT b)`, which are equal in `int` too. Found by `tools/fuzz` (profile `wide`, seeds 6091 and 6148). The OpenPLC fork has the same.

Items 1, 2, 3 are IronPLC deviations from the standard's timing diagrams
(matiec's `lib/timer.txt` reproduces those diagrams in its comments). Item 5
is a choice the standard leaves open (ed.3 table 46, NOTE).
Item 4 is an IronPLC deviation (ed.3 table 45, findings #6). Item
6 is outside what the standard defines.

## OpenPLC's matiec fork (OpenPLC_v3 `b5d4135`, `utils/matiec_src`)

An older matiec snapshot; the same harness drives it. Where it differs from
upstream matiec `3a41303` (the upstream pin until 2026-11-16; at `c316fe5`
upstream also builds TIME arithmetic and fixes REPLACE and task order, see
the end of this list):

1. **String comparison stops at the shorter length**: `__STR_CMP` is a
   `memcmp` over `min(len1, len2)`, so `'ab' < 'abc'` and `'' < 'a'` are
   FALSE (a prefix compares equal). Upstream compares the lengths after the
   common part. (`strings/compare`) The same holds for `=` and `<>`:
   `'ab' = 'abc'` and `'' = 'abc'` are TRUE (`strings/compare_prefix`), and
   for MIN, MAX and LIMIT on STRING, which use `__STR_CMP` too.
2. **`FIND` returns `LEN(IN1) + 1` when `IN2` is absent** instead of 0:
   `FIND('hello', 'zz')` is 6. (`strings/functions`)
3. **`F_TRIG` reports no edge on a first evaluation with CLK FALSE**: its body
   is `Q := NOT CLK AND M; M := CLK;` with `M` initially FALSE, equivalent to
   the table 45 body with `M` at TRUE; ed.3 table 45 and its NOTE give
   Q = TRUE there (`edge/f_trig`, `notes/findings.md` #6). Upstream matiec
   has the standard's body.
4. **`+` and `-` on TIME build**: `print_binary_function()` has no `___`
   prefix in this snapshot, so beremiz/matiec#40 is a later regression
   (fixed upstream in 45f5f27);
   `ops/time_arith` passes on Linux x86-64. On macOS arm64 the same build
   gives `T#1h2m3s4ms` 1 ns short (beremiz/matiec#44): the literal macro
   computes in `long double`, which is 80-bit on x86-64 and plain `double`
   on AArch64, so the truncation bites more there. It bites on x86-64 too:
   with 80-bit `long double`, `T#4748ms` is 4.747999999 s and `T#4ms`
   3999999 ns, about half of the millisecond literals below 100 s, which
   then read one millisecond short (`ops/time_literal_ms`, `T#4s219ms`
   passes). Upstream rounds to the nearest nanosecond since 7a86468.
5. **No `__POUS_INIT_ONLY__` guard**: `undefined/eval_order` builds with
   clang here (beremiz/matiec#39 is also later), and so do functions with
   `VAR_OUTPUT` / `VAR_IN_OUT` (upstream item 13).
6. **Nested array initialiser is an internal compiler error**:
   `a : ARRAY[0..1] OF ROW := [[10, 20, 30], [40, 50, 60]]` with
   `ROW : ARRAY[0..2] OF INT` stops `iec2c` with "Internal compiler error
   in file ./generate_c_vardecl.cc at line 249" (`data/array_2d`); without
   the initialiser it compiles, and upstream matiec accepts it.
7. **Structure initialisers inside an array initialiser are rejected**:
   `[(x := 1, y := 10), ...]` gives "Initialization element identifier (x)
   is not declared in referenced structure/FB scope" (`data/array_of_struct`);
   upstream matiec accepts it.
8. **AND / OR short-circuit** (`undefined/short_circuit`, DIFFERS from the
   IronPLC record): the generated C uses `&&` / `||`, so the right operand's
   function is not called when the left one decides; upstream matiec does
   the same.
9. **`LIMIT` with MN > MX returns MN**, as upstream (item 14;
   `ops/limit_inverted`).
10. **`TIME * n` overflows a 32-bit intermediate**, as upstream (item 15;
    `ops/time_mul`: `T#700ms * 4` is T#-2147ms).
11. **The divisor of `MOD` is generated twice**, as upstream (item 16;
    `ops/div_call_divisor` does not link).
12. **A call with VAR_IN_OUT or VAR_OUTPUT inside another call's argument
    does not link**, as upstream (item 17; `pou/inout_call_in_std_arg`).
13. **An array element as a function's VAR_IN_OUT or VAR_OUTPUT does not
    build**, as upstream (item 18; `pou/inout_array_element`,
    `pou/output_array_element`), and nor does a member of one
    (`pou/inout_struct_field`, `pou/output_struct_field`: "has no member
    named `table2`").
14. **A structure initialiser rejects non-integer literals**:
    `c : CFG := (k := 3, flag := TRUE)` gives "Initialization element
    identifier (flag) is not declared in referenced structure/FB scope, or is
    set to value of incompatible datatype" (`data/struct_init`). TIME, REAL
    and `BOOL#TRUE` members fail the same way. Integer literals pass, even
    into a BOOL or WORD member. Upstream matiec accepts all of these. The
    message is the same as item 7's. Found by `tools/fuzz` (profile
    `structs`): every program, on `p1 : PT := (x := 2, ok := TRUE)`.
15. **NOT on a BYTE or WORD compared directly is an `int`**, as upstream
    (item 19; `ops/not_compare`).

Shared with upstream `3a41303`, fixed upstream since: `REPLACE` (#41, 4454518),
task order (#43, 7a7f933). Shared with upstream `c316fe5`: `STRING[n]` (#42),
counters stopping at PV / 0 (permitted), rounding to even, the `/` operator unguarded.

## STruC++ deviations (commit `72dfcb8`, v0.7.0)

The descriptions below are historical observations from v0.7.0. The
results table and evidence above record v1.0.0. Findings marked resolved
have their cited reproducer passing on that pinned version; the original
upstream issue may have a broader scope.

The timers, `R_TRIG` and the bistables pass every trace; `F_TRIG` starts with
its `M` at TRUE, so it reports no edge on a first evaluation with CLK FALSE
where ed.3 table 45 and its NOTE give one (`edge/f_trig`); the counters
stop at PV and 0, as matiec's do, which the implementer-specific limits of
ed.3 table 46 permit. The failures are in the front end and the string codegen:

1. **(Resolved in 1.0.0) A typed literal with a negative value is not lexed** (Autonomy-Logic/STruCpp#255): `INT#-5` and
   `DINT#-2147483648` stop the lexer with "unexpected character `#`"
   (`ops/literals`, `undefined/string_conversions`); the `TypedLiteral` token
   (`src/frontend/lexer.ts:536`) has no sign in its pattern. `UINT#65535`,
   `DINT#16#7FFF_FFFF`, `16#FF`, `2#1010_1010`, `8#17` and `1_000_000` are
   fine. Related: Autonomy-Logic/STruCpp#216 (qualified enum literals).
   On 1.0.0 `ops/literals` passes; `undefined/string_conversions` reaches
   C++ compilation but fails there for a different STRING conversion.
2. **(Resolved in 1.0.0) `STRING[n]` is not parsed** (STruCpp#256), neither in a `VAR` section nor in a `TYPE`
   (`strings/declared_length`, `undefined/string_truncate`). On 1.0.0 both
   compile; `strings/declared_length` still fails because its concatenated
   value is truncated to `xyzi` rather than `xyzinit`.
3. **(Resolved in 1.0.0) String literals reach the C++ as `const char[]`** (STruCpp#257): `LEN('hello')`,
   `CONCAT('ab', 'cd')` and `e < 'a'` are emitted as `LEN("hello")`,
   `CONCAT("ab", "cd")`, `E < "a"`, which the runtime's `IECString`
   templates do not accept, so g++ fails (`strings/functions`,
   `strings/compare`); the same operations on string variables compile.
4. **(Resolved in 1.0.0) `VAR_TEMP` is a member of the function block** (STruCpp#258), so it keeps its value
   between calls: `t := t + x` accumulates (`pou/fb_var_temp`, 7 where 4 is
   expected); a FUNCTION's `VAR` is a local and is not retained
   (`pou/function_var_not_retained` passes).
5. **Integer division by zero is the bare C++ division**: SIGFPE on x86-64
   (`undefined/div_zero` matches the trap), `7 / 0 = 0` and `7 MOD 0 = 7` on
   AArch64, the same CPU dependence as matiec's `/` (beremiz/matiec#38); an
   array index out of range throws `std::out_of_range`, which the harness
   reports as a trap (`undefined/array_out_of_bounds` matches).
6. Real-to-integer ties round away from zero, like RuSTy.
7. **Tasks**: STruC++ compiles the configuration (intervals, priorities) but
   leaves the scheduling to the runtime; its own `--build` loop runs the
   tasks in declaration order and the harness follows that rule, so
   `config/priority_order` fails here by construction and `SINGLE` tasks are
   not driven (`config/event_single`, see STruCpp#201). OpenPLC Runtime v4's
   threaded scheduler is not what this harness exercises, and it cannot be
   driven by a simulated clock: `core/src/plc_app/plc_state_manager.cpp`
   (autonomy-logic/openplc-runtime `8d69d93`) runs one `SCHED_FIFO` thread
   per task, released by a master-tick dispatcher paced with
   `clock_nanosleep` on `CLOCK_MONOTONIC` at the GCD of the intervals; all
   tasks due at a tick are posted together and the order in which they run
   is the OS scheduler's (IEC priority mapped to FIFO 49..1 by
   `task_policy.h`), so on more than one core they run concurrently and
   `priority_order` has no defined answer. The `SINGLE` parameter does not
   survive compilation at all: `TaskInstance` (`iec_std_lib.hpp`) carries
   `name, interval_ns, priority, programs` and a `SINGLE` task is emitted
   with `interval_ns = 0`, which v4 then schedules at the base tick
   (`ctx->interval_ns = tk.interval_ns > 0 ? ... : base_ns`), i.e. every
   tick regardless of the trigger. Reproducing that rule in the harness
   would only confirm the deviation; the real-time run would add
   non-determinism. Left as a documented limitation.
8. **`TOD - TOD` is typed as `TOD`** (STruCpp#259) instead of `TIME` (ed.3 table 30),
   so `(TOD#12:00:00 + T#90m) - TOD#00:00:00` assigned to a TIME is rejected
   with "Cannot assign TIME_OF_DAY to TIME" (`ops/date_time`); IronPLC and
   the OpenPLC fork compute the test.
9. **(Resolved in 1.0.0) A subrange variable starts at 0, not at its lower limit** (STruCpp#260):
   `sm : SMALL` with `SMALL : INT (5..10)` reads 0 (`data/defaults`, 5
   expected per ed.3 6.4.4.4.3; IronPLC and both matiecs give 5). An
   out-of-range assignment is stored unchecked, like the others
   (`undefined/subrange_out_of_range`).
10. **(Resolved in 1.0.0) No `CONTINUE`** (STruCpp#261, ed.3 7.3.3.4.2): "Unexpected identifier `CONTINUE`
   after `THEN`" (`control-flow/continue`). `METHOD` is supported
   (`pou/fb_method` passes).
11. **(Resolved in 1.0.0) `MUX` with expression inputs does not compile** (STruCpp#262): `MUX(k, a + b, a * 2, MAX(a, b))`
    is emitted as is, and C++ integer promotion makes `A + B` an `int` while
    `MAX(A, B)` is an `IEC_INT`, so the `MUX(IEC_INT k, T in0, T in1, ...)`
    template cannot deduce `T` ("no matching function for call to 'MUX'",
    `ops/std_functions_expr`; `ops/std_functions` with variable inputs
    passes). Found by `tools/fuzz`, where it hit a third of the programs.
12. **(Resolved in 1.0.0) `NOT` of an AND/OR/XOR of comparisons does not compile** (STruCpp#263):
    `NOT ((a < b) AND (b < 10))` becomes `NOT((A < B) & (B < 10))`, whose
    operand is an `int` (`bool & bool`), which the `NOT` template refuses;
    `NOT (a = b)` and `NOT (p XOR q)` on BOOL variables compile
    (`ops/std_functions_expr`).
13. **(Resolved in 1.0.0) `LIMIT` with MN > MX returns MN** (`IN < MN ? MN : ...`), like matiec
    item 14 (`ops/limit_inverted`); `LIMIT(0, 0, -16)` is -16 here where
    matiec gives 0 (`IN <= MN`).
14. **(Resolved in 1.0.0) Formal calls of standard functions ignore the parameter names**: the
    arguments are passed in the order they are written, so
    `LIMIT(MX := 10, IN := i0, MN := 0)` is `LIMIT(10, i0, 0)` (10 for
    i0 = 5), `SEL(IN1 := 20, G := g, IN0 := 10)` gives 10 whatever g, and
    `MUX` with `K` not first gives the wrong input or does not compile
    (`ops/std_formal_order`; ed.3 6.6.1.7.1, 7.2.3.1). `src/backend/codegen.ts`
    maps standard-function arguments in written order; the reordering of
    named arguments is done for user functions only (still so on `fcccfbd`).
    Found by `tools/fuzz` (profile `calls`).
15. **(Resolved in 1.0.0) `LEN` and `FIND` return `size_t`**: the runtime's functions
    (`iec_string.hpp`) are unsigned while the registry types them `INT`, so C++
    compares and selects in unsigned arithmetic: `MAX(LEN(''), -11)` is
    -11, `MIN(LEN('abc'), -11)` is 3, `LEN('') > -11` is FALSE
    (`strings/len_int`; `LEN(t) - 5` is right). Still so on `fcccfbd`.
    `FIND(src,part)=2` has the same problem: with i0=-11,
    `MAX(FIND(src,part),i0)` is -11, MIN is 2 and `FIND(src,part)>i0`
    is FALSE (`strings/find_int`). Found by `tools/fuzz` (profile
    `strings`) and a follow-up of the unsigned-result finding.
16. **(Resolved in 1.0.0) No `<=` / `>=` between two STRING variables**: the free operators on
    `IECStringVar` exist for `<` and `>` only, so `a <= b` does not compile
    ("no match for operator<=", `strings/compare_le_ge`). Still so on
    `fcccfbd`. Found by `tools/fuzz` (profile `strings`).
17. **(Resolved in 1.0.0) `INSERT` inserts before character P instead of after it**:
    `INSERT(src, part, 2)` with `src='abcde'`, `part='XY'` gives
    `'aXYbcde'`, expected `'abXYcde'` (`strings/insert_positions`).
    `iec_string.hpp` passes `P - 1` to its zero-based `insert`, as for
    DELETE/REPLACE, although INSERT's P names the last preceding character
    (ed.3 table 34). Variable arguments expose the result hidden by the
    literal-argument build failure in `strings/functions`.
18. **(Resolved in 1.0.0) MIN/MAX/LIMIT do not compile on STRING variables**: their C++
    templates require `is_any_elementary`, but neither `IECString` nor
    `IECStringVar` has that trait (`iec_traits.hpp`,
    `strings/min_max_limit`). Ed.3 table 32 includes STRING through
    ANY_ELEMENTARY; matiec, its fork and 4diac pass.
19. **Extensible CONCAT does not compile on STRING variables**:
    `CONCAT(a,b,c)` and `CONCAT(a,b,c,d)` fail C++ overload deduction;
    only the two-input overloads accept `IECStringVar`, while the variadic
    one requires `IECString` (`strings/concat_ext`, ed.3 table 34).
    Nested two-input CONCAT works; matiec accepts the extensible call.
20. **(Resolved in 1.0.0) Extensible MIN/MAX with expressions depend on argument position**:
    `MAX(a*2,b,c)` and `MIN(a,a-10,c)` do not build, although all inputs
    are INT (`ops/minmax_ext_expr`, ed.3 table 32). The variadic C++
    overload requires its first two arguments to share a C++ type;
    arithmetic with constants is promoted to `int`, variables remain `IECVar<short>`.
    An expression in the third position is accepted through the mixed-type
    two-argument overload. Found by `tools/fuzz` (`calls`, seed 166).
21. **A function block that declares ENO does not build**: STruC++ adds
    its own `ENO` member to every function block, so a user declaration
    `VAR_OUTPUT ENO : BOOL; END_VAR` (the form ed.2 2.5.2.1a and ed.3
    6.6.1.5 give) is a C++ redeclaration (`pou/fb_en_eno`, since issue #16;
    with the implicit form the test passed).

## 4diac (IDE 3.3.0 and FORTE 3.3.0)

4diac implements IEC 61499, where Structured Text is the language of a
basic function block's algorithms, so only the tests that are one PROGRAM
(plus FUNCTIONs as `.fct`, STRUCT and enumeration TYPEs as `.dtp`) can be
posed to it. The rest is `ERROR` by construction: FUNCTION_BLOCK types,
timers, counters and edge detectors (61499 has no ST FB instances inside
an algorithm; its TON/CTU are event-driven blocks of another kind),
CONFIGURATION, array/subrange TYPE aliases and `STRING[n]` (no `.dtp`
form), `VAR_IN_OUT` on a function. The totals are in the table. What differs:

1. **`DELETE` refuses a range that ends at the last character** (eclipse-4diac/4diac-forte#1133):
   `func_DELETE.h` tests `P + L > LEN(IN)` where the deleted range is
   `P .. P + L - 1`, so `DELETE('hello', 4, 2)` returns `'hello'`
   instead of `'h'` (`strings/functions`).
2. **`func_LIMIT.h` does not include `func_MAX.h` / `func_MIN.h`** (4diac-forte#1134), so an
   algorithm that uses LIMIT without also using MAX or MIN does not compile
   (`ops/limit_inverted`: "use of undeclared identifier 'func_MAX'").
   Fixed upstream by 4diac-forte#1155 (merged 2026-11-06), after 3.3.0.
3. **No `func_MUX.h` in FORTE 3.3.0** (4diac-forte#1135) while the IDE 3.3.0 exports
   `#include "forte/iec61131_functions/func_MUX.h"` for `MUX`
   (`ops/std_functions`, `ops/std_functions_expr`, `ops/time_functions`
   do not compile); the IDE's own evaluator has MUX.
4. **Omitted function inputs are 0, not their initial value** (eclipse-4diac/4diac-ide#3130)
   (`pou/function_input_default`: `SCALE(x := x)` with `k : INT := 3`
   computes with `k = 0`); ed.3 6.6.1.7.1 gives the initial value.
   IronPLC rejects the call instead (findings #23); the others apply it.
5. **The formal parameter names of LIMIT and SEL** (4diac-ide#3132) are `min`/`value`/`max`
   and `g`/`in0`/`in1`, not the standard's `MN`/`IN`/`MX` and
   `G`/`IN0`/`IN1` (`ops/std_functions_ext`: "The parameter MN is undefined
   for the callable LIMIT"); the same class as RuSTy #2035.
6. **A duration literal with a fractional unit is not lexed** (4diac-ide#3131): `T#1.5s`
   gives "no viable alternative at input '5s'" (`ops/time_arith`); ed.3
   table 8 allows it.
7. **A variable named `t` cannot be used in an expression** (4diac-ide#3131): the lexer
   takes `t` as the prefix of a `T#` literal ("mismatched input '*'
   expecting '#'", `ops/time_mul`, `ops/trunc`). Likely the same for `d`,
   `dt`, `tod`, `ltime`... — identifiers that equal a literal type prefix.
8. **`TRUNC` exists only in the typed forms** (4diac-ide#3132) `TRUNC_INT`, `TRUNC_DINT`...
   in the IDE ("The callable TRUNC(REAL) is undefined", `ops/trunc`),
   although FORTE ships `func_TRUNC.h`.
9. **No `*_TO_STRING` / `STRING_TO_*` conversions** (4diac-ide#3132): 4diac names them
   `*_AS_STRING` (`undefined/string_conversions`).
10. **Enumerated types cannot be exported to FORTE**: a `.dtp` with an
    `EnumeratedType` stops the forte_ng exporter with "Unknown source type
    EnumeratedType" (`data/enum`); STRUCT data types export and run
    (`data/struct_internal`, `data/array_of_struct` pass). Array aliases,
    subranges and `STRING[n]` have no `.dtp` form at all and stay out of
    scope (`data/array_2d`, `data/defaults`, `undefined/subrange_out_of_range`).
11. Corners the standard leaves open (`undefined/`): integer division by
    zero gives 0 without a trap, real division by zero gives 0 (not inf),
    an index out of bounds crashes the process (no check), a FOR bound is
    evaluated once (3 iterations where IronPLC re-reads it, 50),
    real-to-integer ties round away from zero (as STruC++ and RuSTy).

In CI (`fourdiac` job): the IDE's Linux package and a cached FORTE build,
under `xvfb-run`; the evidence file is that run's output.

## rk (commit `20761dd`)

The findings below were recorded at `20761dd`. The current `84b343d`
results are in the table and evidence above. Findings marked resolved have
their cited reproducer passing on that pinned version. The `ops/mux_types`
reproducer of item 9 also passes (UINT, BYTE, WORD, BOOL and TIME); its
remaining listed types were not covered by that test.

rk is strict by design (220+ diagnostics, no implicit narrowing) and says
so; several of its refusals are documented choices that differ from the
standard rather than defects. The harness adapts only what a user of rk
would write anyway: `USING Std.Math; USING Std.Strings; ...` on one line in
front of each test (rk keeps the standard functions and blocks in
namespaces; a POU of the program still wins over an imported one), and a
one-task CONFIGURATION after a bare PROGRAM (rk only runs a program a task
runs). Diagnostics' line numbers are therefore one more than in the `.st`.
Task order is rk's own contract: the `rk.schedule` section lists the tasks
"most urgent first" and the host runs the due ones in that order
(`config/priority_order` passes).

Documented choices that make a conformant test fail to compile:

1. **(Resolved in 84b343d) Widening conversions exist only implicitly**: `INT_TO_DINT`,
   `UINT_TO_DINT`, `INT_TO_REAL` ... are not declared (`docs/strict-casts.md`
   lists them as implicit only), while ed.3 table 22 has every `*_TO_**`
   (`ops/conversions`, `ops/real_conversions`, `control-flow/for_exit`,
   `control-flow/while`, `pou/function_call`, `config/globals_external`).
2. **An enumerated value is always qualified**: `Color#Green`; a bare
   `Green` is `E0201` (`docs/enums.md`), where ed.3 6.4.4.2 allows the bare
   name when it is unambiguous (`data/enum`).
3. **`LEN` returns `UDINT`** (`stdlib/Strings.st`), and `LEFT`/`RIGHT`/
   `MID`'s lengths are `UDINT`, with no implicit `UDINT` to `INT`; ed.2
   table 29 and ed.3 table 34 give `LEN` an INT result
   (`strings/functions`, `strings/literals_escapes`, `strings/concat_assign`,
   `strings/declared_length`, `data/defaults`).
4. **`DATE - DATE`, `TOD +/- TIME`, `TIME * INT` are refused** (`E0305`;
   `docs/time-and-dates.md`: "only durations of the same type add and
   subtract"), all in ed.3 table 30 (`ops/date_time`, `ops/time_mul`).
5. **MIN/MAX take two inputs only** (adclz/rk#116; "no overload of 'MAX' takes 3
   parameters"), where table 32 makes them extensible; and `LT`, `GT`, ...
   exist only as operators (`ops/std_functions_ext`, `ops/time_functions`).
6. **EN/ENO on a function block**: the implicit form is an optional feature (ed.2 2.5.2.1a); declared in the function block, as `pou/fb_en_eno` does since issue #16, they are taken as plain variables: the body runs whatever EN is and ENO stays FALSE, where ed.2 2.5.2.1a applies the EN/ENO rules "when these variables are used".
7. **(Resolved in 84b343d) No SINGLE tasks**: "event-driven tasks (SINGLE) are not supported"
   (`E1410`, `config/event_single`).
8. **(Resolved in 84b343d) A negative based literal is a syntax error** (adclz/rk#115): `-16#10` gives
   "unexpected token(s): '# 1 0'" (`ops/literals`); `-(16#10)` is accepted.
   Not documented, and the only lexer defect met.
9. **`MUX` has no overload for unsigned integers, `SINT`, bit strings or dates** (adclz/rk#114) (`stdlib/Selection.st`: BOOL, INT, DINT, LINT, REAL, LREAL, TIME,
   STRING), while `SEL` has them all and table 32 declares both on ANY;
   `MUX(k, a, b)` on UINT is `E0809` "ambiguous overloaded call"
   (`ops/mux_types`, found by `tools/fuzz`). The help text of that error
   suggests `INT_TO_DINT(x)`, which rk does not declare (item 1).

Also found on 2026-11-07: **CONCAT accepts exactly two inputs**
(`strings/concat_ext`), although ed.3 table 34 makes it extensible, and
**MIN/MAX/LIMIT have no STRING overloads** (`strings/min_max_limit`,
table 32's ANY_ELEMENTARY). Both are refusals to compile, not wrong
results. `FIND` returns UDINT and INSERT's P is UDINT as well, so
`strings/find_int` and `strings/insert_positions` meet the same signed-type
restriction as item 3.

Semantic differences in what runs:

10. **(Not a defect) The counters stop at PV and 0** (`CV < PV`, `CV > 0`), as matiec and
   STruC++ do: permitted, since the NOTE under ed.3 table 46 leaves PVmax and
   PVmin to the implementer (raised on adclz/rk#117, withdrawn; only
   `undefined/ctu_pv_zero` still differs from the IronPLC record).
11. **(Not a defect) `F_TRIG` is the standard's**: rk's body is ed.3 table 45's, with `M`
    initially FALSE and Q = TRUE on a first evaluation with CLK FALSE as the
    table's NOTE says; adclz pointed this out on adclz/rk#117, and the suite's
    `edge/f_trig` trace was corrected (`notes/findings.md` #6).
12. **Untyped real literals are REAL**: `1.0E15 + 1.0` assigned to an LREAL
    is computed in binary32 (`ops/lreal_precision`), as RuSTy (#2037); rk
    documents it (`docs/math-operations.md`: "a literal computes at its own
    type first", write `LREAL#`).
13. Corners the standard leaves open (`undefined/`): a value outside a
    subrange raises a WebAssembly exception (rk's bounds checks; IronPLC
    stores it), real-to-integer ties round away from zero, a FOR bound is
    evaluated once, `TON` holds ET at the old PT when PT is raised after Q,
    a `TOF` with PT = 0 never raises Q, and assigning a literal longer than
    a `STRING[n]` is a compile error (`E0314`) rather than a truncation
    (`undefined/string_truncate`).

Everything else passes: the timers, `SR`/`RS`, structures, arrays
(two-dimensional and of structures), `CONTINUE`, `RETURN`, methods,
`VAR_IN_OUT`, string comparison, `REAL`/`LREAL` functions, bit strings,
configurations with globals and several instances, task priority. Integer
division by zero and an index out of bounds stop the scan as the IronPLC
records do (`undefined/div_zero`, `undefined/array_out_of_bounds`: SAME).

## truST (commit `d9ac48c`)

truST compiles a test to native code through its test harness, the same
build its runtime runs, and the driver runs one scan per record at the
record's PLC time, with the inputs written before the scan; a CONFIGURATION
runs with its own tasks. At this commit it passes all 91 conformant tests:

1. A periodic task runs at its start, then every interval, since
   trust-platform#640 (`config/event_single`, `config/global_exchange`,
   `config/globals_external`, `config/priority_order`,
   `config/two_periods`). Before it, a periodic task first ran one
   interval after its start, so every output it wrote was one scan behind
   the trace. ed.3 6.8.2 and the examples of Table 63 run a periodic task
   at its start, and so does ed.2 (2.7.2, table 50, example 1: the
   resource starts at t = 0 and its periodic tasks run at t = 0).
2. `pou/fb_method` passes since its methods are PUBLIC (issue #15), and
   `pou/fb_en_eno` since the function block declares EN and ENO and ENO is
   read in the call (issue #16).

`ops/bit_literals` (a based literal at `SHL`'s input, which ed.3 6.3.2 makes
a bit string literal) passes since trust-platform#629, which this commit
includes.

## RuSTy deviations (commit `e911ee5`)

The descriptions below were recorded at `e911ee5`. The suite verdicts
are unchanged at `1c4371b`; see the evidence for the current diagnostics.

RuSTy is not the subject of this suite, but the runs produced six clear
results, reported upstream to PLC-lang/rusty (#2032 to #2037), each with a reproducer
in `conformance/` and the output in `notes/evidence/rusty-run.txt`:

1. **Timers are one cycle late** (PLC-lang/rusty#2032): `libs/stdlib/src/timers.rs`,
   `is_in_preset_range` tests `elapsed <= PT`, so TON's Q rises, TOF's Q
   falls and TP's pulse ends when the elapsed time *exceeds* PT, one cycle
   after ET has reached PT. The standard's diagrams (and matiec's
   `START_TIME + PT <= CURRENT_TIME`) switch at equality.
2. **TP dies after a pulse that ends with IN already FALSE** (PLC-lang/rusty#2033) (`timers/tp`,
   cycles 6 to 11): `run_tp` only resets the block on a falling edge of IN
   seen *after* the pulse has expired. If IN fell during the pulse, no edge
   is seen afterwards, `is_running` stays TRUE, ET stays at PT, and a later
   rising edge of IN is ignored (`q=FALSE` at cycle 6 where a new pulse is
   due). The block recovers only after IN goes TRUE and FALSE again.
3. **SR/RS input names** (PLC-lang/rusty#2034) are `SET1`/`RESET` and `SET`/`RESET1`
   (`libs/stdlib/iec61131-st/bistable_functionblocks.st`), so programs
   written with the standard's `S1`/`R` and `S`/`R1` (ed.3 table 42) fail to
   compile with `E048 Could not resolve reference to S1`.
4. **Formal argument names on standard functions** (PLC-lang/rusty#2035, LIMIT declares MIN/MAX; fix in PR #2038): `LIMIT(MN := b, IN := a, MX := c)` and `SEL(G := g, IN0 := a, IN1 := b)` are rejected (E089 invalid call parameters, E048 could not resolve reference to MN), although table 31 names those parameters and 7.2.3.1 allows formal invocation of any function. The positional forms in `ops/std_functions` compile and pass. (`ops/std_functions_ext`)
5. **EN/ENO on a function block invocation** (PLC-lang/rusty#2036): with the implicit form, `c(EN := run_it, inc := inc)` was rejected (E089 invalid call parameters, E048 could not resolve reference to EN); that is an optional feature (ed.2 2.5.2.1a, "can also be provided by the manufacturer or user"), corrected in a comment on PLC-lang/rusty#2036. Since issue #16 the test declares EN and ENO in the function block: RuSTy accepts the declarations but runs the body whatever EN is and leaves ENO FALSE, where ed.2 2.5.2.1a says that "when these variables are used" EN controls the execution and ENO (`pou/fb_en_eno`).
6. **Untyped real literals are REAL** (PLC-lang/rusty#2037): in `big := 1.0E15 + 1.0` with `big : LREAL`, the sum is computed in binary32 and then widened, so `big` is 999999986991104 instead of 1000000000000001. ed.3 6.3.2 leaves the type of an untyped literal to its context; an `LREAL#` prefix would avoid it. (`ops/lreal_precision`)
7. **A subrange variable starts at 0, not at its lower limit** (PLC-lang/rusty#2039)
   (`data/defaults`, `SMALL : INT (5..10)` reads 0 where ed.3 6.4.4.4.3 gives
   5; IronPLC and both matiecs give 5, STruC++ also 0). Every other lot 4
   test passes on RuSTy, CONTINUE and METHOD included.
8. **`LIMIT` with MN > MX returns MN** (PLC-lang/rusty#2040, `ops/limit_inverted`): the same
   `MN` first order as matiec item 14 and STruC++ item 13, where the
   standard's formula `MIN(MAX(IN, MN), MX)` gives MX.
9. **MIN, MAX and LIMIT on STRING do not link** (`strings/min_max_limit`, not yet
   reported upstream): `libs/stdlib/iec61131-st/selectors.st` declares
   `MIN<T: ANY_ELEMENTARY>`, `MAX` and `LIMIT` the same way, so `plc` accepts
   them on STRING (ed.3 table 32) and emits calls to `MIN__STRING`,
   `MAX__STRING` and `LIMIT__STRING`, but `libs/stdlib/src/types.rs` defines
   them only for the bit-string, integer and date/time types, and linking
   with `libiec61131std.a` fails on those undefined references.
10. **A MUX whose selector is a MUX call crashes the compiler**
   (`ops/mux_nested_selector`, not yet reported upstream):
   `r := MUX(MUX(k, a, b), a, b);` makes `plc -c` die with SIGSEGV in
   LLVM's `LowerExpectIntrinsicPass` (`GeneratedModule::persist_to_obj`),
   and `plc --ir` stops on "label expected to be numbered '5' or greater":
   the IR generated for the inner MUX is invalid. `MUX(ABS(MUX(..)) MOD 4,
   ..)` and `MUX(k + MUX(..), ..)` crash the same way; a SEL, MAX or ABS as
   selector, a MUX as an input, and `ABS(MUX(..))` compile. Found by
   `tools/fuzz`: all 34 RuSTy divergences of the 2026-11-16 round 3.

Also observed, not a deviation: `TIME` is 32-bit milliseconds in this
build (so `T#500ms` in a trace is the integer 500 in the generated code),
which is why the driver passes milliseconds rather than nanoseconds.
