# ADR-M-050: Degraded-State Persistence

**Status:** Selected target for 2.0

**Date:** 2026-12-06

**Spec:** §IDEA M-17.4 and §THEORY M-A.18 for degraded-state semantics

**Spec divergence:** Yes — degraded ownership retains live graph storage, but no raw graph-state persistence or inert imported representation exists yet.

**API:** Fallible degraded serialization and deserialization

**Surface:** 2 (Film); the inert encoded representation is Prints, with internal storage enumeration in Emulsion

**Relates to:** ADR-M-022, ADR-M-032, ADR-M-040, ADR-M-042, ADR-M-047

## Context

Existing serialization covers detached snapshots and views. A PEWEI is a reading of a coherent graph, not its complete mutable state. Extracting it from degraded storage would depend on precisely the invariants that may be absent.

Degraded persistence therefore needs a separate representation. It must preserve records without interpreting their links or recomputing their meaning.

## DG-I2 — Degraded persistence is non-validating and non-panicking

Supported degraded serialization and deserialization operate on physically bounded stored records, not graph reachability or numerical coherence.

They return success or a reported format, resource or unsupported-encoding error. They do not panic because of broken graph links, cycles, inconsistent logical counts, nonfinite values, partial repair, or malformed encoded input.

Successful decoding produces only a degraded object. It does not certify, normalize or repair the state.

**Argument.** Encoding enumerates owned storage by its actual container lengths, recording graph references as data. It does not dereference those references or evaluate graph arithmetic. Decoding checks the wire envelope, lengths, tags and resource limits using checked operations and stores inert records. It does not rebuild a navigable graph or perform comparisons on imported coordinates.

Decoder limits are supplied explicitly by the caller for input bytes, records, nesting and allocation; declared lengths are also checked against the remaining input and the remaining resource allowance before allocation or iteration.

The guarantee requires an encoding path that does not invoke arbitrary user serialization, arithmetic, formatting or callback code. Unsupported value encodings return an error. The supported encoding scope is specified in ADR-M-050.

**Falsifiers.** Following a corrupt parent link; indexing an array by an unchecked stored count; invoking graph extraction; normalizing a NaN; calling an arbitrary Serde implementation under an unconditional no-panic claim; unchecked length arithmetic; or decoding a degraded archive as a ready graph.

## Decision

**DC-050-1 — Separate degraded envelope.** Use an explicitly versioned envelope marked degraded. It is neither the PEWEI format nor a ready-graph continuation format.

The envelope identifies its format version, geometry representation, coordinate and value encodings, domain depth, feature shape and stored-state schema.

The payload records the state still owned after interruption, including:

- all physical G and V slots, including unoccupied slots where storage retains values;
- actual container lengths, occupancy data, free-list order, generations and recorded counts separately;
- roots, links, node tags and complete fixed-capacity child storage, with recorded logical lengths kept as data;
- own values, aggregates, caches, radii and evidence;
- committed configuration and limit metadata, including explicit input, effective hard limit and its source where stored;
- queues, pending plateau work, plateau records and correspondence bookkeeping;
- structural diagnostics and other graph-owned state necessary to describe the retained storage.

The archive does not invent local temporaries already lost during unwinding. Missing operation context must not be represented as proof that the operation completed. No exact-replay or future-restoration-success claim follows.

**DC-050-2 — Physical enumeration.** Encoding walks actual owned containers, not G/V links. A corrupt root, cycle, orphan, duplicate link or inconsistent count is serialized as data.

Do not use `extract`, graph iterators, `Arena::get` on stored handles, reconstruction, normalization, graph validation, value comparison, or cached count fields as loop bounds.

For collections keyed by coordinates, encode their physically stored records without re-sorting or looking up keys. On import retain inert sequences; do not rebuild a comparison-driven map from untrusted records.

Floating values use an encoding that preserves their bits, including infinities, signed zero and NaNs. Numerical domain validation is not part of degraded import.

**DC-050-3 — Decode only to degraded.** Decode into an inert owned representation inside the degraded type. Do not construct navigable arenas or a ready graph.

Reject malformed envelopes, unsupported versions or encodings, invalid wire tags, truncated fields, arithmetic overflow and resource-limit violations with errors. Broken graph references and inconsistent recorded counts are not malformed wire syntax and need not be rejected.

A successful round trip preserves the supported stored records and degraded classification. It does not establish G-shape validity, counts, governance, numerical consistency or budget bounds.

A missing or ready-state marker cannot be accepted as degraded-format permission to construct a ready graph.

**DC-050-4 — Non-panicking implementation boundary.** The canonical operations accept bytes and produce bytes or an owned degraded archive through fallible APIs. They use checked length arithmetic, bounded parsing, fallible reservation and nonrecursive physical enumeration. No graph-state-dependent assertion or unchecked indexing is permitted.

They do not invoke external serializers, deserializers, writers, tracing callbacks, arbitrary formatting, or user arithmetic.

Successful 2.0 encoding covers the package’s explicitly enumerated built-in coordinate/value representations, using package-owned field encoders. Other core realizations remain supported as graphs; unsupported degraded encoding returns `UnsupportedEncoding` rather than invoking arbitrary user code.

Decoded supported scalar records remain inert and cannot enable graph access. Opaque import of custom scalar encodings is future scope; the initial decoder reports unsupported encodings rather than claiming that such archives are produced by the 2.0 encoder.

Adding unrestricted custom-value codecs would require a separately stated total, non-panicking contract and implementation strategy. Ordinary `Serialize`/`Deserialize` bounds do not supply that contract.

The canonical degraded byte codec is available independently of the optional snapshot-Serde feature. Snapshot serialization and degraded persistence remain separate interfaces.

## Totality and resource limits

“Total” means that every finite, memory-safe retained state and every finite input byte sequence reaches a supported result or a defined error without a data-induced panic. It does not mean every encoding request succeeds, every malformed archive is accepted, or arbitrary memory size can be allocated.

Decoder limits come from explicit caller-supplied byte, record, nesting and allocation allowances; declared lengths are checked against both those remaining allowances and the remaining input before allocation or iteration.

Use recoverable allocation errors where supported. Process abort, allocator abort, foreign unwinding and memory-unsafe corruption are not converted into successful API returns.

No broad `catch_unwind` wrapper is a substitute for this design: it would still execute arbitrary code, can interact with panic hooks and payload destruction, and does not work as a general guarantee under aborting panics.

## Alternatives considered

- **Serialize a PEWEI:** loses state and requires coherent traversal; unsuitable.
- **Derive Serde for the live graph:** does not define a stable degraded schema, handle partial storage bookkeeping, or prevent user serializer panics.
- **Opaque memory dump:** padding, pointers, process-local ownership and representation instability make it unsuitable.
- **A new ready-state persistence/restoration API:** substantially broader scope and not required for degraded archival.
- **Arbitrary custom codecs in 2.0:** wider support, but a larger contract and verification burden; deferred.

## Consequences

This is new implementation and format work. Existing PEWEI serde support remains separate and unchanged in purpose.

The degraded type may internally own live retained storage or an imported inert archive. Both representations expose the same restricted 2.0 operations. Neither can be converted to ready in 2.0.

A future consuming restoration method must handle or refuse each representation. Preserving an archive does not commit to restoring every historical version.
