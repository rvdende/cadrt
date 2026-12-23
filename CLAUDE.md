# cadrt — a formally verified B-rep CAD kernel in Rattle

cadrt is a boundary-representation CAD kernel written in [Rattle](https://github.com/anthropics/rattle)
(fork: rvdende/rattle, checked out at ~/work/rattle), with contracts and proofs in AnTT.
Sibling kernel to learn from (read, don't copy blindly): ~/work/leancad (Lean 4). Not ~/work/cadrs: see the licence rule below.

## Goals
- Pass the brep-bench (~/work/brep-bench, add a `kernels/cadrt` adapter like `kernels/leancad`) and
  brep-conformance (~/work/brep-conformance, adapter like ~/work/brep-conformance-leancad) suites.
- Formal verification: every kernel operation carries `requires`/`ensures` contracts, proved, against a
  mathematical spec over the reals (see rattle/examples/ray_tracer for real-number spec → float refinement).
- Be the best CAD kernel implementation possible in Rattle. Keep going until an independent reviewer agent rates it 10/10.

## Rules
always make sure kernel features like fillets and chamfers etc.. are only implemented in a generic way that is never over fitted to specific geometry or cases, but should work in all cases.

use AnTT/Rattle contracts to prove features and maximize the reliability and flexibility of features.

always use AnTT where it is possible and would improve reliability. when you come across code in cadrt that would benefit from a contract, an invariant or a proof, add it.

only use references whose code is licensed MIT or Apache-2.0: never read, copy or port anything under the GPL or LGPL, or derived from such code. check the licence and the origin of a file before using it; if its origin is unclear, do not use it.
do not open the source of cadrs's kernel (~/work/cadrs/crates/cadrs_kernel), or of its crates cadrs_freecad and cadrs_cq2fs: parts of them are under LGPL-2.1, and its NOTICE says the list of those parts is not complete.

always search for existing code we can copy or port (AnTT's translated Mathlib in ~/work/rattle/antt/mathlib, rattle's library and examples, leancad's proofs, other provers' libraries) rather than invent it ourselves. Only if none exists should we invent. Keep the licence and say where copied code came from.

use the minimum amount of code needed to get the maximum flexibility, usefulness and performance.

always use the smarter way that is better in the long run than the easier way that is quicker to do. even if it takes more work.

if an exact mathematical answer exists, we should be able to match it exactly.

never use magic numbers to get tests or cases to pass: no tolerance, step count, sample count or threshold picked or loosened until a result comes out right. every constant needs a reason that holds for any input: a tolerance scaled by the problem's size, a step or count derived from the geometry. if a case only passes with a tuned number, the method is wrong; fix the method.

the only constants in the kernel are tolerances, and they are all defined in one place. every other number is derived from the input, or from a tolerance.

never over fit to brep-bench or any other test: all kernel code is general purpose and written to work in all cases, not only the ones that are tested.

never special-case benchmark inputs (case names, specific dimensions, known answers).

where suites, kernels or texts differ on a convention (how two crossing fillets meet, whether a shell keeps its corners rounded or sharp), offer each as an option of the operation, with the API's default, instead of choosing one.

never add comments unless specifically requested. remove any comment that is not both accurate and critical to have.

## Compute
Heavy work (the rattle bootstrap: 4–6 h on 12 cores / 32 GiB; full bench runs; proof checking) can be offloaded to
gray: `ssh rouan@gray.local` (32 threads, 61 GB, shared with GitHub runners — never touch `gh-runner@*` / `job-*`
units, keep your work under ~/work/cadrt-* on gray, check free memory before starting big jobs).

## Publishing
Push directly to github.com/rvdende/cadrt (main) at significant milestones (compiler builds, first primitive,
first boolean, first bench pass, each big jump in pass rate, proofs landing). Commit messages end with:
Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Keep docs/PROGRESS.md up to date: bench/conformance pass counts, what is proved, what is trusted/axiomatized, next steps.
