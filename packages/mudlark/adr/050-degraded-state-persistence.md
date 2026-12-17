# ADR-M-050: Degraded-State Persistence

**Status:** Implemented for 2.0 degraded archives

**Date:** 2026-12-06

**Spec:** §IDEA M-17.4 and §THEORY M-A.18 for degraded-state semantics

**Spec divergence:** Degraded ownership retains live graph storage or inert imported archive sections. Bounded byte encoding and decoding are implemented; no ready restoration exists.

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

A successful round trip preserves the supported stored records and degraded classification. The current whole-archive re-encoding test observes equal bytes, but byte identity is not a public canonical-representation promise. The round trip does not establish G-shape validity, counts, governance, numerical consistency or budget bounds.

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

A future consuming restoration method must handle or refuse each representation. It must also handle or refuse a raw zero pointer word in a position that normally requires a present slot; the archive preserves that word without inventing a link. It must also handle or refuse imported storage whose stored feature shape differs from the restoring build's contour tracking. Restoring an archive whose stored feature shape omits plateau storage into a contour-tracking build must rebuild contour state from the retained graph records or refuse; absent plateau storage is not an empty contour state. Preserving an archive does not commit to restoring every historical version.

## Wire representation selected for 2.0

The archive uses little-endian fixed-width integers and length-delimited sections. The format version governs the envelope and section framing; the stored-state schema identifies the section inventory and field table. A framing change takes a new version, while a newly retained field takes a new schema. Schema 1 is the field table published with the canonical methods. The 2.0 decoder reads only its own version and schema pair. The first later format-version or stored-state-schema change decides whether a later decoder accepts an earlier pair; no such compatibility is promised now. No intermediate archive omitting retained configuration, limits or diagnostics is published.

The fixed envelope starts with the eight bytes `MLDGRD\0\0`, a `u16` format version `1`, a `u16` stored-state schema `1`, and the mandatory degraded marker `0xd7`. It then carries one-byte cause, geometry, coordinate encoding and value encoding tags, a `u32` domain depth, one-byte feature and evidence shape tags, and a one-byte section count. Cause tags are requested `1` and interrupted `2`; geometry representation `1` is the fixed hierarchical representation. Feature shape `0` omits plateau storage and `1` includes it. The evidence shape is erased `1`, binary32 policy `2`, or binary64 policy `3`, determined by the value encoding. Value regime and sign domain are also derived from that encoding, with no separate fields. A section has a one-byte tag, a `u64` byte length and exactly that many payload bytes. Section tags are ordered, unique and drawn from the final inventory: G arena `1`, V arena `2`, G records `3`, V records `4`, graph metadata `5`, numerical evidence `6`, repair work `7`, plateau state `8`. The input ends at the last declared section; trailing bytes are malformed. The published field table includes the retained metadata.

| Scalar role | Tag | Width and meaning |
|---|---:|---|
| Coordinate or value `u8`, `u16`, `u32`, `u64`, `u128` | 1–5 | 1, 2, 4, 8, 16 bytes, respectively; exact, nonnegative |
| Coordinate or value `f32`, `f64` | 6–7 | 4 or 8 raw IEEE bit bytes; IEEE policy, nonnegative |
| Value `SignedF32`, `SignedF64` | 8–9 | 4 or 8 raw IEEE bit bytes; IEEE policy, signed |

The coordinate role accepts tags 1–7 only. An unknown coordinate or value encoding returns `UnsupportedEncoding`; another unknown closed tag is malformed. Marker, cause, geometry, feature shape, evidence shape, node kind and boolean fields are closed tags. Domain depth, recorded counts, generations, links, packed-child logical length, cached depth, scalar bits and governance byte are raw data and accept every bit pattern. Floating radii use 64-bit IEEE bits for both binary32 and binary64 value policies. Exact numerical evidence has shape tag 1 and no following field bytes; exact node radii have width zero, and plateau radii form an empty counted sequence. No declared-length sequence has zero-width elements. A present slot pointer is stored as its index plus one; zero means absent. Positions that cannot be absent use the same form, and a zero word in one of them remains raw data naming no slot. No handle is constructed while decoding.

Decoding into `DegradedGraph<C, V, N>` reads the envelope, then compares the stored coordinate and value encodings and domain depth with the requested types before checking the required-section inventory, validating any section or copying section bytes. A mismatch between supported encodings or depth returns `IncompatibleType`; an unsupported requested scalar type returns `UnsupportedEncoding`. Nesting, archive input-byte and allocation allowances checked at decode entry, and envelope, format-version and schema refusals precede this comparison. A malformed section under the wrong type therefore refuses as incompatible without being validated or retained. Neither refusal constructs a graph or scalar; stored depth remains raw data.

Each section encoder chooses its built-in scalar encoding once per role by type identity and refuses a custom carrier before reading any value of that carrier. Built-in scalar values are copied through a checked downcast; a failed downcast is an internal codec error. The absence of a user `Clone` call follows from those operations and the read-only encoder path, rather than a panicking `Clone` witness on a `Copy` type.

A record section starts with a `u64` count. Each record then has a `u64` byte length and exactly that many payload bytes. The eight-byte frame length admits a correspondence entry with many physical members; a two-byte length would refuse a supported entry once its members passed that width. Counts and lengths are raw data checked against resource allowances and remaining input. An unknown marker, section tag or other closed tag returns `MalformedTag`; a section count above eight returns `MalformedEnvelope`; a count within that limit but larger than the frames present returns `Truncated`, while an uncounted trailing frame or other structural framing returns `MalformedEnvelope`. An absent optional count with a nonzero value and a nonzero plateau radius count under erased evidence return `MalformedEnvelope`. The format's fixed depth counts the envelope, section and record layers. The decoder requires sections 1–7 and section 8 exactly when feature shape is 1.

The caller supplies four independent allowances: archive input or output bytes, physical sequence items, fixed format nesting and requested codec-owned allocation bytes. The limit value's four-argument constructor is infallible, accepts zeros and every other value, and has no default or preset. Zero refuses any operation needing that resource. Items include every counted record and element: physical slots, occupancy words, generations, free entries, queued records and correspondence members. Nesting describes envelope, section and record layers, not graph depth; an allowance below depth three refuses at the envelope. A declared count must fit its remaining item allowance and the remaining input at the record's minimum nonzero width before iteration or allocation. Encoding checks the same allowances before producing a section. The requested allocation allowance covers codec-owned output or imported buffers and temporary owned buffers, excluding caller input and retained graph storage; it does not bound allocator metadata or rounding. A decoder needs approximately its input length plus the fixed section inventory in requested allocation and no more items than input bytes divided by the smallest record width. The limit tuple may be copied as an immutable allowance; one archive encode or decode is one operation with one mutable running budget across the envelope and all sections. Encoding measures the sections before one bounded output reservation, then writes them into that output. Decoding validates borrowed section slices and charges allocation before retaining copies. A forward correspondence entry charges each member as an item within the same budget. A resource refusal names the exhausted allowance. When several allowances are insufficient, the first refused in operation order is reported: nesting, then input bytes and allocation at decode entry, then items within sections; encoding charges items while measuring, before writing output.

The encoded free-list sequence is authoritative retained data. Occupancy does not determine reusability: an unoccupied public-handle slot at exhausted generation can be retired and absent from the free list, with no separate retirement marker. Occupancy, generations and free-list order are recorded independently. Import neither derives a free list nor classifies a slot by combining those fields. Duplicate or out-of-range free entries remain inert data.

The G- and V-arena bookkeeping section form writes, in order, a `u8` retirement mode, a `u32` recorded live count, four `u64` lengths (physical slots, occupancy words, free entries, generations), then that many occupancy `u64` words, free `u32` entries in stored order and generation `u32` entries. Retirement mode `0` reuses wrapped slots and `1` retires exhausted slots; another value is a malformed tag. The four lengths are written together before any array. The physical node values occupy separate G- and V-record sections. Legacy runtime depth gates and reserve fields (`live_depth_evict`, `depth_buffer`, `headroom`, `soft_limit`) are not stable sections; no section form encodes them. Live creation depth and graph-owned admission diagnostics are recorded in section 5. Every retained field of the graph declaration has a recorded location or a DC-050-1 exclusion.

The G- and V-record sections each start with a `u64` physical-slot count, then one `u64` payload length and payload per slot. A G payload writes coordinate at its declared scalar width, `u32` depth, own and sum centers at value width, the sum radius at width zero for exact values or eight bytes for IEEE values, then parent, left, right and V-entry pointer words as four `u32` values. A V payload writes intensity center at value width, radius at that same radius width, `u32` parent, `u32` cached depth and `u8` kind. Kind `1` is an entry and then writes a `u32` G pointer and one-byte exposed and evictable flags. Kind `2` is structural and writes a one-byte evictable flag, a one-byte recorded logical child length, then three fixed positions, each with a center at value width, a radius at radius width and a `u32` V pointer. The unused tail is written. These forms enumerate slot arrays by physical length and do not infer a record from occupancy.

The numerical-evidence form writes the derived `u8` shape tag, equal to the envelope evidence shape. Exact shape `1` ends there. Float shape `2` or `3` continues with `u8` count-present, `u64` count value, `u8` domain flag, `u8` plateau-history flag, `u8` nonfinite-count-present, `u64` nonfinite count value and `u8` raw governance. An absent optional count has no value and uses zero in its fixed-width value position; decoding refuses a nonzero value there as malformed. An erased value shape has an empty plateau-radius sequence; decoding refuses a nonzero radius count. The remaining sections retain their independently recorded fields.

The repair-work section writes a `u64` violation-queue length followed by that many raw `u32` V pointer words in stored order. Its count charges the running physical-item allowance; the pointers are not resolved.

The plateau-state form writes five sequences in this order: plateau map, radius map, forward correspondence, back correspondence and pending work. Each starts with a `u64` entry count and has a `u64` payload length before each entry; a final `u8` dirty flag follows all five. An endpoint is `u8` tag `0` for above the maximum, or tag `1` followed by a coordinate value at its declared width. A plateau payload writes its map-key endpoint, its redundant value-key endpoint, a start coordinate, an end endpoint, `u32` depth and a sum at value width. A radius payload writes its key endpoint and raw `u64` radius bits. A forward payload writes its key endpoint, `u64` member count and that many raw `u32` G pointer words. A back payload writes a raw `u32` G pointer and its key endpoint; a pending-work payload has the same widths and order. Hash-container entries have no canonical byte order; their records are compared as multisets, while ordered-map records are compared as sequences. No key is looked up or re-sorted during encoding.

The graph metadata section writes, in order, a `u8` commit tag (ready `1`, interrupted `2`), required G-root and optional V-root raw `u32` pointer words, `u32` node count, `u32` terminal count, split-threshold bits at the value encoding's width, and `u32` live creation depth. It then writes four independent optional `u32` fields in this order: explicit hard ceiling, effective hard ceiling, policy input and operating target. Each optional field is a `u8` presence tag followed by a raw `u32` word; an absent field's word is accepted as recorded data. The next `u8` tags are limit source (explicit `0`, policy-derived `1`, none `2`) and target binding (hard relation `0`, policy `1`, both `2`, none `3`). Seven raw `u64` counters follow in this order: splits, evictions, restorations, split-budget refusals, restoration-budget refusals, maintenance suppressions and split-policy declines. A final `u8` saturation flag is `0` or `1`. The fixed payload width is 100 bytes plus the value width. Closed tags and framing are checked; no relation among roots, counts, limits, target, binding or counters is checked. Addressable capacity, the limit state's publication guard and the `Arc` reference count are checked runtime machinery rather than retained graph records under DC-050-1; they cannot certify imported bytes. The archive writes sections 1–7 and section 8 only for feature shape 1.

| Stored declaration | Location or exclusion |
|---|---|
| G and V arena `slots` | Physical positions in sections 3 and 4, including unoccupied slots. |
| Arena `occupied`, `free`, `count`, `generations`, `retire_exhausted` | Independent arrays and fields in sections 1 and 2. |
| Arena `slot_limit_for_test` | Test-only control, not retained graph data under DC-050-1. |
| G node `lo`, `depth`, `own`, `sum` center and radius, `parent`, `left`, `right`, `entry` | Physical G payload in section 3. |
| V node `intensity` center and radius, `parent`, `cached_depth`, `kind` | Physical V payload in section 4. Both kind forms keep their stored flags; structural children keep all three cached values, radii, identifiers and their logical length. |
| Graph `consistency_evidence` | Section 6, including raw governance and optional count fields. |
| Graph `violations` | Section 7 in stored order. |
| Graph `plateaus`, `plateau_radii`, `plateau_basis`, `pending_p_i4`, `plateaus_dirty` | Separate containers and trailing flag in section 8 when present. |
| Graph `commit_state`, `g_root`, `v_root`, `node_count`, `terminal_count`, `split_threshold`, `live_depth_create` | Raw fields in section 5. Pointer words are not resolved and scalar bits are not assessed. |
| Graph `committed_limits` | Section 5 stores the explicit and effective ceilings, policy input, soft target, source and binding independently. Capacity, publication guard and `Arc` bookkeeping are excluded as runtime machinery under DC-050-1. |
| Graph `mutation_diagnostics` | Section 5 stores all three structural and four admission counters plus the common saturation flag. |
| Degraded owner's `cause` | Envelope cause tag, retained independently of graph commit state. |
| `MutationScope` state (a borrow, not stored) and arena vector capacity | Excluded under DC-050-1; they are not retained records. |

A build without contour tracking still validates the known plateau-section syntax and retains its bytes inertly when the stored feature shape includes that section. A contour-tracking build likewise accepts known feature shape 0 as inert storage without inventing plateau records. Neither case constructs contour maps from imported records. The forward map's records are ordered by key; members within each record and the back map's hash entries are compared as sorted vectors of retained entries, preserving duplicates.

Degraded storage contains exactly one representation: live graph storage or validated imported sections. Its private constructors establish that condition; byte operations return an internal error if they encounter neither or both. The section encoder path contains no carrier or container clone, including derived clones of generic nodes, packed children, tracked values or maps; dispatch refuses unsupported carriers before any value read.

The canonical byte methods belong to Film as operations on degraded ownership. The explicit limit and package-owned error values belong to Prints. Re-encoding an imported archive preserves its supported records and degraded classification. A mismatch between an encoder's measured output and the bytes it writes is an internal codec error, not a malformed stored archive.
