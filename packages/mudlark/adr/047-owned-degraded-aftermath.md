# ADR-M-047: Owned Degraded Aftermath

**Status:** Selected target for 2.0

**Date:** 2026-12-06

**Spec:** §IDEA M-17.4, §THEORY M-A.18

**Spec divergence:** Yes — the common first-commit boundary, outer bulk boundary and removal of implicit recovery are implemented. Legacy public graph mutations remain; distinct owner and degraded types, restricted borrowing and deliberate degradation are available, while exclusive public mutation ownership and typed handoff require implementation.

**API:** Every public graph mutation, deliberate degradation, and degraded ownership

**Surface:** 2 (Film); ownership and guards also affect Emulsion

**Relates to:** ADR-M-025, ADR-M-043, ADR-M-044, ADR-M-048, ADR-M-049, ADR-M-050

## Context

An interruption can leave changed primary values, stale aggregates, incomplete candidate coverage, inconsistent links or incomplete plateau bookkeeping.

A coherent state does not establish completion of an interrupted operation. General graph access cannot safely assume that an interrupted state is coherent.

Keeping such storage in a separate owning type makes the loss of ordinary graph capabilities explicit. Persistence can preserve the remaining state without claiming that it is usable.

## DG-I1 — Exclusive ready capability

Ready and degraded graph objects are distinct types with exclusive ownership of their stored state.

Before the first commit write, a mutation retains readiness. Immediately before that write, the owning mutation mechanism stores the degraded state and withdraws every publicly usable ready capability. Only successful completion of that same uninterrupted mutation, including required repair and maintenance, may publish readiness again.

After interruption, abandonment of armed work, or deliberate degradation, 2.0 provides no transition to the ready type. A degraded object exposes no graph query or mutation capability in 2.0.

**Argument.** The owner retains the storage while a private scope has exclusive mutable access. Arming changes its ownership state before mutation can invalidate invariants. The scope cannot make public ready access available. Its success path alone reconstructs that capability. An unwind, returned commit failure or forgotten armed scope therefore leaves the owner degraded without depending on a destructor.

Successful completion of an operation still in progress is not restoration of a publicly degraded object.

**Falsifiers.** A public mutable ready reference surviving arming; an interrupted ready object remaining usable; a forgotten scope releasing readiness; a degraded deserializer returning ready; or an ordinary method converting degraded to ready in 2.0.

## Decision

**DC-047-1 — Guard boundary.** Every consistency policy uses the same first-commit boundary and ownership rule, DG-I1.

The outermost public mutation arms immediately before its first commit write. Arming stores degraded ownership before that write occurs. Only successful finalization of that uninterrupted mutation, including repair and maintenance, restores ready ownership.

A **commit write** includes graph-owned primary values, aggregates, cache slots, evidence, governance-establishment state, queues and counters. Validation and preflight use non-writing reads and local staging. A helper that writes such state has entered commit and must first arm the scope.

Governance preparation and depth-cache population are not exempt because they precede a structural change.

A refusal or user-arithmetic panic before outer arming leaves the initially ready graph ready. After arming, any unfinished exit leaves it degraded.

For bulk insertion, the first inner commit arms the outer scope. A later inner validation refusal after an earlier observation committed is an interrupted outer operation, not a refusal that returns the original ready graph. It leaves the entire graph degraded, even when the completed prefix and the later refusal have not damaged its structure.

**DC-047-2 — Two owning types; no restoration in 2.0.** The ready graph and degraded object are distinct types.

The degraded object owns the remaining graph storage. It exposes no ordinary mutation, graph query, extraction, traversal, sampling, reconstruction, cloning of the graph, or conversion to the ready type in 2.0. Its supported data operations in 2.0 are serialization and deserialization under ADR-M-050.

There is no recovery or certification entry point in 2.0, including for nonnegative IEEE graphs. A degraded object is never made ready merely because the stored state happens to be coherent.

Ordinary ownership transfer and destruction remain possible. They do not inspect or certify the graph.

Graph reads that can be supported safely are deferred, not ruled out for future versions. The representation also leaves room for future details of what went wrong; preserving that room does not introduce diagnostic inspection in 2.0.

**DC-047-3 — Deliberate degradation.** A ready graph provides a consuming operation that returns a degraded object.

This transition moves ownership without graph traversal, arithmetic, allocation or maintenance. The graph was intact when deliberately degraded, but the resulting type makes no stronger promise than any other degraded object. There is no inverse operation in 2.0.

A cause tag distinguishes requested from interrupted degradation. Its public enum is non-exhaustive so later causes can be added without breaking exhaustive matches in consumers; consumers include a wildcard arm. The tag retains no arbitrary panic payload and grants no graph-read capability.

**DC-047-4 — No-panic degraded operations.** Degraded serialization and deserialization satisfy DG-I2. They report supported failures as errors and never use graph algorithms to recover a serialization view.

The guarantee covers every memory-safe stored state that interrupted operations can leave. It does not treat arbitrary memory corruption, unsafe-code violations or process termination as recoverable graph states.

Destruction releases physically owned containers without following graph links, trusting logical counts, repairing the graph or invoking user arithmetic. Stored coordinates and accumulator values retain their `Copy` requirements: they cannot implement `Drop` or contain values requiring user destructors. Package-owned retained fields and inert archive fields must likewise be destructible without graph-dependent assertions or user callbacks. The degraded object retains no arbitrary panic payload or user-owned callback.

No `Debug`, `Display` or other degraded formatting operation traverses stored user values. In 2.0 the degraded type provides no such formatting interface; formatting an owning handle must not delegate to the retained graph’s derived `Debug` implementation. Serialization errors use package-owned error data rather than formatting stored values.

Do not expose a blanket generic Serde path whose user callbacks can panic while claiming this contract. The scope and implementation of safe encoding are specified separately.

**DC-047-5 — Independent objects.** A ready clone made before an interruption remains independent and ready. Previously extracted, independently owned images are unaffected.

No degraded clone or inspection API is introduced in 2.0. A persistence round trip yields another degraded object, not a ready clone.

## Ownership realization

Use an owning handle whose private state contains exactly one of:

- a ready graph value;
- a degraded object owning the same storage.

The public roles are `GraphOwner`, `GvGraph` for the ready graph, and `DegradedGraph`. Concrete generic-parameter and result spelling follows the API implementation.

The owner permits ready-state reads only while it contains the ready variant. Mutations run through the owner; they do not expose an escapable mutable ready reference. The degraded type itself implements no mutation or graph-read traits.

An owned ready `GvGraph` outside the handle retains ready reads, independent cloning and consuming degradation. To mutate it, the caller installs it into the owning handle; no public `&mut GvGraph` mutation bypass remains. Consuming the handle returns its actual ready or degraded variant, not an unchecked ready graph.

A mutation scope:

1. Begins unarmed while the owner retains ready ownership.
2. Performs validation without graph writes.
3. Immediately before the first commit write, moves the stored core into the degraded variant through a nonallocating, nonpanicking internal transition.
4. Borrows that core privately for the in-progress operation.
5. Performs required repair and maintenance.
6. On success alone, performs the nonpanicking ownership transition back to ready.

Any private temporary representation used to implement the variant change must not be observable or survive a fallible call. It must not drop the core. There is no publicly usable third state.

A returned post-write failure leaves the owner degraded. The caller can consume the owner and take its degraded variant. A validation refusal before outer arming leaves the owner ready.

A real unwind does not return a mutation result. If the caller catches that unwind while retaining the owning handle outside the caught closure, the handle still owns:

- the ready graph, if outer arming never occurred;
- the degraded object, if commit began.

The handle does not catch arbitrary panics merely to put them in an error value, and it does not retain an arbitrary panic payload inside the degraded object.

If unwinding destroys the caller’s owner too, ownership is destroyed normally; no returned object is promised. With aborting panics or process termination, there is no surviving caller to receive an object.

## Leak safety and nested scopes

An abandoned, unfinished armed scope cannot release readiness. The owner already contains the degraded object before graph writes begin. Forgetting the scope therefore leaves degraded ownership even if no destructor runs.

The guard destructor performs no repair, allocation, comparison, user arithmetic or maintenance. At most it repeats a nonpanicking degraded-state store; it never restores ready ownership.

Each observation inside bulk insertion uses a nested scope. Its first write arms the outer scope if necessary. The outer loop cannot advance until the inner scope has completed repair and maintenance. An inner scope establishes the next size boundary but cannot restore the public ready type.

An inner or outer unwind performs no maintenance. If the outer operation was armed, the owner remains degraded.

Safe callbacks cannot re-enter the same graph while its exclusive mutation scope is held. The callback interface must not expose the graph or a re-entrant mutation handle. Callbacks may operate on other graphs.

## Public mutation results

The mutation surface reports normal validation refusals explicitly and distinguishes them from unfinished commit work.

For the owning-handle form, the result need not duplicate ownership:

- successful result: owner is ready;
- pre-write refusal: owner is still ready;
- reported failure after commit: owner is degraded;
- actual unwind: no result; the retained owner has the state described above.

A call on an owner already containing a degraded object refuses without graph access. It cannot reach a graph mutation method through the degraded type.

This applies to observation, decay, bulk insertion, standalone maintenance and runtime limit setting. Iterator or callback panics remain possible during ready mutation; they do not weaken the degraded object’s own no-panic contract.

An unchanged `&mut GvGraph` API that leaves an interrupted value publicly typed as an ordinary graph does not implement this ownership contract. The current mutable implementation converts private unsuccessful repair outcomes to declared panics and leaves an armed graph interrupted; this adapter does not provide typed public ownership. Existing mutation traits migrate to the owner.

## Ownership alternative considered: consuming mutations

A consuming mutation could return either a ready graph with its result, a ready graph with a validation refusal, or a degraded object after a reported interruption.

This is a clear normal-return model, but a true unwind cannot return any of those variants. Without an owner retained outside the call, the graph is dropped during unwinding. Catching panics inside every consuming operation adds panic containment and payload-disposal concerns.

The owning-handle realization preserves ownership across a caller-caught unwind without requiring internal panic catching. Consuming convenience wrappers can be considered later; they must not claim ownership survives an unwind when it does not.

## Alternatives not taken

| Alternative | Reason not taken |
|---|---|
| Hybrid recovery | Creates policy-dependent reuse and reader promises. 2.0 instead has one degraded ownership contract and no restoration. |
| Recovery attempts for every policy | Requires certification, repair and failure semantics beyond preserving degraded storage. Deferred. |
| Permanent refusal in an ordinary graph object | Prevents mutation but does not express loss of ready capability through the selected owning types. |
| Unchanged panicking mutation signatures alone | Cannot provide the required ownership handoff while leaving an ordinary graph value available after interruption. |

Inspection is deferred separately: unrestricted inspection is not promised, and any future read must be safe over the states its contract admits. No graph-read API is offered in 2.0.

## Future restoration contract — not 2.0 work

A future restoration method belongs to the degraded object and consumes `self`. Its conceptual result is either:

- a ready graph together with a restoration-success report; or
- another degraded object retaining the remaining state.

No such method, placeholder that grants reuse, or certification implementation is added in 2.0.

Before returning a ready graph, future restoration must establish:

1. G reachability, both directions of links, geometry and correspondence with occupied slots.
2. V reachability, valid fanout, both directions of links and one-to-one G/entry correspondence.
3. Valid primary values and consistent copies.
4. Recomputed counts, including the node count used by admission.
5. Current G and V folds with applicable checked arithmetic and evidence.
6. Rebuilt plateau state satisfying P-I1–P-I5.
7. Complete governance enumeration and completed repair under the applicable comparison regime.
8. No pending queue, in-flight candidate or unfinished publication work.
9. Maintenance under the committed limits before permitting new ordinary creation.

An orphan, missing entry, incompatible primary copy or unrepresentable authoritative total requires refusal unless a separately specified repair can determine the correct state.

Opaque restoration would not gain numerical certification merely by rebuilding folds. Signed and nonfinite restoration would not borrow the nonnegative termination theorem. Lost numerical history must remain marked absent.

A future restoration failure must retain degraded ownership. It must not silently complete an uncommitted limit request. Successful restoration would establish usability, not rollback, completion of the interrupted operation, exactly-once observation delivery or permission to replay input.

## Consequences

All policies lose unrestricted reuse after interruption. Nonnegative IEEE graphs also lose their existing recovery path in 2.0. This is a breaking change.

The guard and owning state are common costs. Exact and Opaque policies can retain zero IEEE-radius storage without having zero ownership, admission or coverage work.

The ready mutation surface changes. Generic mutation traits, examples, bulk insertion and immediate consumers must migrate together.
