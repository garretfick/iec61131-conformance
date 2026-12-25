# Commands that produced the evidence (updated 2026-11-07)

All run from the suite root unless noted. Checkouts live in a sibling
`scratch/` directory; `ironplc-src` is a symlink to `scratch/ironplc`.

```sh
# IronPLC 11effb5 (workspace 0.262.0, 2026-12-25)
git clone https://github.com/ironplc/ironplc scratch/ironplc
git -C scratch/ironplc checkout 11effb520b2722232f1e7a98e8e394db3bae0c04
(cd scratch/ironplc/compiler && cargo build --release --bin ironplcc)
ln -s $PWD/scratch/ironplc ironplc-src
(cd harness/ironplc && cargo +1.100.1 build --release)
./harness/ironplc/target/release/iec61131-conformance-ironplc \
    --ironplcc ironplc-src/compiler/target/release/ironplcc --record conformance \
    > notes/evidence/ironplc-run.txt

# matiec dd35fae (2026-11-15)
apt-get install -y flex
git clone https://github.com/beremiz/matiec scratch/matiec
git -C scratch/matiec checkout dd35fae5004b5c678a8e31d0afe96fd504f7166b
(cd scratch/matiec && autoreconf -i && ./configure && make -j4)
python3 -I harness/matiec/run.py --iec2c scratch/matiec/iec2c \
    --matiec-lib scratch/matiec/lib --record conformance > notes/evidence/matiec-run.txt

# OpenPLC_v3 b5d4135 (its bundled matiec fork, utils/matiec_src; 2026-11-01)
git clone --depth 1 https://github.com/thiagoralves/OpenPLC_v3 scratch/openplc
(cd scratch/openplc/utils/matiec_src && autoreconf -i && ./configure && make -j4)
python3 -I harness/matiec/run.py --iec2c scratch/openplc/utils/matiec_src/iec2c \
    --matiec-lib scratch/openplc/utils/matiec_src/lib --record conformance > notes/evidence/openplc-run.txt

# STruC++ 225c93e (v1.0.0, built from source with Node 22; 2026-12-04)
git clone https://github.com/Autonomy-Logic/STruCpp scratch/strucpp
(cd scratch/strucpp && git checkout 225c93eb973d8b670e5bb9c4627ea8c1acd67fac && npm ci --ignore-scripts && npx tsc && node scripts/rebuild-libs.mjs)
python3 -I harness/strucpp/run.py --strucpp "node scratch/strucpp/dist/node/cli.js" \
    --runtime-include scratch/strucpp/src/runtime/include --record conformance > notes/evidence/strucpp-run.txt

# RuSTy 1c4371b (LLVM 21 from apt.llvm.org)
curl -fsSL https://apt.llvm.org/llvm-snapshot.gpg.key | gpg --dearmor -o /etc/apt/trusted.gpg.d/llvm.gpg
echo "deb https://apt.llvm.org/noble/ llvm-toolchain-noble-21 main" > /etc/apt/sources.list.d/llvm.list
apt-get update && apt-get install -y llvm-21-dev libpolly-21-dev liblld-21-dev clang-21 lld-21 libzstd-dev
git clone https://github.com/PLC-lang/rusty scratch/rusty
git -C scratch/rusty checkout 1c4371b2351ad19de2726dd8bc74412186b6476f
export LLVM_SYS_211_PREFIX=/usr/lib/llvm-21 LLVM_CONFIG=/usr/lib/llvm-21/bin/llvm-config PATH=/usr/lib/llvm-21/bin:$PATH
(cd scratch/rusty && rustup toolchain install 1.100.1 --profile minimal && cargo +1.100.1 build --release && cargo +1.100.1 build --release -p iec61131std --features mock_time)
python3 -I harness/rusty/run.py --plc scratch/rusty/target/release/plc \
    --rusty-src scratch/rusty --record conformance > notes/evidence/rusty-run.txt

# 4diac IDE 3.3.0 + FORTE 3.3.0 (2026-11-01; CI: ubuntu-24.04, xvfb-run)
curl -fsSL -o 4diac-ide.tar.gz "https://download.eclipse.org/4diac/releases/3.3/4diac-ide/4diac-ide_3.3.0-linux.gtk.x86_64.tar.gz"
mkdir -p scratch/4diac-ide && tar -xzf 4diac-ide.tar.gz -C scratch/4diac-ide --strip-components=1
# (on macOS: the .dmg of the same directory, --ide pointing at 4diac-ide.app)
git clone -b 3.3.0 https://github.com/eclipse-4diac/4diac-forte scratch/4diac-forte
cmake -S scratch/4diac-forte -B scratch/4diac-forte/build -DFORTE_ARCHITECTURE=Posix \
    -DFORTE_BUILD_EXECUTABLE=OFF -DBUILD_SHARED_LIBS=ON -DCMAKE_BUILD_TYPE=Release \
    -DFORTE_MODULE_IEC61131=ON -DFORTE_MODULE_CONVERT=ON -DFORTE_MODULE_UTILS=ON \
    -DFORTE_COM_ETH=OFF -DFORTE_COM_FBDK=OFF -DFORTE_COM_LOCAL=ON && cmake --build scratch/4diac-forte/build -j8
xvfb-run -a python3 -I harness/4diac/run.py --ide scratch/4diac-ide --forte-src scratch/4diac-forte \
    --forte-build scratch/4diac-forte/build --record conformance > notes/evidence/4diac-run.txt

# rk 84b343d (adclz/rk, Rust 1.97.1 from its rust-toolchain.toml; 2026-12-06)
git clone https://github.com/adclz/rk scratch/rk
(cd scratch/rk && git checkout 84b343dde9df002fa2910c0e29d6503b09392e2c && cargo build --release -p rk)
(cd harness/rk && cargo build --release)
./harness/rk/target/release/iec61131-conformance-rk --rk scratch/rk/target/release/rk --record conformance \
    > notes/evidence/rk-run.txt

# truST a41c95a (2026-12-07; Rust 1.99.0 from its rust-toolchain.toml)
git init -q scratch/trust
git -C scratch/trust fetch -q --depth 1 https://github.com/johannesPettersson80/trust-platform a41c95a7cb5cde206377feae992d24cabe9d5c66
git -C scratch/trust checkout -q FETCH_HEAD
(cd scratch/trust && rustup toolchain install && cargo fetch --locked \
    && cargo build --release --locked -p trust-runtime --example conformance_driver \
    && bash scripts/native/build_toolchain_libraries.sh "$PWD/toolchain" x86_64-unknown-linux-gnu)
python3 -I harness/trust/run.py --driver scratch/trust/target/release/examples/conformance_driver \
    --toolchain scratch/trust/toolchain --record conformance > notes/evidence/trust-run.txt

# Lean 4.35.0 (elan)
curl -sSfL https://github.com/leanprover/elan/releases/latest/download/elan-x86_64-unknown-linux-gnu.tar.gz | tar xz
./elan-init -y --default-toolchain stable
python3 -I formal/gen_traces.py
(cd formal && lake build)
```

Beremiz: cloned (`scratch/beremiz`) and inspected only; see notes/comparison.md.

## Refresh of 2026-11-07

The six locally available runtimes above were run over all 99 tests with
their pinned revisions unchanged. Checkouts were in sibling `../scratch/`,
so compiler/library options used absolute paths from `realpath ../scratch`.
RuSTy was not installed locally; its evidence file was left unchanged.

C/C++ build-error cases were rerun after fixing diagnostic normalisation:
the matiec and STruC++ harnesses now replace the library root with
`<matiec-lib>` / `<strucpp-runtime>` before truncating stderr. The other
normalisations remain those in `.github/scripts/check-evidence.sh` (suite
root, temporary paths, ANSI colours, object offsets, Eclipse timestamps).
All 94 pre-existing verdicts were checked against the captured full run
for each available runtime; only new tests and build-error excerpts changed.
The new results have hand derivations in their `.trace` headers.

See `notes/fuzz-2026-11-07.md` for the fuzz commands and their results.

## Refresh of 2026-11-15

The 2026-11-07 refresh had added `strings/compare_le_ge` and
`strings/len_int` only, and its build-error excerpts predated the
`<matiec-lib>` / `<strucpp-runtime>` masking. The same six runtimes, at the
same pinned revisions, were rerun over all 99 tests with absolute
`../scratch` paths, and the outputs normalised as `check-evidence.sh` does
(with `RUNNER_TEMP` set to the scratch directory). For IronPLC, matiec,
the OpenPLC fork, STruC++ and rk, every pre-existing verdict is unchanged;
the files differ only by the five new tests and by the masked, re-cut
build diagnostics.

For 4diac, only the blocks of the five new tests were inserted into the
existing file. Locally, the IDE fails `data/enum` on `COLOR.dtp` ("Unknown
source type EnumeratedType") instead of the CI's undefined-variable
messages: the verdict (FAIL) is the same, but the local diagnostic was not
recorded in place of the CI one.

Later the same day `pou/inout_array_element` and `pou/output_array_element`
were added (101 tests). The five runtimes were rerun over the whole suite
in the same way: only those two blocks and the summary lines changed. For
4diac, the two blocks of a run on those two tests were inserted, and its
summary line counted them (one PASS, one ERROR).

## Refresh of 2026-11-16

Four structure tests were added (105 tests): `data/struct_init`,
`data/struct_element_copy`, `pou/inout_struct_field` and
`pou/output_struct_field`. IronPLC, matiec, the OpenPLC fork, STruC++ and rk
were rerun over the whole suite as on 2026-11-15. Only the four new blocks
and the summary lines changed. For 4diac, the blocks of a run on the four
tests were inserted, and the summary counts them (three PASS, one ERROR).
RuSTy's file is updated separately, on its own branch, because CI runs that
job only on pull requests and on the weekly schedule.

## RuSTy refresh of 2026-11-16

RuSTy (still e911ee5) was rerun over all 105 tests on a NixOS VM, with
LLVM 21.1.8 from nixpkgs instead of apt.llvm.org and gcc 13 to link the
driver, in a `mkShell` over `gcc13Stdenv` with `llvmPackages_21` (`llvm`,
`llvm.dev`, `libllvm`, `clang`, `lld`), libffi, libxml2, zlib, zstd and
ncurses, and `LLVM_SYS_211_PREFIX` and `LLVM_CONFIG` pointing at
`llvmPackages_21.llvm.dev`. The build and run commands are the ones above,
with `TMPDIR=/tmp` for the run: nix-shell's longer temporary directory
would move the point where the harness truncates a long diagnostic.
Before recording, the output was normalised: ANSI codes stripped,
`/tmp/rusty-<test>-*/` masked to `<tmpdir>/`, and the store path of
`ld.bfd` written as CI's `/usr/bin/ld`.
The 89 blocks already recorded are unchanged; the file gains the sixteen
tests added since 2026-11-02 and the new summary line.

## matiec bump of 2026-11-16

Upstream matiec moved from 3a41303 to c316fe5. It was built at c316fe5 on
the NixOS VM in `~/shell.nix` (gcc 13, as CI) and run over all 105 tests
with `TMPDIR=/tmp`. Before recording, the output was normalised as the other
files: ANSI codes stripped, `/tmp/cc*.o` written `<obj>`, code offsets
`(.text+<off>)`, and the store path of `ld.bfd` written `/usr/bin/ld`.
Only the blocks of seven tests and the summary line changed:
`config/priority_order` and `strings/functions` FAIL to PASS (7a7f933,
4454518), `ops/date_time`, `ops/time_arith` and `ops/time_functions` ERROR
to PASS (45f5f27), and `ops/time_mul` ERROR to FAIL (it builds now, and
shows the `__time_mul` overflow of comparison item 15). The OpenPLC fork's
pin and evidence are unchanged.

## Batch 1 of 2026-11-20

Eight tests were added (`pou/fb_edge_inputs`, `ops/compare_extensible`,
`ops/mod_negative`, `data/long_types`, `ops/bcd_conversions`, `ops/move`,
`data/enum_qualified`, `data/var_constant`). Their blocks come from the CI
run of pull request #26 at the pinned commits of all eight runtimes (run
44689825668, the CI jobs' own commands above). They were normalised as
`check-evidence.sh` does (ANSI codes stripped, the runner's checkout and
temporary directory written `<root>` and `<tmp>`, `<tmpdir>`, `<forte>`)
and inserted in each file in test order, with the summary line recounted.
The blocks already recorded are unchanged.

## matiec refresh of 2026-12-07

matiec was built at dd35fae and run over the 117 tests on Linux with
GCC 12.2. The verdicts are unchanged from c316fe5. The diagnostics of four
C build errors changed; rerunning those four cases at c316fe5 with GCC 12
reproduced the previous evidence. CI uses GCC 13 and checks the new output.

## IronPLC refresh of 2026-12-07

IronPLC cc3768e (0.259.0) and its VM were built with Rust 1.100.1. The
full suite was run with the ed.3 dialect from PR 34. Compared with 6e40df2
run with the same dialect, 18 conformant tests changed from FAIL to PASS,
and two implementation-defined tests changed from SAME to DIFFERS.

## IronPLC refresh of 2026-12-08

IronPLC f94e8e7 (0.259.0 and four commits, among them ironplc#2751 and
the `ironplc-vm-variables` crate of ironplc#2753) and its VM were built
with Rust 1.100.1. Compared with cc3768e, `data/array_2d` changed from
FAIL to PASS; nothing else changed.

## IronPLC refresh of 2026-12-25

IronPLC 11effb5 (workspace 0.262.0) and its VM were built with Rust
1.100.1. The harness was changed for the VM API of ironplc#2839, which
takes times as `Duration`; it no longer builds against older pins.
Compared with f94e8e7, six tests changed from FAIL to PASS:
`ops/bcd_conversions`, `ops/compare_extensible`, `pou/fb_edge_inputs`,
`pou/fb_in_out`, `pou/inout_array_element` and `pou/inout_struct_field`.
`pou/fb_en_eno` still fails, with another diagnostic. No other verdict or
recorded value changed.

## STruC++ refresh of 2026-12-07

STruC++ 225c93e (v1.0.0) was built with Node 24.7.0 and run over the 117
tests on Linux with Node 22.23.5 and GCC 12.2. The same results were
reproduced with Node 24.7.0.
CI uses Node 22 and GCC 13, and checks for platform-dependent diagnostics.

## RuSTy refresh of 2026-12-07

RuSTy 1c4371b was built with Rust 1.100.1, LLVM 21.1.8 from Homebrew
and the mock-time standard library. The 117 test verdicts are unchanged
from e911ee5; two diagnostics changed. CI uses Ubuntu LLVM 21 and checks
for platform-dependent diagnostic differences.

## truST refresh of 2026-12-07

truST a41c95a was built with Rust 1.99.0 and run over all 117 tests. Its
recorded output is byte-for-byte identical to the evidence from d9ac48c.

## rk refresh of 2026-12-07

rk 84b343d was built with Rust 1.97.1. The harness extracts the scheduled
core module from the emitted component, uses its exported memory, and drives
SINGLE task edges from the schedule. Of 117 tests, 81 conformant tests
pass, 18 fail, 11 implementation-defined tests are SAME and 7 DIFFERS.
Compared with 20761dd, 13 conformant tests changed from FAIL to PASS, one
from PASS to FAIL, and one implementation-defined test from DIFFERS to SAME.
