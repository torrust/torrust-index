// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Bounded wire primitives for retained degraded storage.
//!
//! Physical sections and inert archive ownership share one bounded operation.
//! Decoding validates stored fields without constructing a navigable graph.

use std::any::{Any, TypeId};
use std::num::NonZeroUsize;

#[cfg(feature = "dynamic-contour-tracking")]
use crate::Endpoint;
use crate::arena::PhysicalArena;
use crate::config::{BindingSource, LimitSource};
use crate::degraded::{CodecStorageRef, DegradationCause, DegradedGraph};
use crate::gnode::GNode;
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::traits::Accumulator;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::traits::consistency::try_visit_physical_plateau_radii;
use crate::traits::consistency::{Tracked, physical_evidence, physical_radius_bits};
use crate::vnode::{VKind, VNode};
use crate::{GvGraph, SignedF32, SignedF64};

const MAGIC: [u8; 8] = *b"MLDGRD\0\0";
const FORMAT_VERSION: u16 = 1;
const STORED_SCHEMA: u16 = 1;
const DEGRADED_MARKER: u8 = 0xd7;
const FORMAT_DEPTH: u32 = 3;
const SECTION_LIMIT: u8 = 8;
const RECORD_FRAME_MIN_WIDTH: NonZeroUsize = NonZeroUsize::new(8).unwrap();
const OCCUPANCY_WORD_WIDTH: NonZeroUsize = NonZeroUsize::new(8).unwrap();
const FREE_ENTRY_WIDTH: NonZeroUsize = NonZeroUsize::new(4).unwrap();
const GENERATION_ENTRY_WIDTH: NonZeroUsize = NonZeroUsize::new(4).unwrap();
const REPAIR_POINTER_WIDTH: NonZeroUsize = NonZeroUsize::new(4).unwrap();
const PLATEAU_RECORD_MIN_WIDTH: NonZeroUsize = NonZeroUsize::new(8).unwrap();
const CORRESPONDENCE_MEMBER_WIDTH: NonZeroUsize = NonZeroUsize::new(4).unwrap();

/// Explicit allowances for one complete degraded archive operation.
///
/// `bytes` bounds the input or output archive, `records` bounds counted physical
/// items, `nesting` bounds the fixed wire layers, and `allocation` bounds
/// requested codec-owned output or decode allocation, including the
/// archive header charge and imported section inventory. Every tuple of values is valid; zero refuses
/// any operation that needs that resource. This format needs `nesting` of at
/// least three. For decoding, `bytes` must cover the input length, `allocation`
/// needs approximately the input length plus the fixed section inventory, and
/// no more than one counted item occurs per four input bytes. No preset is supplied.
#[derive(Clone, Copy, Debug)]
pub struct CodecLimits {
    bytes: usize,
    records: u64,
    nesting: u32,
    allocation: usize,
}

impl CodecLimits {
    /// Set independent byte, counted-item, format-nesting and allocation allowances.
    #[must_use]
    pub const fn new(bytes: usize, records: u64, nesting: u32, allocation: usize) -> Self {
        Self {
            bytes,
            records,
            nesting,
            allocation,
        }
    }
}

/// Mutable consumption for one complete archive encode or decode.
/// Caller allowances remain immutable; sections share this value.
struct RunningBudget {
    limits: CodecLimits,
    records: u64,
    bytes: usize,
    allocation: usize,
}

impl RunningBudget {
    const fn new(limits: CodecLimits) -> Self {
        Self {
            records: limits.records,
            bytes: limits.bytes,
            allocation: limits.allocation,
            limits,
        }
    }

    const fn check_depth(&self) -> Result<(), CodecError> {
        if self.limits.nesting < FORMAT_DEPTH {
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Nesting,
            })
        } else {
            Ok(())
        }
    }

    const fn charge_bytes(&mut self, length: usize) -> Result<(), CodecError> {
        if length > self.bytes {
            return Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes,
            });
        }
        if length > self.allocation {
            return Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation,
            });
        }
        self.bytes -= length;
        self.allocation -= length;
        Ok(())
    }

    const fn check_bytes(&self, length: usize) -> Result<(), CodecError> {
        if length > self.bytes {
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes,
            })
        } else if length > self.allocation {
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation,
            })
        } else {
            Ok(())
        }
    }

    const fn charge_records(&mut self, count: u64) -> Result<(), CodecError> {
        if count > self.records {
            return Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items,
            });
        }
        self.records -= count;
        Ok(())
    }

    const fn charge_allocation(&mut self, length: usize) -> Result<(), CodecError> {
        if length > self.allocation {
            return Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation,
            });
        }
        self.allocation -= length;
        Ok(())
    }
}

/// The caller allowance that refused an archive operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CodecAllowance {
    /// Input or output archive bytes.
    Bytes,
    /// Counted physical records and sequence items.
    Items,
    /// Fixed wire-format nesting layers.
    Nesting,
    /// Codec-owned requested allocation bytes.
    Allocation,
}

/// A package-owned archive failure, without formatting stored values.
///
/// Format and resource refusals preserve a borrowed degraded object. This
/// vocabulary does not certify the graph records behind a successful decode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CodecError {
    /// The requested scalar type has no built-in wire encoding.
    UnsupportedEncoding,
    /// The requested coordinate, value or domain depth differs from the archive.
    IncompatibleType,
    /// The format version is not read by this decoder.
    UnsupportedVersion,
    /// The stored-state schema is not read by this decoder.
    UnsupportedSchema,
    /// The envelope or its section inventory is malformed.
    MalformedEnvelope,
    /// A closed wire tag is outside its permitted values.
    MalformedTag,
    /// Input ended before a declared record or frame could be read.
    Truncated,
    /// A section payload is shorter than its declared length.
    SectionLength,
    /// Checked length arithmetic or platform conversion failed.
    LengthOverflow,
    /// The named caller allowance was exhausted.
    ResourceLimit {
        /// The first exhausted allowance in the operation order.
        allowance: CodecAllowance,
    },
    /// A fallible allocation request failed.
    AllocationFailure,
    /// The codec found an impossible internal state.
    Internal,
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::UnsupportedEncoding => "unsupported archive scalar encoding",
            Self::IncompatibleType => "archive type is incompatible with the requested graph",
            Self::UnsupportedVersion => "unsupported archive format version",
            Self::UnsupportedSchema => "unsupported archive stored-state schema",
            Self::MalformedEnvelope => "malformed archive envelope",
            Self::MalformedTag => "malformed archive tag",
            Self::Truncated => "truncated archive input",
            Self::SectionLength => "truncated archive section",
            Self::LengthOverflow => "archive length is not representable",
            Self::ResourceLimit {
                allowance: CodecAllowance::Bytes,
            } => "archive byte allowance exceeded",
            Self::ResourceLimit {
                allowance: CodecAllowance::Items,
            } => "archive item allowance exceeded",
            Self::ResourceLimit {
                allowance: CodecAllowance::Nesting,
            } => "archive nesting allowance exceeded",
            Self::ResourceLimit {
                allowance: CodecAllowance::Allocation,
            } => "archive allocation allowance exceeded",
            Self::AllocationFailure => "archive allocation failed",
            Self::Internal => "internal archive codec failure",
        })
    }
}

impl std::error::Error for CodecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScalarEncoding {
    U8,
    U16,
    U32,
    U64,
    U128,
    F32,
    F64,
    SignedF32,
    SignedF64,
}

impl ScalarEncoding {
    const fn tag(self) -> u8 {
        match self {
            Self::U8 => 1,
            Self::U16 => 2,
            Self::U32 => 3,
            Self::U64 => 4,
            Self::U128 => 5,
            Self::F32 => 6,
            Self::F64 => 7,
            Self::SignedF32 => 8,
            Self::SignedF64 => 9,
        }
    }

    const fn from_tag(tag: u8, coordinate: bool) -> Result<Self, CodecError> {
        let encoding = match tag {
            1 => Self::U8,
            2 => Self::U16,
            3 => Self::U32,
            4 => Self::U64,
            5 => Self::U128,
            6 => Self::F32,
            7 => Self::F64,
            8 if !coordinate => Self::SignedF32,
            9 if !coordinate => Self::SignedF64,
            _ => return Err(CodecError::UnsupportedEncoding),
        };
        Ok(encoding)
    }

    const fn width(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::U16 => 2,
            Self::U32 | Self::F32 | Self::SignedF32 => 4,
            Self::U64 | Self::F64 | Self::SignedF64 => 8,
            Self::U128 => 16,
        }
    }

    const fn evidence_shape(self) -> u8 {
        match self {
            Self::U8 | Self::U16 | Self::U32 | Self::U64 | Self::U128 => 1,
            Self::F32 | Self::SignedF32 => 2,
            Self::F64 | Self::SignedF64 => 3,
        }
    }
}

fn coordinate_encoding<T: 'static>() -> Result<ScalarEncoding, CodecError> {
    let id = TypeId::of::<T>();
    match id {
        x if x == TypeId::of::<u8>() => Ok(ScalarEncoding::U8),
        x if x == TypeId::of::<u16>() => Ok(ScalarEncoding::U16),
        x if x == TypeId::of::<u32>() => Ok(ScalarEncoding::U32),
        x if x == TypeId::of::<u64>() => Ok(ScalarEncoding::U64),
        x if x == TypeId::of::<u128>() => Ok(ScalarEncoding::U128),
        x if x == TypeId::of::<f32>() => Ok(ScalarEncoding::F32),
        x if x == TypeId::of::<f64>() => Ok(ScalarEncoding::F64),
        _ => Err(CodecError::UnsupportedEncoding),
    }
}

fn value_encoding<T: 'static>() -> Result<ScalarEncoding, CodecError> {
    coordinate_encoding::<T>().or_else(|_| {
        let id = TypeId::of::<T>();
        if id == TypeId::of::<SignedF32>() {
            Ok(ScalarEncoding::SignedF32)
        } else if id == TypeId::of::<SignedF64>() {
            Ok(ScalarEncoding::SignedF64)
        } else {
            Err(CodecError::UnsupportedEncoding)
        }
    })
}

fn checked_sequence(
    count: u64,
    minimum_width: NonZeroUsize,
    budget: &mut RunningBudget,
    remaining: usize,
) -> Result<usize, CodecError> {
    if count > budget.records {
        return Err(CodecError::ResourceLimit {
            allowance: CodecAllowance::Items,
        });
    }
    let count = usize::try_from(count).map_err(|_| CodecError::LengthOverflow)?;
    let minimum = count.checked_mul(minimum_width.get()).ok_or(CodecError::LengthOverflow)?;
    if minimum > remaining {
        return Err(CodecError::Truncated);
    }
    budget.charge_records(u64::try_from(count).map_err(|_| CodecError::LengthOverflow)?)?;
    Ok(minimum)
}

/// A record has an eight-byte payload length and that many bytes of stored fields.
#[cfg(test)]
fn validate_records(section: &[u8], budget: &mut RunningBudget) -> Result<(), CodecError> {
    validate_records_with(section, budget, |_| Ok(()))
}

fn validate_records_with(
    section: &[u8],
    budget: &mut RunningBudget,
    mut validate_payload: impl FnMut(&[u8]) -> Result<(), CodecError>,
) -> Result<(), CodecError> {
    let mut cursor = Cursor::new(section);
    let count = cursor.u64()?;
    checked_sequence(count, RECORD_FRAME_MIN_WIDTH, budget, cursor.remaining())?;
    for _ in 0..count {
        let length = usize::try_from(cursor.u64()?).map_err(|_| CodecError::LengthOverflow)?;
        validate_payload(cursor.take(length)?)?;
    }
    cursor.finish()
}

fn validate_g_records(
    section: &[u8],
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    budget: &mut RunningBudget,
) -> Result<(), CodecError> {
    validate_records_with(section, budget, |payload| {
        let mut cursor = Cursor::new(payload);
        cursor.take(coordinate.width())?;
        cursor.u32()?;
        cursor.take(value.width())?;
        cursor.take(value.width())?;
        cursor.take(radius_width(value))?;
        for _ in 0..4 {
            cursor.u32()?;
        }
        cursor.finish()
    })
}

fn validate_v_records(section: &[u8], value: ScalarEncoding, budget: &mut RunningBudget) -> Result<(), CodecError> {
    validate_records_with(section, budget, |payload| {
        let mut cursor = Cursor::new(payload);
        cursor.take(value.width())?;
        cursor.take(radius_width(value))?;
        cursor.u32()?;
        cursor.u32()?;
        match cursor.u8()? {
            1 => {
                cursor.u32()?;
                read_boolean(&mut cursor)?;
                read_boolean(&mut cursor)?;
            }
            2 => {
                read_boolean(&mut cursor)?;
                cursor.u8()?;
                for _ in 0..3 {
                    cursor.take(value.width())?;
                    cursor.take(radius_width(value))?;
                    cursor.u32()?;
                }
            }
            _ => return Err(CodecError::MalformedTag),
        }
        cursor.finish()
    })
}

struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Cursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], CodecError> {
        let end = self.offset.checked_add(length).ok_or(CodecError::LengthOverflow)?;
        let result = self.bytes.get(self.offset..end).ok_or(CodecError::Truncated)?;
        self.offset = end;
        Ok(result)
    }

    fn u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, CodecError> {
        let mut bytes = [0; 2];
        bytes.copy_from_slice(self.take(2)?);
        Ok(u16::from_le_bytes(bytes))
    }

    fn u32(&mut self) -> Result<u32, CodecError> {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(self.take(4)?);
        Ok(u32::from_le_bytes(bytes))
    }

    fn u64(&mut self) -> Result<u64, CodecError> {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8)?);
        Ok(u64::from_le_bytes(bytes))
    }

    const fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    const fn finish(&self) -> Result<(), CodecError> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(CodecError::MalformedEnvelope)
        }
    }
}

/// The outer frame is checked independently of the final physical field table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Envelope<'a> {
    cause: u8,
    geometry: u8,
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    depth: u32,
    features: u8,
    evidence: u8,
    sections: u8,
    payloads: [Option<&'a [u8]>; 8],
}

fn validate_envelope<'a>(bytes: &'a [u8], budget: &mut RunningBudget) -> Result<Envelope<'a>, CodecError> {
    budget.check_depth()?;
    budget.check_bytes(bytes.len())?;
    let mut cursor = Cursor::new(bytes);
    if cursor.take(MAGIC.len())? != MAGIC {
        return Err(CodecError::MalformedEnvelope);
    }
    if cursor.u16()? != FORMAT_VERSION {
        return Err(CodecError::UnsupportedVersion);
    }
    if cursor.u16()? != STORED_SCHEMA {
        return Err(CodecError::UnsupportedSchema);
    }
    if cursor.u8()? != DEGRADED_MARKER {
        return Err(CodecError::MalformedTag);
    }
    let cause = cursor.u8()?;
    if !matches!(cause, 1 | 2) {
        return Err(CodecError::MalformedTag);
    }
    let geometry = cursor.u8()?;
    if geometry != 1 {
        return Err(CodecError::MalformedTag);
    }
    let coordinate = ScalarEncoding::from_tag(cursor.u8()?, true)?;
    let value = ScalarEncoding::from_tag(cursor.u8()?, false)?;
    let depth = cursor.u32()?;
    let features = cursor.u8()?;
    if !matches!(features, 0 | 1) {
        return Err(CodecError::MalformedTag);
    }
    let evidence = cursor.u8()?;
    if evidence != value.evidence_shape() {
        return Err(CodecError::MalformedTag);
    }
    let sections = cursor.u8()?;
    if sections > SECTION_LIMIT {
        return Err(CodecError::MalformedEnvelope);
    }
    let mut prior = 0;
    let mut payloads = [None; 8];
    for _ in 0..sections {
        let tag = cursor.u8()?;
        if tag <= prior || tag > SECTION_LIMIT {
            return Err(CodecError::MalformedTag);
        }
        prior = tag;
        let length = usize::try_from(cursor.u64()?).map_err(|_| CodecError::LengthOverflow)?;
        let payload = cursor.take(length).map_err(|error| match error {
            CodecError::Truncated => CodecError::SectionLength,
            other => other,
        })?;
        let index = usize::from(tag.checked_sub(1).ok_or(CodecError::MalformedTag)?);
        *payloads.get_mut(index).ok_or(CodecError::MalformedTag)? = Some(payload);
    }
    cursor.finish()?;
    budget.charge_bytes(24 + usize::from(sections) * 9)?;
    Ok(Envelope {
        cause,
        geometry,
        coordinate,
        value,
        depth,
        features,
        evidence,
        sections,
        payloads,
    })
}

/// All output capacity is measured before reservation; writes cannot grow it.
struct BoundedOutput {
    bytes: Vec<u8>,
    expected: usize,
}

fn reserve_exact(bytes: &mut Vec<u8>, capacity: usize) -> Result<(), CodecError> {
    bytes.try_reserve_exact(capacity).map_err(|_| CodecError::AllocationFailure)
}

impl BoundedOutput {
    fn new(expected: usize, budget: &mut RunningBudget) -> Result<Self, CodecError> {
        if expected > isize::MAX as usize {
            return Err(CodecError::LengthOverflow);
        }
        budget.charge_bytes(expected)?;
        let mut bytes = Vec::new();
        reserve_exact(&mut bytes, expected)?;
        Ok(Self { bytes, expected })
    }

    /// The caller has already charged the entire archive and each item.
    fn precharged(expected: usize, budget: &RunningBudget) -> Result<Self, CodecError> {
        if expected > isize::MAX as usize {
            return Err(CodecError::LengthOverflow);
        }
        if budget.limits.bytes.checked_sub(budget.bytes) != Some(expected)
            || budget.limits.allocation.checked_sub(budget.allocation) != Some(expected)
        {
            return Err(CodecError::Internal);
        }
        let mut bytes = Vec::new();
        reserve_exact(&mut bytes, expected)?;
        Ok(Self { bytes, expected })
    }

    fn write(&mut self, field: &[u8]) -> Result<(), CodecError> {
        let end = self.bytes.len().checked_add(field.len()).ok_or(CodecError::LengthOverflow)?;
        if end > self.expected {
            return Err(CodecError::Internal);
        }
        self.bytes.extend_from_slice(field);
        Ok(())
    }

    fn finish(self) -> Result<Vec<u8>, CodecError> {
        if self.bytes.len() != self.expected {
            return Err(CodecError::Internal);
        }
        Ok(self.bytes)
    }
}

/// Encode arena bookkeeping without consulting occupancy to choose slots or
/// free entries. Slot values live in their own physical record section.
fn measure_arena_bookkeeping<T: Default>(view: &PhysicalArena<'_, T>, budget: &mut RunningBudget) -> Result<usize, CodecError> {
    budget.check_depth()?;
    let items = [view.occupied.len(), view.free.len(), view.generations.len()]
        .into_iter()
        .try_fold(0_u64, |sum, length| {
            sum.checked_add(u64::try_from(length).map_err(|_| CodecError::LengthOverflow)?)
                .ok_or(CodecError::LengthOverflow)
        })?;
    budget.charge_records(items)?;
    let width = [
        (view.occupied.len(), 8_usize),
        (view.free.len(), 4),
        (view.generations.len(), 4),
    ]
    .into_iter()
    .try_fold(1_usize + 4 + 8 * 4, |sum, (length, width)| {
        sum.checked_add(length.checked_mul(width).ok_or(CodecError::LengthOverflow)?)
            .ok_or(CodecError::LengthOverflow)
    })?;
    Ok(width)
}

fn write_arena_bookkeeping<T: Default>(view: &PhysicalArena<'_, T>, output: &mut BoundedOutput) -> Result<(), CodecError> {
    let lengths = [view.slots.len(), view.occupied.len(), view.free.len(), view.generations.len()];
    output.write(&[u8::from(view.retire_exhausted)])?;
    output.write(&view.count.to_le_bytes())?;
    for length in lengths {
        output.write(&u64::try_from(length).map_err(|_| CodecError::LengthOverflow)?.to_le_bytes())?;
    }
    for &word in view.occupied {
        output.write(&word.to_le_bytes())?;
    }
    for &slot in view.free {
        output.write(&slot.to_le_bytes())?;
    }
    for &generation in view.generations {
        output.write(&generation.to_le_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
fn encode_arena_bookkeeping<T: Default>(view: &PhysicalArena<'_, T>, limits: CodecLimits) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    let width = measure_arena_bookkeeping(view, &mut budget)?;
    let mut output = BoundedOutput::new(width, &mut budget)?;
    write_arena_bookkeeping(view, &mut output)?;
    output.finish()
}

/// A checked, borrowed reading of independent arena bookkeeping arrays.
#[cfg(test)]
struct ArenaBookkeeping<'a> {
    retire_exhausted: bool,
    count: u32,
    slot_len: u64,
    occupied: &'a [u8],
    free: &'a [u8],
    generations: &'a [u8],
}

fn parse_arena_bookkeeping<'a, R>(
    bytes: &'a [u8],
    budget: &mut RunningBudget,
    collect: impl FnOnce(bool, u32, u64, &'a [u8], &'a [u8], &'a [u8]) -> R,
) -> Result<R, CodecError> {
    budget.check_depth()?;
    budget.charge_bytes(bytes.len())?;
    let mut cursor = Cursor::new(bytes);
    let retire_exhausted = match cursor.u8()? {
        0 => false,
        1 => true,
        _ => return Err(CodecError::MalformedTag),
    };
    let count = cursor.u32()?;
    let slot_len = cursor.u64()?;
    let occupied_len = cursor.u64()?;
    let free_len = cursor.u64()?;
    let generation_len = cursor.u64()?;
    let occupied_bytes = checked_sequence(occupied_len, OCCUPANCY_WORD_WIDTH, budget, cursor.remaining())?;
    let occupied = cursor.take(occupied_bytes)?;
    let free_bytes = checked_sequence(free_len, FREE_ENTRY_WIDTH, budget, cursor.remaining())?;
    let free = cursor.take(free_bytes)?;
    let generation_bytes = checked_sequence(generation_len, GENERATION_ENTRY_WIDTH, budget, cursor.remaining())?;
    let generations = cursor.take(generation_bytes)?;
    cursor.finish()?;
    Ok(collect(retire_exhausted, count, slot_len, occupied, free, generations))
}

fn validate_arena_bookkeeping(bytes: &[u8], budget: &mut RunningBudget) -> Result<(), CodecError> {
    parse_arena_bookkeeping(bytes, budget, |_, _, _, _, _, _| ())
}

/// Inert, owned section bytes validated under the complete archive budget.
pub struct ValidatedSections {
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    depth: u32,
    g_arena: Vec<u8>,
    v_arena: Vec<u8>,
    g_records: Vec<u8>,
    v_records: Vec<u8>,
    metadata: Vec<u8>,
    evidence: Vec<u8>,
    repair: Vec<u8>,
    plateau: Option<Vec<u8>>,
}

#[cfg(test)]
impl std::fmt::Debug for ValidatedSections {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ValidatedSections")
            .field("coordinate", &self.coordinate)
            .field("value", &self.value)
            .field("depth", &self.depth)
            .field("g_arena_bytes", &self.g_arena.len())
            .field("v_arena_bytes", &self.v_arena.len())
            .field("g_record_bytes", &self.g_records.len())
            .field("v_record_bytes", &self.v_records.len())
            .field("metadata_bytes", &self.metadata.len())
            .field("evidence_bytes", &self.evidence.len())
            .field("repair_bytes", &self.repair.len())
            .field("plateau_bytes", &self.plateau.as_ref().map(Vec::len))
            .finish()
    }
}

/// Borrowed section payloads are validated before any archive bytes are copied.
#[derive(Clone, Copy)]
struct SectionBytes<'a> {
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    depth: u32,
    g_arena: &'a [u8],
    v_arena: &'a [u8],
    g_records: &'a [u8],
    v_records: &'a [u8],
    metadata: &'a [u8],
    evidence: &'a [u8],
    repair: &'a [u8],
    plateau: Option<&'a [u8]>,
}

fn copy_validated(bytes: &[u8]) -> Result<Vec<u8>, CodecError> {
    // The borrowed validator charged this retained allocation before copying.
    let mut owned = Vec::new();
    reserve_exact(&mut owned, bytes.len())?;
    owned.extend_from_slice(bytes);
    Ok(owned)
}

impl ValidatedSections {
    /// A typed owner cannot reinterpret an inert archive under different scalars or depth.
    pub(crate) fn ensure_type<C: crate::Coordinate, V: Accumulator, const N: u32>(&self) -> Result<(), CodecError> {
        let coordinate = coordinate_encoding::<C>()?;
        let value = value_encoding::<V>()?;
        if self.coordinate != coordinate || self.value != value || self.depth != N {
            return Err(CodecError::IncompatibleType);
        }
        Ok(())
    }

    fn borrowed(&self) -> SectionBytes<'_> {
        SectionBytes {
            coordinate: self.coordinate,
            value: self.value,
            depth: self.depth,
            g_arena: &self.g_arena,
            v_arena: &self.v_arena,
            g_records: &self.g_records,
            v_records: &self.v_records,
            metadata: &self.metadata,
            evidence: &self.evidence,
            repair: &self.repair,
            plateau: self.plateau.as_deref(),
        }
    }

    fn from_sections(sections: SectionBytes<'_>, budget: &mut RunningBudget) -> Result<Self, CodecError> {
        sections.validate(budget)?;
        Ok(Self {
            coordinate: sections.coordinate,
            value: sections.value,
            depth: sections.depth,
            g_arena: copy_validated(sections.g_arena)?,
            v_arena: copy_validated(sections.v_arena)?,
            g_records: copy_validated(sections.g_records)?,
            v_records: copy_validated(sections.v_records)?,
            metadata: copy_validated(sections.metadata)?,
            evidence: copy_validated(sections.evidence)?,
            repair: copy_validated(sections.repair)?,
            plateau: sections.plateau.map(copy_validated).transpose()?,
        })
    }
}

impl SectionBytes<'_> {
    fn validate(self, budget: &mut RunningBudget) -> Result<(), CodecError> {
        for bytes in [self.g_arena, self.v_arena] {
            // These independent records are checked without reconciling counts,
            // occupancy, generations or free-list membership.
            validate_arena_bookkeeping(bytes, budget)?;
        }
        budget.charge_bytes(self.g_records.len())?;
        validate_g_records(self.g_records, self.coordinate, self.value, budget)?;
        budget.charge_bytes(self.v_records.len())?;
        validate_v_records(self.v_records, self.value, budget)?;
        validate_metadata(self.metadata, self.value, budget)?;
        validate_numerical_evidence(self.evidence, self.value, budget)?;
        validate_repair_work(self.repair, budget)?;
        if let Some(bytes) = self.plateau {
            validate_plateau_state(bytes, self.coordinate, self.value, budget)?;
        }
        Ok(())
    }
}

/// Accept the complete physical inventory without deriving graph meaning.
fn decode_archive_with_type(
    bytes: &[u8],
    limits: CodecLimits,
    requested: impl FnOnce() -> Result<Option<(ScalarEncoding, ScalarEncoding, u32)>, CodecError>,
) -> Result<(DegradationCause, ValidatedSections), CodecError> {
    let mut budget = RunningBudget::new(limits);
    let envelope = validate_envelope(bytes, &mut budget)?;
    if let Some((coordinate, value, depth)) = requested()?
        && (envelope.coordinate != coordinate || envelope.value != value || envelope.depth != depth)
    {
        return Err(CodecError::IncompatibleType);
    }
    let [
        Some(g_arena),
        Some(v_arena),
        Some(g_records),
        Some(v_records),
        Some(metadata),
        Some(evidence),
        Some(repair),
        plateau,
    ] = envelope.payloads
    else {
        return Err(CodecError::MalformedEnvelope);
    };
    if plateau.is_some() != (envelope.features == 1) {
        return Err(CodecError::MalformedEnvelope);
    }
    let sections = ValidatedSections::from_sections(
        SectionBytes {
            coordinate: envelope.coordinate,
            value: envelope.value,
            depth: envelope.depth,
            g_arena,
            v_arena,
            g_records,
            v_records,
            metadata,
            evidence,
            repair,
            plateau,
        },
        &mut budget,
    )?;
    // The imported owner boxes its section inventory. Reserve its requested
    // allocation allowance before ownership allocates that inventory.
    budget.charge_allocation(std::mem::size_of::<ValidatedSections>())?;
    let cause = match envelope.cause {
        1 => DegradationCause::Requested,
        2 => DegradationCause::Interrupted,
        _ => return Err(CodecError::Internal),
    };
    Ok((cause, sections))
}

#[cfg(test)]
fn decode_archive(bytes: &[u8], limits: CodecLimits) -> Result<(DegradationCause, ValidatedSections), CodecError> {
    decode_archive_with_type(bytes, limits, || Ok(None))
}

pub fn decode_archive_typed<C: crate::Coordinate, V: Accumulator, const N: u32>(
    bytes: &[u8],
    limits: CodecLimits,
) -> Result<(DegradationCause, ValidatedSections), CodecError> {
    decode_archive_with_type(bytes, limits, || {
        let coordinate = coordinate_encoding::<C>()?;
        let value = value_encoding::<V>()?;
        Ok(Some((coordinate, value, N)))
    })
}

fn encode_archive_sections(
    sections: &ValidatedSections,
    cause: DegradationCause,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let raw = sections.borrowed();
    let count = if raw.plateau.is_some() { 8_usize } else { 7 };
    let header = 24 + count * 9;
    let payload_width = checked_width([
        raw.g_arena.len(),
        raw.v_arena.len(),
        raw.g_records.len(),
        raw.v_records.len(),
        raw.metadata.len(),
        raw.evidence.len(),
        raw.repair.len(),
        raw.plateau.map_or(0, <[u8]>::len),
    ])?;
    let total = header.checked_add(payload_width).ok_or(CodecError::LengthOverflow)?;
    let mut budget = RunningBudget::new(limits);
    budget.check_depth()?;
    budget.charge_bytes(header)?;
    let before_bytes = budget.bytes;
    let before_allocation = budget.allocation;
    raw.validate(&mut budget)?;
    if before_bytes.checked_sub(budget.bytes) != Some(payload_width)
        || before_allocation.checked_sub(budget.allocation) != Some(payload_width)
    {
        return Err(CodecError::Internal);
    }
    let mut output = BoundedOutput::precharged(total, &budget)?;
    write_envelope(
        &mut output,
        cause,
        raw.coordinate,
        raw.value,
        raw.depth,
        raw.plateau.is_some(),
    )?;
    for (tag, bytes) in [
        (1, raw.g_arena),
        (2, raw.v_arena),
        (3, raw.g_records),
        (4, raw.v_records),
        (5, raw.metadata),
        (6, raw.evidence),
        (7, raw.repair),
    ] {
        write_section_header(&mut output, tag, bytes.len())?;
        output.write(bytes)?;
    }
    if let Some(bytes) = raw.plateau {
        write_section_header(&mut output, 8, bytes.len())?;
        output.write(bytes)?;
    }
    output.finish()
}

fn write_envelope(
    output: &mut BoundedOutput,
    cause: DegradationCause,
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    depth: u32,
    has_plateau: bool,
) -> Result<(), CodecError> {
    output.write(&MAGIC)?;
    output.write(&FORMAT_VERSION.to_le_bytes())?;
    output.write(&STORED_SCHEMA.to_le_bytes())?;
    let cause_tag = match cause {
        DegradationCause::Requested => 1,
        DegradationCause::Interrupted => 2,
    };
    output.write(&[DEGRADED_MARKER, cause_tag, 1, coordinate.tag(), value.tag()])?;
    output.write(&depth.to_le_bytes())?;
    output.write(&[u8::from(has_plateau), value.evidence_shape(), if has_plateau { 8 } else { 7 }])
}

fn write_section_header(output: &mut BoundedOutput, tag: u8, width: usize) -> Result<(), CodecError> {
    output.write(&[tag])?;
    output.write(&u64::try_from(width).map_err(|_| CodecError::LengthOverflow)?.to_le_bytes())
}

fn encode_live_archive<C: crate::Coordinate, V: Accumulator, const N: u32>(
    graph: &GvGraph<C, V, N>,
    cause: DegradationCause,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    budget.check_depth()?;
    let gview = graph.gnodes.physical();
    let vview = graph.vnodes.physical();
    let ga = measure_arena_bookkeeping(&gview, &mut budget)?;
    let va = measure_arena_bookkeeping(&vview, &mut budget)?;
    let (gr, coordinate, gvalue, g_payload) = measure_g_records(&gview, &mut budget)?;
    let (vr, vvalue) = measure_v_records(&vview, &mut budget)?;
    if gvalue != vvalue {
        return Err(CodecError::Internal);
    }
    let metadata = metadata_width(gvalue);
    let (evidence, evidence_value) = measure_numerical_evidence::<V>(&graph.consistency_evidence, &budget)?;
    if evidence_value != gvalue {
        return Err(CodecError::Internal);
    }
    let repair = measure_repair_work(&graph.violations, &mut budget)?;
    #[cfg(feature = "dynamic-contour-tracking")]
    let (plateau, plateau_coordinate, plateau_value, radius_count) = measure_plateau_state(graph, &mut budget)?;
    #[cfg(feature = "dynamic-contour-tracking")]
    if coordinate != plateau_coordinate || gvalue != plateau_value {
        return Err(CodecError::Internal);
    }
    #[cfg(not(feature = "dynamic-contour-tracking"))]
    let plateau = 0;
    let has_plateau = cfg!(feature = "dynamic-contour-tracking");
    let header = 24 + if has_plateau { 8 * 9 } else { 7 * 9 };
    let total = checked_width([header, ga, va, gr, vr, metadata, evidence, repair, plateau])?;
    let mut output = BoundedOutput::new(total, &mut budget)?;
    write_envelope(&mut output, cause, coordinate, gvalue, N, has_plateau)?;
    write_section_header(&mut output, 1, ga)?;
    write_arena_bookkeeping(&gview, &mut output)?;
    write_section_header(&mut output, 2, va)?;
    write_arena_bookkeeping(&vview, &mut output)?;
    write_section_header(&mut output, 3, gr)?;
    write_g_records(&gview, coordinate, gvalue, g_payload, &mut output)?;
    write_section_header(&mut output, 4, vr)?;
    write_v_records(&vview, gvalue, &mut output)?;
    write_section_header(&mut output, 5, metadata)?;
    write_metadata(graph, gvalue, &mut output)?;
    write_section_header(&mut output, 6, evidence)?;
    write_numerical_evidence::<V>(&graph.consistency_evidence, gvalue, &mut output)?;
    write_section_header(&mut output, 7, repair)?;
    write_repair_work(&graph.violations, &mut output)?;
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        write_section_header(&mut output, 8, plateau)?;
        write_plateau_state(graph, coordinate, gvalue, radius_count, &mut output)?;
    }
    output.finish()
}

/// Round trips preserve the supported records and cause without promising
/// identical bytes.
pub fn encode_archive<C: crate::Coordinate, V: Accumulator, const N: u32>(
    degraded: &DegradedGraph<C, V, N>,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    match degraded.codec_storage()? {
        CodecStorageRef::Live(graph) => encode_live_archive(graph, degraded.cause(), limits),
        CodecStorageRef::Imported(sections) => encode_archive_sections(sections, degraded.cause(), limits),
    }
}

fn checked_width(parts: impl IntoIterator<Item = usize>) -> Result<usize, CodecError> {
    parts
        .into_iter()
        .try_fold(0_usize, |sum, width| sum.checked_add(width).ok_or(CodecError::LengthOverflow))
}

fn measure_records(count: usize, total_width: usize, budget: &mut RunningBudget) -> Result<usize, CodecError> {
    budget.check_depth()?;
    budget.charge_records(u64::try_from(count).map_err(|_| CodecError::LengthOverflow)?)?;
    Ok(total_width)
}

fn pointer_word(index: Option<usize>) -> Result<[u8; 4], CodecError> {
    let raw = match index {
        None => 0,
        Some(index) => u32::try_from(index)
            .map_err(|_| CodecError::LengthOverflow)?
            .checked_add(1)
            .ok_or(CodecError::LengthOverflow)?,
    };
    Ok(raw.to_le_bytes())
}

fn g_pointer_word(pointer: Option<GSlotPointer>) -> Result<[u8; 4], CodecError> {
    pointer_word(pointer.map(GSlotPointer::index))
}

fn v_pointer_word(pointer: Option<VSlotPointer>) -> Result<[u8; 4], CodecError> {
    pointer_word(pointer.map(VSlotPointer::index))
}

const fn radius_width(encoding: ScalarEncoding) -> usize {
    if encoding.evidence_shape() == 1 { 0 } else { 8 }
}

fn write_radius_parts<V: Accumulator>(
    radius: <<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Radius,
    encoding: ScalarEncoding,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    let radius = physical_radius_bits::<V>(radius);
    if radius_width(encoding) == 0 {
        if radius.is_some() {
            return Err(CodecError::Internal);
        }
    } else {
        output.write(&radius.ok_or(CodecError::Internal)?.to_le_bytes())?;
    }
    Ok(())
}

fn write_radius<V: Accumulator>(
    tracked: Tracked<V>,
    encoding: ScalarEncoding,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    write_radius_parts::<V>(tracked.parts().1, encoding, output)
}

/// Encode every physical G slot, including dead slots and their stored values.
fn measure_g_records<C: Copy + 'static + Default, V: Accumulator + 'static>(
    view: &PhysicalArena<'_, GNode<C, V>>,
    budget: &mut RunningBudget,
) -> Result<(usize, ScalarEncoding, ScalarEncoding, usize), CodecError> {
    let coordinate = coordinate_encoding::<C>()?;
    let value = value_encoding::<V>()?;
    let payload_width = checked_width([coordinate.width(), 4, value.width(), value.width(), radius_width(value), 16])?;
    let frame_width = checked_width([8, payload_width])?;
    let total_width = checked_width([
        8,
        view.slots.len().checked_mul(frame_width).ok_or(CodecError::LengthOverflow)?,
    ])?;
    measure_records(view.slots.len(), total_width, budget)?;
    Ok((total_width, coordinate, value, payload_width))
}

fn write_g_records<C: Copy + 'static + Default, V: Accumulator + 'static>(
    view: &PhysicalArena<'_, GNode<C, V>>,
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    payload_width: usize,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    output.write(
        &u64::try_from(view.slots.len())
            .map_err(|_| CodecError::LengthOverflow)?
            .to_le_bytes(),
    )?;
    for node in view.slots {
        output.write(
            &u64::try_from(payload_width)
                .map_err(|_| CodecError::LengthOverflow)?
                .to_le_bytes(),
        )?;
        encode_scalar(node.lo, coordinate, output)?;
        output.write(&node.depth.to_le_bytes())?;
        encode_scalar(node.own_value(), value, output)?;
        let sum = node.sum_pair();
        encode_scalar(sum.parts().0, value, output)?;
        write_radius(sum, value, output)?;
        output.write(&g_pointer_word(node.parent)?)?;
        output.write(&g_pointer_word(node.left)?)?;
        output.write(&g_pointer_word(node.right)?)?;
        output.write(&v_pointer_word(node.entry)?)?;
    }
    Ok(())
}

#[cfg(test)]
fn encode_g_records<C: Copy + 'static + Default, V: Accumulator + 'static>(
    view: &PhysicalArena<'_, GNode<C, V>>,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    let (width, coordinate, value, payload_width) = measure_g_records(view, &mut budget)?;
    let mut output = BoundedOutput::new(width, &mut budget)?;
    write_g_records(view, coordinate, value, payload_width, &mut output)?;
    output.finish()
}

fn v_record_width<V: Accumulator>(node: &VNode<V>, value: ScalarEncoding) -> Result<usize, CodecError> {
    let common = checked_width([value.width(), radius_width(value), 4, 4, 1])?;
    let variant = match &node.kind {
        VKind::Entry { .. } => 6,
        VKind::Structural { .. } => checked_width([
            2,
            3_usize
                .checked_mul(checked_width([value.width(), radius_width(value), 4])?)
                .ok_or(CodecError::LengthOverflow)?,
        ])?,
    };
    checked_width([common, variant])
}

/// Encode stored V variants without interpreting logical child length.
fn measure_v_records<V: Accumulator + 'static>(
    view: &PhysicalArena<'_, VNode<V>>,
    budget: &mut RunningBudget,
) -> Result<(usize, ScalarEncoding), CodecError> {
    let value = value_encoding::<V>()?;
    let total_width = view
        .slots
        .iter()
        .try_fold(8_usize, |sum, node| checked_width([sum, 8, v_record_width(node, value)?]))?;
    measure_records(view.slots.len(), total_width, budget)?;
    Ok((total_width, value))
}

fn write_v_records<V: Accumulator + 'static>(
    view: &PhysicalArena<'_, VNode<V>>,
    value: ScalarEncoding,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    output.write(
        &u64::try_from(view.slots.len())
            .map_err(|_| CodecError::LengthOverflow)?
            .to_le_bytes(),
    )?;
    for node in view.slots {
        let payload_width = v_record_width(node, value)?;
        output.write(
            &u64::try_from(payload_width)
                .map_err(|_| CodecError::LengthOverflow)?
                .to_le_bytes(),
        )?;
        let intensity = node.intensity_pair();
        encode_scalar(intensity.parts().0, value, output)?;
        write_radius(intensity, value, output)?;
        output.write(&v_pointer_word(node.parent)?)?;
        output.write(&node.cached_depth.load(std::sync::atomic::Ordering::Relaxed).to_le_bytes())?;
        match &node.kind {
            VKind::Entry {
                gnode,
                is_exposed,
                is_evictable,
            } => {
                output.write(&[1])?;
                output.write(&g_pointer_word(Some(*gnode))?)?;
                output.write(&[u8::from(*is_exposed), u8::from(*is_evictable)])?;
            }
            VKind::Structural { children, has_evictable } => {
                output.write(&[2, u8::from(*has_evictable), children.len])?;
                for index in 0..3 {
                    let (center, radius) = children.cached_parts(index);
                    encode_scalar(center, value, output)?;
                    write_radius_parts::<V>(radius, value, output)?;
                    output.write(&v_pointer_word(children.ids[index])?)?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
fn encode_v_records<V: Accumulator + 'static>(
    view: &PhysicalArena<'_, VNode<V>>,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    let (width, value) = measure_v_records(view, &mut budget)?;
    let mut output = BoundedOutput::new(width, &mut budget)?;
    write_v_records(view, value, &mut output)?;
    output.finish()
}

const fn metadata_width(value: ScalarEncoding) -> usize {
    100 + value.width()
}

fn write_optional_u32(output: &mut BoundedOutput, value: Option<u32>) -> Result<(), CodecError> {
    output.write(&[u8::from(value.is_some())])?;
    output.write(&value.unwrap_or(0).to_le_bytes())
}

fn read_optional_u32(cursor: &mut Cursor<'_>) -> Result<(), CodecError> {
    if cursor.u8()? > 1 {
        return Err(CodecError::MalformedTag);
    }
    cursor.u32()?;
    Ok(())
}

/// Section 5 stores physical values independently; no limit relation is checked.
fn validate_metadata(bytes: &[u8], value: ScalarEncoding, budget: &mut RunningBudget) -> Result<(), CodecError> {
    budget.charge_bytes(bytes.len())?;
    let mut cursor = Cursor::new(bytes);
    if !matches!(cursor.u8()?, 1 | 2) {
        return Err(CodecError::MalformedTag);
    }
    for _ in 0..4 {
        cursor.u32()?;
    }
    cursor.take(value.width())?;
    cursor.u32()?;
    for _ in 0..4 {
        read_optional_u32(&mut cursor)?;
    }
    if !matches!(cursor.u8()?, 0..=2) || !matches!(cursor.u8()?, 0..=3) {
        return Err(CodecError::MalformedTag);
    }
    for _ in 0..7 {
        cursor.u64()?;
    }
    if cursor.u8()? > 1 {
        return Err(CodecError::MalformedTag);
    }
    cursor.finish()
}

fn write_metadata<C: crate::Coordinate, V: Accumulator, const N: u32>(
    graph: &GvGraph<C, V, N>,
    value: ScalarEncoding,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    let commit = match graph.commit_state {
        crate::graph::CommitState::Ready => 1,
        crate::graph::CommitState::Interrupted => 2,
    };
    output.write(&[commit])?;
    output.write(&g_pointer_word(Some(graph.g_root))?)?;
    output.write(&v_pointer_word(graph.v_root)?)?;
    output.write(&graph.node_count.to_le_bytes())?;
    output.write(&graph.terminal_count.to_le_bytes())?;
    encode_scalar(graph.split_threshold, value, output)?;
    output.write(&graph.live_depth_create.to_le_bytes())?;
    let limits = &graph.committed_limits;
    write_optional_u32(output, limits.explicit().map(crate::config::NodeBudget::ceiling))?;
    write_optional_u32(output, limits.effective().map(crate::config::NodeBudget::ceiling))?;
    write_optional_u32(output, limits.policy().map(crate::config::PolicyLimit::value))?;
    write_optional_u32(output, limits.soft_target())?;
    let source = match limits.source() {
        LimitSource::Explicit => 0,
        LimitSource::DerivedFromPolicy => 1,
        LimitSource::None => 2,
    };
    let binding = match limits.binding() {
        BindingSource::HardRelation => 0,
        BindingSource::Policy => 1,
        BindingSource::Both => 2,
        BindingSource::None => 3,
    };
    output.write(&[source, binding])?;
    let diagnostics = &graph.mutation_diagnostics;
    for counter in [
        diagnostics.structural.splits,
        diagnostics.structural.evictions,
        diagnostics.structural.restorations,
        diagnostics.admission.split_budget_refusals,
        diagnostics.admission.restoration_budget_refusals,
        diagnostics.admission.maintenance_suppressions,
        diagnostics.admission.split_policy_declines,
    ] {
        output.write(&counter.to_le_bytes())?;
    }
    output.write(&[u8::from(diagnostics.admission.count_saturated)])
}

fn write_optional_u64(output: &mut BoundedOutput, value: Option<u64>) -> Result<(), CodecError> {
    output.write(&[u8::from(value.is_some())])?;
    output.write(&value.unwrap_or(0).to_le_bytes())
}

/// Encode actual policy evidence fields without cloning or assessing them.
fn measure_numerical_evidence<V: Accumulator + 'static>(
    evidence: &<<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Evidence,
    budget: &RunningBudget,
) -> Result<(usize, ScalarEncoding), CodecError> {
    let value = value_encoding::<V>()?;
    budget.check_depth()?;
    let fields = physical_evidence::<V>(evidence);
    let width = if fields.is_some() { 22 } else { 1 };
    Ok((width, value))
}

fn write_numerical_evidence<V: Accumulator + 'static>(
    evidence: &<<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Evidence,
    value: ScalarEncoding,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    let fields = physical_evidence::<V>(evidence);
    output.write(&[value.evidence_shape()])?;
    match (value.evidence_shape(), fields) {
        (1, None) => {}
        (2 | 3, Some(fields)) => {
            write_optional_u64(output, fields.count)?;
            output.write(&[u8::from(fields.domain_ok), u8::from(fields.plateau_history_ok)])?;
            write_optional_u64(output, fields.nonfinite_entries)?;
            output.write(&[fields.governance])?;
        }
        _ => return Err(CodecError::Internal),
    }
    Ok(())
}

#[cfg(test)]
fn encode_numerical_evidence<V: Accumulator + 'static>(
    evidence: &<<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Evidence,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    let (width, value) = measure_numerical_evidence::<V>(evidence, &budget)?;
    let mut output = BoundedOutput::new(width, &mut budget)?;
    write_numerical_evidence::<V>(evidence, value, &mut output)?;
    output.finish()
}

fn read_boolean(cursor: &mut Cursor<'_>) -> Result<bool, CodecError> {
    match cursor.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(CodecError::MalformedTag),
    }
}

/// Validate stored evidence syntax without interpreting numerical truth.
fn validate_numerical_evidence(bytes: &[u8], value: ScalarEncoding, budget: &mut RunningBudget) -> Result<(), CodecError> {
    budget.check_depth()?;
    budget.charge_bytes(bytes.len())?;
    let mut cursor = Cursor::new(bytes);
    if cursor.u8()? != value.evidence_shape() {
        return Err(CodecError::MalformedTag);
    }
    if value.evidence_shape() != 1 {
        let count_present = read_boolean(&mut cursor)?;
        let count = cursor.u64()?;
        if !count_present && count != 0 {
            return Err(CodecError::MalformedEnvelope);
        }
        read_boolean(&mut cursor)?;
        read_boolean(&mut cursor)?;
        let nonfinite_present = read_boolean(&mut cursor)?;
        let nonfinite = cursor.u64()?;
        if !nonfinite_present && nonfinite != 0 {
            return Err(CodecError::MalformedEnvelope);
        }
        cursor.u8()?;
    }
    cursor.finish()
}

/// A repair queue is stored by its physical order, without resolving entries.
fn measure_repair_work(queue: &[VSlotPointer], budget: &mut RunningBudget) -> Result<usize, CodecError> {
    budget.check_depth()?;
    let width = queue
        .len()
        .checked_mul(REPAIR_POINTER_WIDTH.get())
        .ok_or(CodecError::LengthOverflow)?;
    budget.charge_records(u64::try_from(queue.len()).map_err(|_| CodecError::LengthOverflow)?)?;
    checked_width([8, width])
}

fn write_repair_work(queue: &[VSlotPointer], output: &mut BoundedOutput) -> Result<(), CodecError> {
    output.write(
        &u64::try_from(queue.len())
            .map_err(|_| CodecError::LengthOverflow)?
            .to_le_bytes(),
    )?;
    for &pointer in queue {
        output.write(&v_pointer_word(Some(pointer))?)?;
    }
    Ok(())
}

#[cfg(test)]
fn encode_repair_work(queue: &[VSlotPointer], limits: CodecLimits) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    let width = measure_repair_work(queue, &mut budget)?;
    let mut output = BoundedOutput::new(width, &mut budget)?;
    write_repair_work(queue, &mut output)?;
    output.finish()
}

fn validate_repair_work(bytes: &[u8], budget: &mut RunningBudget) -> Result<(), CodecError> {
    budget.check_depth()?;
    budget.charge_bytes(bytes.len())?;
    let mut cursor = Cursor::new(bytes);
    let count = cursor.u64()?;
    let width = checked_sequence(count, REPAIR_POINTER_WIDTH, budget, cursor.remaining())?;
    cursor.take(width)?;
    cursor.finish()
}

#[cfg(feature = "dynamic-contour-tracking")]
const fn endpoint_width<C>(endpoint: &Endpoint<C>, coordinate: ScalarEncoding) -> usize {
    match endpoint {
        Endpoint::Value(_) => 1 + coordinate.width(),
        Endpoint::AboveMax => 1,
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
fn write_endpoint<C: Copy + 'static>(
    endpoint: Endpoint<C>,
    coordinate: ScalarEncoding,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    match endpoint {
        Endpoint::Value(value) => {
            output.write(&[1])?;
            encode_scalar(value, coordinate, output)
        }
        Endpoint::AboveMax => output.write(&[0]),
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
fn write_count(output: &mut BoundedOutput, count: usize) -> Result<(), CodecError> {
    output.write(&u64::try_from(count).map_err(|_| CodecError::LengthOverflow)?.to_le_bytes())
}

#[cfg(feature = "dynamic-contour-tracking")]
fn write_frame(output: &mut BoundedOutput, width: usize) -> Result<(), CodecError> {
    write_count(output, width)
}

#[cfg(feature = "dynamic-contour-tracking")]
struct SectionMeasure {
    width: usize,
    items: u64,
}

#[cfg(feature = "dynamic-contour-tracking")]
impl SectionMeasure {
    const fn new() -> Self {
        Self { width: 41, items: 0 }
    }

    fn record(&mut self, payload: usize) -> Result<(), CodecError> {
        self.width = checked_width([self.width, 8, payload])?;
        self.items = self.items.checked_add(1).ok_or(CodecError::LengthOverflow)?;
        Ok(())
    }

    fn members(&mut self, count: usize) -> Result<(), CodecError> {
        self.items = self
            .items
            .checked_add(u64::try_from(count).map_err(|_| CodecError::LengthOverflow)?)
            .ok_or(CodecError::LengthOverflow)?;
        Ok(())
    }
}

/// Write plateau maps and correspondence containers as independent sequences.
#[cfg(feature = "dynamic-contour-tracking")]
fn measure_plateau_state<C: crate::Coordinate + 'static, V: Accumulator + 'static, const N: u32>(
    graph: &GvGraph<C, V, N>,
    budget: &mut RunningBudget,
) -> Result<(usize, ScalarEncoding, ScalarEncoding, usize), CodecError> {
    let coordinate = coordinate_encoding::<C>()?;
    let value = value_encoding::<V>()?;
    budget.check_depth()?;
    let mut measure = SectionMeasure::new();
    for (key, plateau) in &graph.plateaus {
        measure.record(checked_width([
            endpoint_width(&key.0, coordinate),
            endpoint_width(&plateau.basis_edge.0, coordinate),
            coordinate.width(),
            endpoint_width(&plateau.end, coordinate),
            4,
            value.width(),
        ])?)?;
    }
    let mut radius_count = 0_usize;
    try_visit_physical_plateau_radii::<C, V, _, CodecError>(&graph.plateau_radii, |key, _| {
        measure.record(checked_width([endpoint_width(&key.0, coordinate), 8])?)?;
        radius_count = radius_count.checked_add(1).ok_or(CodecError::LengthOverflow)?;
        Ok(())
    })?;
    for (key, members) in graph.plateau_basis.iter() {
        let member_bytes = members.len().checked_mul(4).ok_or(CodecError::LengthOverflow)?;
        measure.record(checked_width([endpoint_width(&key.0, coordinate), 8, member_bytes])?)?;
        measure.members(members.len())?;
    }
    for key in graph.plateau_basis.back_map().values() {
        measure.record(checked_width([4, endpoint_width(&key.0, coordinate)])?)?;
    }
    for (_, key) in &graph.pending_p_i4 {
        measure.record(checked_width([4, endpoint_width(&key.0, coordinate)])?)?;
    }
    budget.charge_records(measure.items)?;
    Ok((measure.width, coordinate, value, radius_count))
}

#[cfg(feature = "dynamic-contour-tracking")]
fn write_plateau_state<C: crate::Coordinate + 'static, V: Accumulator + 'static, const N: u32>(
    graph: &GvGraph<C, V, N>,
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    radius_count: usize,
    output: &mut BoundedOutput,
) -> Result<(), CodecError> {
    write_count(output, graph.plateaus.len())?;
    for (key, plateau) in &graph.plateaus {
        write_frame(
            output,
            checked_width([
                endpoint_width(&key.0, coordinate),
                endpoint_width(&plateau.basis_edge.0, coordinate),
                coordinate.width(),
                endpoint_width(&plateau.end, coordinate),
                4,
                value.width(),
            ])?,
        )?;
        write_endpoint(key.0, coordinate, output)?;
        write_endpoint(plateau.basis_edge.0, coordinate, output)?;
        encode_scalar(plateau.start, coordinate, output)?;
        write_endpoint(plateau.end, coordinate, output)?;
        output.write(&plateau.depth.to_le_bytes())?;
        encode_scalar(plateau.sum, value, output)?;
    }
    write_count(output, radius_count)?;
    try_visit_physical_plateau_radii::<C, V, _, CodecError>(&graph.plateau_radii, |key, radius| {
        write_frame(output, checked_width([endpoint_width(&key.0, coordinate), 8])?)?;
        write_endpoint(key.0, coordinate, output)?;
        output.write(&radius.to_le_bytes())
    })?;
    write_count(output, graph.plateau_basis.plateau_count())?;
    for (key, members) in graph.plateau_basis.iter() {
        write_frame(
            output,
            checked_width([
                endpoint_width(&key.0, coordinate),
                8,
                members.len().checked_mul(4).ok_or(CodecError::LengthOverflow)?,
            ])?,
        )?;
        write_endpoint(key.0, coordinate, output)?;
        write_count(output, members.len())?;
        for &member in members {
            output.write(&g_pointer_word(Some(member))?)?;
        }
    }
    write_count(output, graph.plateau_basis.back_map().len())?;
    for (member, key) in graph.plateau_basis.back_map() {
        write_frame(output, checked_width([4, endpoint_width(&key.0, coordinate)])?)?;
        output.write(&g_pointer_word(Some(*member))?)?;
        write_endpoint(key.0, coordinate, output)?;
    }
    write_count(output, graph.pending_p_i4.len())?;
    for (member, key) in &graph.pending_p_i4 {
        write_frame(output, checked_width([4, endpoint_width(&key.0, coordinate)])?)?;
        output.write(&g_pointer_word(Some(*member))?)?;
        write_endpoint(key.0, coordinate, output)?;
    }
    output.write(&[u8::from(graph.plateaus_dirty)])?;
    Ok(())
}

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
fn encode_plateau_state<C: crate::Coordinate + 'static, V: Accumulator + 'static, const N: u32>(
    graph: &GvGraph<C, V, N>,
    limits: CodecLimits,
) -> Result<Vec<u8>, CodecError> {
    let mut budget = RunningBudget::new(limits);
    let (width, coordinate, value, radius_count) = measure_plateau_state(graph, &mut budget)?;
    let mut output = BoundedOutput::new(width, &mut budget)?;
    write_plateau_state(graph, coordinate, value, radius_count, &mut output)?;
    output.finish()
}

fn record_payload<'a>(cursor: &mut Cursor<'a>) -> Result<Cursor<'a>, CodecError> {
    let length = usize::try_from(cursor.u64()?).map_err(|_| CodecError::LengthOverflow)?;
    Ok(Cursor::new(cursor.take(length)?))
}

fn read_endpoint(cursor: &mut Cursor<'_>, coordinate: ScalarEncoding) -> Result<(), CodecError> {
    match cursor.u8()? {
        0 => Ok(()),
        1 => {
            cursor.take(coordinate.width())?;
            Ok(())
        }
        _ => Err(CodecError::MalformedTag),
    }
}

/// Check each independent contour container without comparing any coordinates.
fn validate_plateau_state(
    bytes: &[u8],
    coordinate: ScalarEncoding,
    value: ScalarEncoding,
    budget: &mut RunningBudget,
) -> Result<(), CodecError> {
    budget.check_depth()?;
    budget.charge_bytes(bytes.len())?;
    let mut cursor = Cursor::new(bytes);
    let plateaus = cursor.u64()?;
    checked_sequence(plateaus, PLATEAU_RECORD_MIN_WIDTH, budget, cursor.remaining())?;
    for _ in 0..plateaus {
        let mut record = record_payload(&mut cursor)?;
        read_endpoint(&mut record, coordinate)?;
        read_endpoint(&mut record, coordinate)?;
        record.take(coordinate.width())?;
        read_endpoint(&mut record, coordinate)?;
        record.take(4)?;
        record.take(value.width())?;
        record.finish()?;
    }
    let radii = cursor.u64()?;
    if value.evidence_shape() == 1 && radii != 0 {
        return Err(CodecError::MalformedEnvelope);
    }
    checked_sequence(radii, PLATEAU_RECORD_MIN_WIDTH, budget, cursor.remaining())?;
    for _ in 0..radii {
        let mut record = record_payload(&mut cursor)?;
        read_endpoint(&mut record, coordinate)?;
        record.take(8)?;
        record.finish()?;
    }
    let forwards = cursor.u64()?;
    checked_sequence(forwards, PLATEAU_RECORD_MIN_WIDTH, budget, cursor.remaining())?;
    for _ in 0..forwards {
        let mut record = record_payload(&mut cursor)?;
        read_endpoint(&mut record, coordinate)?;
        let members = record.u64()?;
        let bytes = checked_sequence(members, CORRESPONDENCE_MEMBER_WIDTH, budget, record.remaining())?;
        record.take(bytes)?;
        record.finish()?;
    }
    let backs = cursor.u64()?;
    checked_sequence(backs, PLATEAU_RECORD_MIN_WIDTH, budget, cursor.remaining())?;
    for _ in 0..backs {
        let mut record = record_payload(&mut cursor)?;
        record.take(4)?;
        read_endpoint(&mut record, coordinate)?;
        record.finish()?;
    }
    let pending = cursor.u64()?;
    checked_sequence(pending, PLATEAU_RECORD_MIN_WIDTH, budget, cursor.remaining())?;
    for _ in 0..pending {
        let mut record = record_payload(&mut cursor)?;
        record.take(4)?;
        read_endpoint(&mut record, coordinate)?;
        record.finish()?;
    }
    if !matches!(cursor.u8()?, 0 | 1) {
        return Err(CodecError::MalformedTag);
    }
    cursor.finish()
}

/// A failed cast means the selected built-in encoding disagrees with its monomorphic caller.
fn cast_copy<T: Copy + 'static, U: Copy + 'static>(value: U) -> Result<T, CodecError> {
    (&value as &dyn Any).downcast_ref::<T>().copied().ok_or(CodecError::Internal)
}

fn encode_scalar<T: Copy + 'static>(value: T, encoding: ScalarEncoding, output: &mut BoundedOutput) -> Result<(), CodecError> {
    macro_rules! encode_integer {
        ($ty:ty) => {{ output.write(&cast_copy::<$ty, _>(value)?.to_le_bytes()) }};
    }
    match encoding {
        ScalarEncoding::U8 => output.write(&[cast_copy::<u8, _>(value)?]),
        ScalarEncoding::U16 => encode_integer!(u16),
        ScalarEncoding::U32 => encode_integer!(u32),
        ScalarEncoding::U64 => encode_integer!(u64),
        ScalarEncoding::U128 => encode_integer!(u128),
        ScalarEncoding::F32 => output.write(&cast_copy::<f32, _>(value)?.to_bits().to_le_bytes()),
        ScalarEncoding::F64 => output.write(&cast_copy::<f64, _>(value)?.to_bits().to_le_bytes()),
        ScalarEncoding::SignedF32 => output.write(&cast_copy::<SignedF32, _>(value)?.0.to_bits().to_le_bytes()),
        ScalarEncoding::SignedF64 => output.write(&cast_copy::<SignedF64, _>(value)?.0.to_bits().to_le_bytes()),
    }
}

#[cfg(test)]
fn decode_scalar<T: Copy + 'static>(cursor: &mut Cursor<'_>, encoding: ScalarEncoding) -> Result<T, CodecError> {
    macro_rules! decode_integer {
        ($ty:ty, $width:expr) => {{
            let mut bytes = [0; $width];
            bytes.copy_from_slice(cursor.take($width)?);
            cast_copy::<T, _>(<$ty>::from_le_bytes(bytes))
        }};
    }
    match encoding {
        ScalarEncoding::U8 => cast_copy::<T, _>(cursor.u8()?),
        ScalarEncoding::U16 => decode_integer!(u16, 2),
        ScalarEncoding::U32 => decode_integer!(u32, 4),
        ScalarEncoding::U64 => decode_integer!(u64, 8),
        ScalarEncoding::U128 => decode_integer!(u128, 16),
        ScalarEncoding::F32 => cast_copy::<T, _>(f32::from_bits(cursor.u32()?)),
        ScalarEncoding::F64 => cast_copy::<T, _>(f64::from_bits(cursor.u64()?)),
        ScalarEncoding::SignedF32 => cast_copy::<T, _>(SignedF32(f32::from_bits(cursor.u32()?))),
        ScalarEncoding::SignedF64 => cast_copy::<T, _>(SignedF64(f64::from_bits(cursor.u64()?))),
    }
}

#[cfg(test)]
mod tests {
    //! - `built_in_scalars_keep_width_and_bits` covers every supported scalar and floating payloads.
    //! - `wire_refusals_are_typed` covers envelope, framing, length and allowance branches.
    //! - `sequence_bounds_precede_work` covers counts, overflow and zero-width stored shapes.
    //! - `record_frames_use_physical_lengths` covers independent record framing.
    //! - `custom_types_are_refused_at_dispatch` covers both scalar roles without callbacks.
    //! - `armed_custom_carrier_is_refused_before_user_operations` checks value callbacks and the coordinate role's typed dispatch refusal;
    //!   the derived `Clone` and sealed policy boundary are established by the encoder path and trait definitions.
    //! - `arena_bookkeeping_preserves_independent_arrays` covers retired slots and free-list order.
    //! - `corrupt_arena_lengths_remain_independent` covers disagreeing physical lengths and count.
    //! - `retired_g_and_reusable_v_slots_stay_distinct` covers both stored retirement modes.
    //! - `corrupt_links_remain_raw_physical_records` covers bad links, a cycle, an orphan and the repair queue.
    //! - `node_record_syntax_refuses_malformed_payloads` checks physical payload widths and closed variant tags.
    //! - `evidence_presence_requires_zero_absent_value` checks the canonical absent count positions.
    //! - `evidence_syntax_rejects_closed_tags_and_framing` checks the evidence shape and boolean fields.
    //! - `erased_plateau_has_no_radius_records` checks the erased radius sequence in every build.
    //! - `malformed_plateau_inputs_are_refused` covers contour framing, tags, counts and resource limits.
    //! - `section_encoders_refuse_small_allowances` covers each physical section writer.
    //! - `section_tags_are_ordered_and_closed` covers payload-bearing sections and tag refusals.
    //! - `scalar_decode_tags_cover_both_roles` covers every scalar decode arm and coordinate restriction.
    //! - `output_byte_allowance_is_independent` covers output bytes apart from allocation.
    //! - `record_count_precedes_element_reads` covers an allowance refusal before the first element.
    //! - `section_count_matches_frames` distinguishes a missing frame from an uncounted frame.
    //! - `precharged_output_requires_exact_accounting` refuses uncharged output capacity.
    //! - `reservation_failure_is_typed` checks fallible reservation without requesting system memory.
    //! - `sections_share_items_and_output_capacity` covers one budget and one reservation across sections.
    //! - `physical_node_records_keep_fixed_storage` covers G links and every V child-array position.
    //! - `live_entry_flags_remain_distinct` covers separately stored exposure and eviction bits.
    //! - `floating_node_bits_keep_special_values_and_tail` covers NaN, infinity, signed zero and radius bits.
    //! - `mixed_scalar_widths_validate_physical_sections` checks distinct coordinate and value widths.
    //! - `physical_float_evidence_fields_are_encoded` covers the raw evidence owner read.
    //! - `validated_sections_remain_inert_through_ownership` covers imported byte ownership.
    //! - `featureless_import_retains_contour_section` covers known feature-bearing bytes without contour support.
    //! - `populated_plateau_fixture_validates_in_every_build` checks independent populated contour containers.
    //! - `contour_build_retains_featureless_archive` keeps known absent contour storage inert.
    //! - `plateau_containers_keep_independent_records` covers map, correspondence and pending fields.
    //! - `float_plateau_radius_bits_are_stored` covers the raw radius-map entry.
    //! - `empty_custom_sections_are_refused_before_any_slot_read` covers dispatch on empty storage.
    //! - `invalid_child_lengths_and_entry_links_remain_raw` covers stored V variants without graph traversal.
    //! - `private_archive_round_trip_preserves_physical_records` covers the envelope, shared allowances and inert import.
    //! - `inconsistent_metadata_remains_raw` preserves unrelated recorded limits and diagnostics.
    //! - `metadata_closed_tags_and_bounds_are_checked` refuses malformed metadata syntax without deriving limits.
    //! - `archive_allowances_fit_exactly_for_live_and_imported_storage` checks both encoder routes at their bounds.
    //! - `interrupted_archive_keeps_its_cause` checks both cause tags through import and re-encoding.
    //! - `archive_inventory_rejects_missing_and_mismatched_sections` covers mandatory tags, duplicates and feature shape.
    //! - `private_archive_refuses_dual_storage` covers the impossible in-memory ownership pair.
    //! - `required_pointer_zero_remains_raw_in_archive` keeps an impossible link as inert data.
    //! - `repair_work_rejects_bad_framing_and_item_allowance` covers its independent sequence bound.
    //! - `private_archive_checks_mixed_float_widths` validates binary32 coordinates and binary64 evidence together.
    //! - `typed_archive_installation_checks_all_parameters` refuses incompatible scalar roles and domain depth.
    //! - `contour_subrecords_refuse_tags_lengths_and_member_overrun` covers each independent contour sequence.

    use super::*;
    use crate::arena::Arena;
    use crate::degraded::{CodecStorageRef, DegradationCause, DegradedGraph};
    use crate::graph::{CommitState, GvGraph};
    #[cfg(feature = "dynamic-contour-tracking")]
    use crate::plateau::BasisEdge;

    fn checked_graph<C: crate::traits::Coordinate, V: crate::traits::Accumulator, const N: u32>(
        threshold: V,
        depth: u32,
        hard: Option<u64>,
    ) -> GvGraph<C, V, N> {
        let explicit = hard.map(|requested| {
            crate::config::NodeBudget::explicit(requested, crate::config::AddressableCapacity::for_graph::<C, V>())
                .expect("fixture hard limit is addressable")
                .budget()
        });
        let checked = crate::config::CheckedConfig::new(
            crate::config::SplitThreshold::new(threshold).expect("fixture threshold is positive"),
            crate::config::CreationDepth::new(depth),
            explicit,
            None,
        )
        .expect("fixture configuration is valid");
        GvGraph::new_with_checked_limits(checked)
    }
    use crate::graph_owner::{GraphOwner, GraphOwnership};
    use crate::handle::VSlotPointer;
    use crate::vnode::PackedChildren;

    const LIMITS: CodecLimits = CodecLimits::new(1024, 100, FORMAT_DEPTH, 1024);

    fn metadata_fixture(value: ScalarEncoding) -> Vec<u8> {
        let mut bytes = vec![0; metadata_width(value)];
        bytes[0] = 1;
        bytes[41 + value.width()] = 2;
        bytes[42 + value.width()] = 3;
        bytes
    }

    fn encoded_metadata<C: crate::Coordinate, V: Accumulator, const N: u32>(graph: &GvGraph<C, V, N>) -> Vec<u8> {
        let value = value_encoding::<V>().expect("supported fixture value");
        let mut budget = RunningBudget::new(LIMITS);
        let mut output = BoundedOutput::new(metadata_width(value), &mut budget).expect("metadata fits fixture allowance");
        write_metadata(graph, value, &mut output).expect("metadata fields encode");
        output.finish().expect("metadata width matches")
    }

    thread_local! {
        static ARMED_CARRIER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    #[derive(Clone, Copy)]
    struct Bomb(u64);

    impl Default for Bomb {
        fn default() -> Self {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom default was invoked"));
            Self(0)
        }
    }

    impl PartialEq for Bomb {
        fn eq(&self, other: &Self) -> bool {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom equality was invoked"));
            self.0 == other.0
        }
    }

    impl PartialOrd for Bomb {
        fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom comparison was invoked"));
            self.0.partial_cmp(&other.0)
        }
    }

    impl std::fmt::Debug for Bomb {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom formatting was invoked"));
            formatter.debug_tuple("Bomb").field(&self.0).finish()
        }
    }

    impl Accumulator for Bomb {
        type Consistency = crate::Opaque;
        type Addition = crate::Unspecified;
        type Difference = crate::Unspecified;
        const DOMAIN: crate::ValueDomain = crate::ValueDomain::NonNegative;

        fn zero() -> Self {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom zero was invoked"));
            Self(0)
        }

        fn add(self, right: Self) -> Self {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom addition was invoked"));
            Self(self.0 + right.0)
        }

        fn checked_add(self, right: Self) -> Option<Self> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom checked addition was invoked"));
            self.0.checked_add(right.0).map(Self)
        }

        fn sub(self, right: Self) -> Self {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom subtraction was invoked"));
            Self(self.0 - right.0)
        }

        fn checked_sub(self, right: Self) -> Option<Self> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom checked subtraction was invoked"));
            self.0.checked_sub(right.0).map(Self)
        }
    }

    impl crate::Coordinate for Bomb {
        const BITS: u32 = u64::BITS;

        fn zero() -> Self {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom coordinate zero was invoked"));
            Self(0)
        }

        fn midpoint(lo: Self, depth: u32, n: u32) -> Option<Self> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom midpoint was invoked"));
            <u64 as crate::Coordinate>::midpoint(lo.0, depth, n).map(Self)
        }

        fn cell_end(lo: Self, depth: u32, n: u32) -> crate::Endpoint<Self> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom cell end was invoked"));
            match <u64 as crate::Coordinate>::cell_end(lo.0, depth, n) {
                crate::Endpoint::Value(value) => crate::Endpoint::Value(Self(value)),
                crate::Endpoint::AboveMax => crate::Endpoint::AboveMax,
            }
        }

        fn width(start: Self, end: crate::Endpoint<Self>) -> crate::Extent<Self> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom width was invoked"));
            let end = match end {
                crate::Endpoint::Value(value) => crate::Endpoint::Value(value.0),
                crate::Endpoint::AboveMax => crate::Endpoint::AboveMax,
            };
            match <u64 as crate::Coordinate>::width(start.0, end) {
                crate::Extent::Value(value) => crate::Extent::Value(Self(value)),
                crate::Extent::Full => crate::Extent::Full,
            }
        }

        fn next_value(self) -> crate::Endpoint<Self> {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom successor was invoked"));
            match <u64 as crate::Coordinate>::next_value(self.0) {
                crate::Endpoint::Value(value) => crate::Endpoint::Value(Self(value)),
                crate::Endpoint::AboveMax => crate::Endpoint::AboveMax,
            }
        }

        fn from_u64(value: u64) -> Self {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom coordinate conversion was invoked"));
            Self(value)
        }

        fn to_f64(self) -> f64 {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom coordinate projection was invoked"));
            <u64 as crate::Coordinate>::to_f64(self.0)
        }

        fn is_nan(self) -> bool {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom coordinate classification was invoked"));
            false
        }

        fn total_cmp(&self, other: &Self) -> std::cmp::Ordering {
            ARMED_CARRIER.with(|armed| assert!(!armed.get(), "custom coordinate comparison was invoked"));
            self.0.cmp(&other.0)
        }
    }

    fn armed_call<T>(call: impl FnOnce() -> T) -> std::thread::Result<T> {
        ARMED_CARRIER.with(|armed| armed.set(true));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(call));
        ARMED_CARRIER.with(|armed| armed.set(false));
        result
    }

    fn validate_envelope(bytes: &[u8], limits: CodecLimits) -> Result<Envelope<'_>, CodecError> {
        super::validate_envelope(bytes, &mut RunningBudget::new(limits))
    }

    fn validate_arena_bookkeeping(bytes: &[u8], limits: CodecLimits) -> Result<ArenaBookkeeping<'_>, CodecError> {
        parse_arena_bookkeeping(
            bytes,
            &mut RunningBudget::new(limits),
            |retire_exhausted, count, slot_len, occupied, free, generations| ArenaBookkeeping {
                retire_exhausted,
                count,
                slot_len,
                occupied,
                free,
                generations,
            },
        )
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    fn validate_plateau_state(
        bytes: &[u8],
        coordinate: ScalarEncoding,
        value: ScalarEncoding,
        limits: CodecLimits,
    ) -> Result<(), CodecError> {
        super::validate_plateau_state(bytes, coordinate, value, &mut RunningBudget::new(limits))
    }

    fn bounded_output(expected: usize, limits: CodecLimits) -> Result<BoundedOutput, CodecError> {
        BoundedOutput::new(expected, &mut RunningBudget::new(limits))
    }

    fn validate_owned_sections(sections: &ValidatedSections, limits: CodecLimits) -> Result<ValidatedSections, CodecError> {
        ValidatedSections::from_sections(sections.borrowed(), &mut RunningBudget::new(limits))
    }

    fn archive_item_count(sections: &ValidatedSections, limits: CodecLimits) -> u64 {
        let mut measured = RunningBudget::new(limits);
        super::validate_arena_bookkeeping(&sections.g_arena, &mut measured).unwrap();
        super::validate_arena_bookkeeping(&sections.v_arena, &mut measured).unwrap();
        measured.charge_bytes(sections.g_records.len()).unwrap();
        super::validate_g_records(&sections.g_records, sections.coordinate, sections.value, &mut measured).unwrap();
        measured.charge_bytes(sections.v_records.len()).unwrap();
        super::validate_v_records(&sections.v_records, sections.value, &mut measured).unwrap();
        super::validate_numerical_evidence(&sections.evidence, sections.value, &mut measured).unwrap();
        super::validate_repair_work(&sections.repair, &mut measured).unwrap();
        if let Some(plateau) = &sections.plateau {
            super::validate_plateau_state(plateau, sections.coordinate, sections.value, &mut measured).unwrap();
        }
        limits.records - measured.records
    }

    fn assert_corrupt_archive(graph: GvGraph<u64, u64, 8>, expected_g: &[u8], expected_v: &[u8], expected_repair: &[u8]) {
        let archive_limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let archive = encode_archive(&graph.degrade(), archive_limits).unwrap();
        let (cause, imported) = decode_archive(&archive, archive_limits).unwrap();
        assert_eq!(imported.g_records.as_slice(), expected_g, "archive changed corrupt G records");
        assert_eq!(imported.v_records.as_slice(), expected_v, "archive changed corrupt V records");
        assert_eq!(
            imported.repair.as_slice(),
            expected_repair,
            "archive changed corrupt repair work"
        );
        let retained = DegradedGraph::<u64, u64, 8>::from_validated_sections(imported, cause).unwrap();
        let archive_again = encode_archive(&retained, archive_limits).unwrap();
        let (again_cause, again) = decode_archive(&archive_again, archive_limits).unwrap();
        assert_eq!(again_cause, cause, "corrupt archive cause changed");
        assert_eq!(
            again.g_records.as_slice(),
            expected_g,
            "corrupt G records changed after import"
        );
        assert_eq!(
            again.v_records.as_slice(),
            expected_v,
            "corrupt V records changed after import"
        );
        assert_eq!(
            again.repair.as_slice(),
            expected_repair,
            "corrupt repair work changed after import"
        );
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    fn assert_distinct_plateau_map(cursor: &mut Cursor<'_>) {
        assert_eq!(cursor.u64().unwrap(), 1);
        let mut map_record = record_payload(cursor).unwrap();
        assert_eq!((map_record.u8().unwrap(), map_record.u64().unwrap()), (1, 0));
        assert_eq!(
            (map_record.u8().unwrap(), map_record.u64().unwrap()),
            (1, 99),
            "redundant plateau key was replaced by the map key"
        );
        assert_eq!(map_record.u64().unwrap(), 11, "plateau start changed");
        assert_eq!((map_record.u8().unwrap(), map_record.u64().unwrap()), (1, 256));
        assert_eq!(map_record.u32().unwrap(), 2, "plateau depth changed");
        assert_eq!(map_record.u64().unwrap(), 23, "plateau sum changed");
        assert_eq!(map_record.finish(), Ok(()));
        assert_eq!(cursor.u64().unwrap(), 0);
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    fn assert_pending_order(cursor: &mut Cursor<'_>) {
        assert_eq!(cursor.u64().unwrap(), 2, "pending count changed");
        let mut pending = record_payload(cursor).unwrap();
        assert_eq!(
            (pending.u32().unwrap(), pending.u8().unwrap()),
            (8, 0),
            "first pending entry changed"
        );
        assert_eq!(pending.finish(), Ok(()));
        let mut pending = record_payload(cursor).unwrap();
        assert_eq!(
            (pending.u32().unwrap(), pending.u8().unwrap(), pending.u64().unwrap()),
            (10, 1, 17),
            "pending order or second entry changed"
        );
        assert_eq!(pending.finish(), Ok(()));
        assert_eq!(cursor.u8().unwrap(), 1);
    }

    fn frame() -> Vec<u8> {
        let mut bytes = Vec::from(MAGIC);
        bytes.extend(FORMAT_VERSION.to_le_bytes());
        bytes.extend(STORED_SCHEMA.to_le_bytes());
        bytes.extend([DEGRADED_MARKER, 1, 1, 4, 6]);
        bytes.extend(8_u32.to_le_bytes());
        bytes.extend([0, 2, 0]);
        bytes
    }

    /// Hand-assembled from the ADR-M-050 plateau-state layout rather than
    /// captured writer output: one record in every contour container,
    /// deliberately inconsistent across containers, so a build retains it
    /// without interpreting it.
    fn populated_plateau_fixture() -> Vec<u8> {
        let endpoint = |value: u64| {
            let mut bytes = vec![1];
            bytes.extend(value.to_le_bytes());
            bytes
        };
        let mut plateau = endpoint(0);
        plateau.push(0);
        plateau.extend(1_u64.to_le_bytes());
        plateau.push(0);
        plateau.extend(0_u32.to_le_bytes());
        plateau.extend(2.0_f32.to_bits().to_le_bytes());
        let mut radius = endpoint(0);
        radius.extend(0.5_f64.to_bits().to_le_bytes());
        let mut forward = endpoint(0);
        forward.extend(1_u64.to_le_bytes());
        forward.extend(1_u32.to_le_bytes());
        let mut back = Vec::from(1_u32.to_le_bytes());
        back.extend(endpoint(0));
        let mut pending = Vec::from(2_u32.to_le_bytes());
        pending.extend(endpoint(0));
        let mut section = Vec::new();
        for record in [plateau, radius, forward, back, pending] {
            section.extend(1_u64.to_le_bytes());
            section.extend(u64::try_from(record.len()).unwrap().to_le_bytes());
            section.extend(record);
        }
        section.push(1);
        section
    }

    #[test]
    fn populated_plateau_fixture_validates_in_every_build() {
        let bytes = populated_plateau_fixture();
        assert_eq!(
            super::validate_plateau_state(
                &bytes,
                ScalarEncoding::U64,
                ScalarEncoding::F32,
                &mut RunningBudget::new(LIMITS)
            ),
            Ok(()),
            "populated independent contour records were refused"
        );
    }

    #[test]
    fn private_archive_round_trip_preserves_physical_records() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let degraded = graph.degrade();
        let bytes = encode_archive(&degraded, limits).unwrap();
        assert_eq!(bytes[13], 1, "requested cause tag changed");
        let (cause, sections) = decode_archive(&bytes, limits).unwrap();
        assert_eq!(cause, DegradationCause::Requested, "archive cause changed");
        assert_eq!(sections.coordinate, ScalarEncoding::U64);
        assert_eq!(sections.value, ScalarEncoding::U64);
        assert_eq!(sections.depth, 8);
        assert_eq!(sections.plateau.is_some(), cfg!(feature = "dynamic-contour-tracking"));
        let imported = DegradedGraph::<u64, u64, 8>::from_validated_sections(sections, cause).unwrap();
        let again = encode_archive(&imported, limits).unwrap();
        assert_eq!(again[13], 1, "requested cause tag changed after import");
        let (again_cause, again_sections) = decode_archive(&again, limits).unwrap();
        let original = imported.imported_sections().unwrap();
        assert_eq!(again_cause, cause, "imported cause changed");
        assert_eq!(again_sections.g_arena, original.g_arena, "G bookkeeping changed");
        assert_eq!(again_sections.v_arena, original.v_arena, "V bookkeeping changed");
        assert_eq!(again_sections.g_records, original.g_records, "G records changed");
        assert_eq!(again_sections.v_records, original.v_records, "V records changed");
        assert_eq!(again_sections.evidence, original.evidence, "evidence changed");
        assert_eq!(again_sections.repair, original.repair, "repair work changed");
        assert_eq!(again_sections.plateau, original.plateau, "contour records changed");
        let used_items = archive_item_count(original, limits);
        assert!(used_items > 1, "fixture did not span section item charges");
        assert_eq!(
            decode_archive(
                &bytes,
                CodecLimits::new(bytes.len(), used_items - 1, limits.nesting, limits.allocation)
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "archive item allowance restarted between sections"
        );
        assert_eq!(
            decode_archive(
                &bytes,
                CodecLimits::new(bytes.len() - 1, limits.records, limits.nesting, limits.allocation)
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            }),
            "archive byte allowance was bypassed"
        );
        assert_eq!(
            decode_archive(
                &bytes,
                CodecLimits::new(limits.bytes, limits.records, limits.nesting, bytes.len() - 1)
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation
            }),
            "archive allocation allowance was bypassed"
        );
    }

    #[test]
    fn inconsistent_metadata_remains_raw() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let archive = encode_archive(&graph.degrade(), limits).expect("live archive");
        let (cause, mut sections) = decode_archive(&archive, limits).expect("valid physical sections");
        let metadata = &mut sections.metadata;
        let width = ScalarEncoding::U64.width();
        metadata[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        metadata[13..17].copy_from_slice(&0_u32.to_le_bytes());
        metadata[21 + width] = 1;
        metadata[22 + width..26 + width].copy_from_slice(&0_u32.to_le_bytes());
        metadata[26 + width] = 0;
        metadata[27 + width..31 + width].copy_from_slice(&123_u32.to_le_bytes());
        metadata[31 + width] = 1;
        metadata[32 + width..36 + width].copy_from_slice(&u32::MAX.to_le_bytes());
        metadata[36 + width] = 1;
        metadata[37 + width..41 + width].copy_from_slice(&1_u32.to_le_bytes());
        metadata[41 + width] = 2;
        metadata[42 + width] = 0;
        for index in 0..7 {
            let start = 43 + width + index * 8;
            metadata[start..start + 8].copy_from_slice(&(u64::MAX - index as u64).to_le_bytes());
        }
        metadata[99 + width] = 1;
        let expected = metadata.clone();
        let source = encode_archive_sections(&sections, cause, limits).expect("fixture archive");
        let imported = DegradedGraph::<u64, u64, 8>::decode_bytes(&source, limits).expect("typed import");
        let bytes = imported.encode_bytes(limits).expect("inconsistent metadata is retained");
        let (_, round_trip) = decode_archive(&bytes, limits).expect("round trip is syntactically valid");
        assert_eq!(
            round_trip.metadata, expected,
            "limit relations or diagnostics were recomputed"
        );
    }

    #[test]
    fn metadata_closed_tags_and_bounds_are_checked() {
        let valid = metadata_fixture(ScalarEncoding::U64);
        assert_eq!(
            validate_metadata(&valid, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Ok(())
        );
        for (offset, invalid) in [(0, 0), (0, 3), (29, 2), (34, 2), (39, 2), (44, 2), (49, 3), (50, 4), (107, 2)] {
            let mut malformed = valid.clone();
            malformed[offset] = invalid;
            assert_eq!(
                validate_metadata(&malformed, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
                Err(CodecError::MalformedTag),
                "closed metadata tag at {offset} was accepted"
            );
        }
        let mut truncated = valid.clone();
        truncated.pop();
        assert_eq!(
            validate_metadata(&truncated, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::Truncated)
        );
        let mut trailing = valid.clone();
        trailing.push(0);
        assert_eq!(
            validate_metadata(&trailing, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedEnvelope)
        );
        let too_few = CodecLimits::new(valid.len() - 1, 100, FORMAT_DEPTH, valid.len());
        assert_eq!(
            validate_metadata(&valid, ScalarEncoding::U64, &mut RunningBudget::new(too_few)),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            })
        );
    }

    #[test]
    fn archive_allowances_fit_exactly_for_live_and_imported_storage() {
        let generous = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let live = graph.degrade();
        let archive = encode_archive(&live, generous).unwrap();
        let (cause, sections) = decode_archive(&archive, generous).unwrap();
        let items = archive_item_count(&sections, generous);
        assert!(items > 0, "fixture has no charged items");
        let bytes = archive.len();
        let exact = CodecLimits::new(bytes, items, FORMAT_DEPTH, bytes);
        let decode_allocation = bytes + std::mem::size_of::<ValidatedSections>();
        assert!(
            decode_archive(&archive, CodecLimits::new(bytes, items, FORMAT_DEPTH, decode_allocation)).is_ok(),
            "exact-fit archive decode was refused"
        );
        assert!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(&archive, CodecLimits::new(bytes, items, FORMAT_DEPTH, decode_allocation))
                .is_ok(),
            "public exact-fit decode was refused"
        );
        assert_eq!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(
                &archive,
                CodecLimits::new(bytes, items - 1, FORMAT_DEPTH, decode_allocation)
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "public decode accepted one fewer item than its records require"
        );
        assert_eq!(
            decode_archive(&archive, CodecLimits::new(bytes, items, FORMAT_DEPTH, decode_allocation - 1)).err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation
            }),
            "imported section owner allocation was not charged"
        );
        assert_eq!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(
                &archive,
                CodecLimits::new(bytes, items, FORMAT_DEPTH, decode_allocation - 1)
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation
            }),
            "public decode accepted one byte below its allocation boundary"
        );
        let imported = DegradedGraph::<u64, u64, 8>::from_validated_sections(sections, cause).unwrap();
        for (name, storage) in [("live", &live), ("imported", &imported)] {
            assert!(
                encode_archive(storage, exact).is_ok(),
                "{name} exact-fit archive encode was refused"
            );
            assert_eq!(
                encode_archive(storage, CodecLimits::new(bytes, items - 1, FORMAT_DEPTH, bytes)).err(),
                Some(CodecError::ResourceLimit {
                    allowance: CodecAllowance::Items
                }),
                "{name} archive item allowance was bypassed"
            );
            assert_eq!(
                encode_archive(storage, CodecLimits::new(bytes - 1, items, FORMAT_DEPTH, bytes)).err(),
                Some(CodecError::ResourceLimit {
                    allowance: CodecAllowance::Bytes
                }),
                "{name} archive byte allowance was bypassed"
            );
            assert_eq!(
                encode_archive(storage, CodecLimits::new(bytes, items, FORMAT_DEPTH, bytes - 1)).err(),
                Some(CodecError::ResourceLimit {
                    allowance: CodecAllowance::Allocation
                }),
                "{name} archive allocation allowance was bypassed"
            );
        }
    }

    #[test]
    fn interrupted_archive_keeps_its_cause() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let mut graph = checked_graph::<u64, u64, 8>(2, 3, None);
        graph.commit_state = CommitState::Interrupted;
        let archive = encode_archive(&graph.degrade(), limits).unwrap();
        assert_eq!(archive[13], 2, "interrupted cause tag changed");
        let (cause, sections) = decode_archive(&archive, limits).unwrap();
        assert_eq!(
            cause,
            DegradationCause::Interrupted,
            "interrupted cause was decoded as requested"
        );
        let imported = DegradedGraph::<u64, u64, 8>::from_validated_sections(sections, cause).unwrap();
        let again = encode_archive(&imported, limits).unwrap();
        assert_eq!(again[13], 2, "interrupted cause tag changed after import");
        assert_eq!(decode_archive(&again, limits).unwrap().0, DegradationCause::Interrupted);
    }

    #[test]
    fn archive_inventory_rejects_missing_and_mismatched_sections() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let bytes = encode_archive(&graph.degrade(), limits).unwrap();
        let mut missing = bytes.clone();
        let mut cursor = Cursor::new(&bytes);
        cursor.take(24).unwrap();
        let mut evidence_span = None;
        for _ in 0..bytes[23] {
            let begin = cursor.offset;
            let tag = cursor.u8().unwrap();
            let length = usize::try_from(cursor.u64().unwrap()).unwrap();
            cursor.take(length).unwrap();
            if tag == 6 {
                evidence_span = Some(begin..cursor.offset);
            }
        }
        let evidence_start = evidence_span.as_ref().unwrap().start;
        missing.drain(evidence_span.unwrap());
        missing[23] -= 1;
        assert_eq!(
            decode_archive(&missing, limits).err(),
            Some(CodecError::MalformedEnvelope),
            "missing mandatory evidence was accepted"
        );
        let mut duplicate_metadata = bytes.clone();
        duplicate_metadata[evidence_start] = 5;
        assert_eq!(
            decode_archive(&duplicate_metadata, limits).err(),
            Some(CodecError::MalformedTag),
            "archive accepted a duplicate metadata section"
        );
        let mut wrong_feature = bytes;
        wrong_feature[21] ^= 1;
        assert_eq!(
            decode_archive(&wrong_feature, limits).err(),
            Some(CodecError::MalformedEnvelope),
            "plateau presence disagreed with the feature shape"
        );
    }

    #[test]
    fn private_archive_refuses_dual_storage() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let mut degraded = graph.degrade();
        let archive = encode_archive(&degraded, limits).unwrap();
        let (_, imported) = decode_archive(&archive, limits).unwrap();
        degraded.pair_storage_for_test(imported);
        assert_eq!(
            encode_archive(&degraded, limits),
            Err(CodecError::Internal),
            "both storage representations were accepted"
        );
    }

    #[test]
    fn required_pointer_zero_remains_raw_in_archive() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let mut archive = encode_archive(&graph.degrade(), limits).unwrap();
        let mut cursor = Cursor::new(&archive);
        cursor.take(24).unwrap();
        let mut v_position = None;
        for _ in 0..archive[23] {
            let tag = cursor.u8().unwrap();
            let length = usize::try_from(cursor.u64().unwrap()).unwrap();
            let start = cursor.offset;
            cursor.take(length).unwrap();
            if tag == 4 {
                v_position = Some(start + 8 + 8 + 8 + 4 + 4 + 1);
            }
        }
        let position = v_position.unwrap();
        assert_eq!(archive[position - 1], 1, "fixture V record is not an entry");
        archive[position..position + 4].fill(0);
        let decoded = decode_archive(&archive, limits);
        assert!(decoded.is_ok(), "required zero pointer was refused");
        let (cause, imported) = decoded.unwrap();
        assert_eq!(&imported.v_records[33..37], &[0; 4], "required zero pointer was refused");
        let retained = DegradedGraph::<u64, u64, 8>::from_validated_sections(imported, cause).unwrap();
        let encoded = encode_archive(&retained, limits).unwrap();
        let (_, again) = decode_archive(&encoded, limits).unwrap();
        assert_eq!(&again.v_records[33..37], &[0; 4], "required zero pointer was repaired");
    }

    #[test]
    fn private_archive_checks_mixed_float_widths() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<f32, f64, 8>(2.0, 3, None);
        let archive = encode_archive(&graph.degrade(), limits).unwrap();
        let decoded = decode_archive(&archive, limits);
        assert!(decoded.is_ok(), "mixed-width archive was refused");
        let (_, imported) = decoded.unwrap();
        assert_eq!(imported.coordinate, ScalarEncoding::F32, "coordinate width changed");
        assert_eq!(imported.value, ScalarEncoding::F64, "value width changed");
        assert_eq!(imported.evidence.first(), Some(&3), "binary64 evidence shape changed");
        assert_eq!(imported.depth, 8);
    }

    #[test]
    fn typed_archive_installation_checks_all_parameters() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<f32, f64, 8>(2.0, 3, None);
        let archive = encode_archive(&graph.degrade(), limits).unwrap();
        let sections = || decode_archive(&archive, limits).unwrap().1;
        assert!(
            DegradedGraph::<f32, f64, 8>::from_validated_sections(sections(), DegradationCause::Requested).is_ok(),
            "matching typed archive was refused"
        );
        assert_eq!(
            DegradedGraph::<u64, f64, 8>::from_validated_sections(sections(), DegradationCause::Requested).err(),
            Some(CodecError::IncompatibleType),
            "coordinate type mismatch was accepted"
        );
        assert_eq!(
            DegradedGraph::<f32, u64, 8>::from_validated_sections(sections(), DegradationCause::Requested).err(),
            Some(CodecError::IncompatibleType),
            "value type mismatch was accepted"
        );
        assert_eq!(
            DegradedGraph::<f32, f64, 9>::from_validated_sections(sections(), DegradationCause::Requested).err(),
            Some(CodecError::IncompatibleType),
            "domain depth mismatch was accepted"
        );
        assert_eq!(
            DegradedGraph::<Bomb, u64, 8>::from_validated_sections(sections(), DegradationCause::Requested).err(),
            Some(CodecError::UnsupportedEncoding),
            "unsupported coordinate was masked by a value mismatch"
        );
        assert_eq!(
            DegradedGraph::<u64, Bomb, 8>::from_validated_sections(sections(), DegradationCause::Requested).err(),
            Some(CodecError::UnsupportedEncoding),
            "unsupported value was masked by a coordinate mismatch"
        );
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    #[test]
    fn contour_build_retains_featureless_archive() {
        let limits = CodecLimits::new(1 << 20, 1_000, FORMAT_DEPTH, 1 << 20);
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let mut archive = encode_archive(&graph.degrade(), limits).unwrap();
        let mut cursor = Cursor::new(&archive);
        cursor.take(24).unwrap();
        let mut plateau_start = None;
        for _ in 0..archive[23] {
            let start = cursor.offset;
            let tag = cursor.u8().unwrap();
            let length = usize::try_from(cursor.u64().unwrap()).unwrap();
            cursor.take(length).unwrap();
            if tag == 8 {
                plateau_start = Some(start);
            }
        }
        archive.truncate(plateau_start.unwrap());
        archive[21] = 0;
        archive[23] = 7;
        let decoded = decode_archive(&archive, limits);
        assert!(decoded.is_ok(), "contour build refused known featureless archive");
        let (cause, sections) = decoded.unwrap();
        assert!(sections.plateau.is_none(), "absent contour storage was invented");
        let imported = DegradedGraph::<u64, u64, 8>::from_validated_sections(sections, cause).unwrap();
        let reencoded = imported.encode_bytes(limits).unwrap();
        assert_eq!(
            (reencoded[21], reencoded[23]),
            (0, 7),
            "featureless shape changed on re-encode"
        );
        assert!(
            DegradedGraph::<u64, u64, 8>::decode_bytes(&reencoded, limits).is_ok(),
            "retained featureless archive became invalid"
        );
    }

    fn round_trip<T: Copy + 'static>(value: T, kind: ScalarEncoding, expected: &[u8]) {
        let mut output = bounded_output(kind.width(), LIMITS).unwrap();
        encode_scalar(value, kind, &mut output).unwrap();
        let bytes = output.finish().unwrap();
        assert_eq!(bytes, expected, "scalar encoding changed");
        let decoded: T = decode_scalar(&mut Cursor::new(&bytes), kind).unwrap();
        let mut again = bounded_output(kind.width(), LIMITS).unwrap();
        encode_scalar(decoded, kind, &mut again).unwrap();
        assert_eq!(again.finish().unwrap(), expected, "scalar bits changed");
    }

    #[test]
    fn built_in_scalars_keep_width_and_bits() {
        assert_eq!(coordinate_encoding::<u8>().unwrap().tag(), 1);
        assert_eq!(coordinate_encoding::<u16>().unwrap().tag(), 2);
        assert_eq!(coordinate_encoding::<u32>().unwrap().tag(), 3);
        assert_eq!(coordinate_encoding::<u64>().unwrap().tag(), 4);
        assert_eq!(coordinate_encoding::<u128>().unwrap().tag(), 5);
        assert_eq!(coordinate_encoding::<f32>().unwrap().tag(), 6);
        assert_eq!(coordinate_encoding::<f64>().unwrap().tag(), 7);
        assert_eq!(value_encoding::<u8>().unwrap().tag(), 1);
        assert_eq!(value_encoding::<u16>().unwrap().tag(), 2);
        assert_eq!(value_encoding::<u32>().unwrap().tag(), 3);
        assert_eq!(value_encoding::<u64>().unwrap().tag(), 4);
        assert_eq!(value_encoding::<u128>().unwrap().tag(), 5);
        assert_eq!(value_encoding::<f32>().unwrap().tag(), 6);
        assert_eq!(value_encoding::<f64>().unwrap().tag(), 7);
        assert_eq!(value_encoding::<SignedF32>().unwrap().tag(), 8);
        assert_eq!(value_encoding::<SignedF64>().unwrap().tag(), 9);
        round_trip(0xa5_u8, ScalarEncoding::U8, &[0xa5]);
        round_trip(0x1234_u16, ScalarEncoding::U16, &[0x34, 0x12]);
        round_trip(0x1234_5678_u32, ScalarEncoding::U32, &0x1234_5678_u32.to_le_bytes());
        round_trip(
            0x1234_5678_9abc_def0_u64,
            ScalarEncoding::U64,
            &0x1234_5678_9abc_def0_u64.to_le_bytes(),
        );
        round_trip(u128::MAX, ScalarEncoding::U128, &u128::MAX.to_le_bytes());
        let signed_zero_f32 = f32::from_bits(0x8000_0000);
        let payload_f32 = f32::from_bits(0x7fc0_1234);
        round_trip(signed_zero_f32, ScalarEncoding::F32, &0x8000_0000_u32.to_le_bytes());
        round_trip(payload_f32, ScalarEncoding::F32, &0x7fc0_1234_u32.to_le_bytes());
        round_trip(
            f32::from_bits(0x7f80_0001),
            ScalarEncoding::F32,
            &0x7f80_0001_u32.to_le_bytes(),
        );
        let signed_zero_f64 = f64::from_bits(0x8000_0000_0000_0000);
        let payload_f64 = f64::from_bits(0x7ff8_0000_0000_1234);
        round_trip(signed_zero_f64, ScalarEncoding::F64, &0x8000_0000_0000_0000_u64.to_le_bytes());
        round_trip(payload_f64, ScalarEncoding::F64, &0x7ff8_0000_0000_1234_u64.to_le_bytes());
        round_trip(
            SignedF32(payload_f32),
            ScalarEncoding::SignedF32,
            &0x7fc0_1234_u32.to_le_bytes(),
        );
        round_trip(
            SignedF64(payload_f64),
            ScalarEncoding::SignedF64,
            &0x7ff8_0000_0000_1234_u64.to_le_bytes(),
        );
    }

    #[test]
    fn wire_refusals_are_typed() {
        let valid = frame();
        let envelope = validate_envelope(&valid, LIMITS).unwrap();
        assert_eq!(envelope.cause, 1);
        assert_eq!(envelope.geometry, 1);
        assert_eq!(envelope.coordinate, ScalarEncoding::U64);
        assert_eq!(envelope.value, ScalarEncoding::F32);
        assert_eq!(envelope.depth, 8);
        assert_eq!(envelope.features, 0);
        assert_eq!(envelope.evidence, 2);
        assert_eq!(envelope.sections, 0);
        let cases: &[(usize, u8, CodecError)] = &[
            (0, 0, CodecError::MalformedEnvelope),
            (8, 2, CodecError::UnsupportedVersion),
            (10, 2, CodecError::UnsupportedSchema),
            (12, 0, CodecError::MalformedTag),
            (13, 9, CodecError::MalformedTag),
            (14, 9, CodecError::MalformedTag),
            (15, 99, CodecError::UnsupportedEncoding),
            (16, 99, CodecError::UnsupportedEncoding),
            (21, 9, CodecError::MalformedTag),
            (22, 9, CodecError::MalformedTag),
            (23, 9, CodecError::MalformedEnvelope),
        ];
        for &(offset, byte, error) in cases {
            let mut modified = valid.clone();
            modified[offset] = byte;
            assert_eq!(validate_envelope(&modified, LIMITS), Err(error), "wrong refusal at {offset}");
        }
        assert_eq!(validate_envelope(&valid[..23], LIMITS), Err(CodecError::Truncated));
        let mut trailing = valid.clone();
        trailing.push(0);
        assert_eq!(validate_envelope(&trailing, LIMITS), Err(CodecError::MalformedEnvelope));
        let mut short_section = valid.clone();
        short_section[23] = 1;
        short_section.extend([1]);
        short_section.extend(2_u64.to_le_bytes());
        short_section.push(1);
        assert_eq!(validate_envelope(&short_section, LIMITS), Err(CodecError::SectionLength));
        assert_eq!(
            validate_envelope(&valid, CodecLimits::new(valid.len() - 1, 100, FORMAT_DEPTH, 1024)),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            }),
            "byte allowance was bypassed"
        );
        assert_eq!(
            validate_envelope(&valid, CodecLimits::new(1024, 100, FORMAT_DEPTH - 1, 1024)),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Nesting
            }),
            "nesting allowance was bypassed"
        );
        assert_eq!(
            validate_envelope(&valid, CodecLimits::new(1024, 100, FORMAT_DEPTH, valid.len() - 1)),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation
            }),
            "allocation allowance was bypassed"
        );
        assert_eq!(
            bounded_output(9, CodecLimits::new(9, 0, FORMAT_DEPTH, 8)).err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Allocation
            })
        );
        assert_eq!(
            bounded_output(usize::MAX, CodecLimits::new(usize::MAX, 0, FORMAT_DEPTH, usize::MAX)).err(),
            Some(CodecError::LengthOverflow)
        );
        let mut output = bounded_output(1, LIMITS).unwrap();
        assert_eq!(output.write(&[1, 2]), Err(CodecError::Internal));
        assert_eq!(output.finish(), Err(CodecError::Internal));
    }

    #[test]
    fn section_count_matches_frames() {
        let mut frame = frame();
        frame[23] = 1;
        assert_eq!(
            validate_envelope(&frame, LIMITS),
            Err(CodecError::Truncated),
            "section count larger than frames was not truncated"
        );
        frame.extend([1]);
        frame.extend(0_u64.to_le_bytes());
        let parsed = validate_envelope(&frame, LIMITS).unwrap();
        assert_eq!(parsed.payloads[0], Some(&[][..]), "section payload table changed");
        frame[23] = 0;
        assert_eq!(
            validate_envelope(&frame, LIMITS),
            Err(CodecError::MalformedEnvelope),
            "section count smaller than frames was accepted"
        );
    }

    #[test]
    fn precharged_output_requires_exact_accounting() {
        let mut budget = RunningBudget::new(CodecLimits::new(10, 0, FORMAT_DEPTH, 10));
        budget.charge_bytes(5).unwrap();
        assert!(BoundedOutput::precharged(5, &budget).is_ok(), "charged output was refused");
        assert_eq!(
            BoundedOutput::precharged(6, &budget).err(),
            Some(CodecError::Internal),
            "uncharged output capacity was accepted"
        );
        budget.allocation += 1;
        assert_eq!(
            BoundedOutput::precharged(5, &budget).err(),
            Some(CodecError::Internal),
            "uncharged allocation capacity was accepted"
        );
    }

    #[test]
    fn reservation_failure_is_typed() {
        let mut bytes = Vec::new();
        assert_eq!(
            reserve_exact(&mut bytes, usize::MAX),
            Err(CodecError::AllocationFailure),
            "capacity overflow was not mapped to allocation failure"
        );
        assert!(bytes.is_empty(), "failed reservation changed the buffer");
    }

    #[test]
    fn sequence_bounds_precede_work() {
        let mut budget = RunningBudget::new(CodecLimits::new(1024, 1, FORMAT_DEPTH, 1024));
        assert_eq!(
            checked_sequence(2, NonZeroUsize::new(1).unwrap(), &mut budget, 2),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "record allowance was bypassed"
        );
        assert_eq!(budget.records, 1, "refusal consumed record allowance");
        assert_eq!(
            checked_sequence(1, NonZeroUsize::new(2).unwrap(), &mut budget, 1),
            Err(CodecError::Truncated),
            "count bypassed input bound"
        );
        let mut abundant = RunningBudget::new(CodecLimits::new(usize::MAX, u64::MAX, FORMAT_DEPTH, usize::MAX));
        assert_eq!(
            checked_sequence(u64::MAX, NonZeroUsize::new(usize::MAX).unwrap(), &mut abundant, usize::MAX),
            Err(CodecError::LengthOverflow),
            "count multiplication wrapped"
        );
        assert_eq!(checked_sequence(1, NonZeroUsize::new(1).unwrap(), &mut budget, 1), Ok(1));
        assert_eq!(budget.records, 0);
    }

    #[test]
    fn record_frames_use_physical_lengths() {
        let mut section = Vec::from(2_u64.to_le_bytes());
        section.extend(3_u64.to_le_bytes());
        section.extend([1, 2, 3]);
        section.extend(1_u64.to_le_bytes());
        section.push(9);
        let mut budget = RunningBudget::new(LIMITS);
        assert_eq!(validate_records(&section, &mut budget), Ok(()));
        assert_eq!(budget.records, LIMITS.records - 2);
        section.push(0);
        let mut trailing_budget = RunningBudget::new(LIMITS);
        assert_eq!(
            validate_records(&section, &mut trailing_budget),
            Err(CodecError::MalformedEnvelope),
            "record trailing byte was accepted"
        );
        let mut refused = RunningBudget::new(CodecLimits::new(1024, 1, FORMAT_DEPTH, 1024));
        assert_eq!(
            validate_records(&section, &mut refused),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "record loop ran past allowance"
        );
        assert_eq!(refused.records, 1);
        let mut wide = Vec::from(1_u64.to_le_bytes());
        wide.extend(70_000_u64.to_le_bytes());
        wide.resize(8 + 8 + 70_000, 3);
        let mut enough = RunningBudget::new(CodecLimits::new(wide.len(), 1, FORMAT_DEPTH, wide.len()));
        assert_eq!(validate_records(&wide, &mut enough), Ok(()), "wide record was refused");
    }

    #[test]
    fn record_count_precedes_element_reads() {
        let count_only = 2_u64.to_le_bytes();
        let mut too_few = RunningBudget::new(CodecLimits::new(1024, 1, FORMAT_DEPTH, 1024));
        assert_eq!(
            validate_records(&count_only, &mut too_few),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "record count was checked after reading elements"
        );
    }

    #[test]
    fn section_tags_are_ordered_and_closed() {
        fn with_tags(tags: &[u8]) -> Vec<u8> {
            let mut bytes = frame();
            if tags.contains(&8) {
                bytes[21] = 1;
            }
            bytes[23] = u8::try_from(tags.len()).unwrap();
            for &tag in tags {
                bytes.push(tag);
                bytes.extend(1_u64.to_le_bytes());
                bytes.push(tag);
            }
            bytes
        }
        let valid = with_tags(&[1, 8]);
        assert_eq!(validate_envelope(&valid, LIMITS).unwrap().sections, 2);
        for tags in [&[1, 1][..], &[3, 2], &[0], &[9]] {
            assert_eq!(
                validate_envelope(&with_tags(tags), LIMITS),
                Err(CodecError::MalformedTag),
                "invalid section order or tag was accepted: {tags:?}"
            );
        }
        let mut huge = frame();
        huge[23] = 1;
        huge.push(1);
        huge.extend(u64::MAX.to_le_bytes());
        assert_eq!(validate_envelope(&huge, LIMITS), Err(CodecError::LengthOverflow));
    }

    #[test]
    fn scalar_decode_tags_cover_both_roles() {
        let all = [
            ScalarEncoding::U8,
            ScalarEncoding::U16,
            ScalarEncoding::U32,
            ScalarEncoding::U64,
            ScalarEncoding::U128,
            ScalarEncoding::F32,
            ScalarEncoding::F64,
            ScalarEncoding::SignedF32,
            ScalarEncoding::SignedF64,
        ];
        for encoding in all {
            assert_eq!(
                ScalarEncoding::from_tag(encoding.tag(), false),
                Ok(encoding),
                "value decode tag changed"
            );
            let coordinate = ScalarEncoding::from_tag(encoding.tag(), true);
            if encoding.tag() <= 7 {
                assert_eq!(coordinate, Ok(encoding), "coordinate decode tag changed");
            } else {
                assert_eq!(
                    coordinate,
                    Err(CodecError::UnsupportedEncoding),
                    "signed coordinate was accepted"
                );
            }
        }
        assert_eq!(ScalarEncoding::from_tag(0, true), Err(CodecError::UnsupportedEncoding));
        assert_eq!(ScalarEncoding::from_tag(0, false), Err(CodecError::UnsupportedEncoding));
        let mut wrong_shape = frame();
        wrong_shape[22] = 3;
        assert_eq!(validate_envelope(&wrong_shape, LIMITS), Err(CodecError::MalformedTag));
        let mut cause = frame();
        cause[13] = 2;
        cause[21] = 1;
        assert_eq!(validate_envelope(&cause, LIMITS).unwrap().cause, 2);
        let mut output = bounded_output(1, LIMITS).unwrap();
        assert_eq!(
            encode_scalar(1_u16, ScalarEncoding::U8, &mut output),
            Err(CodecError::Internal),
            "encoder downcast defect was reported as stored data"
        );
        assert_eq!(
            decode_scalar::<u16>(&mut Cursor::new(&[1]), ScalarEncoding::U8),
            Err(CodecError::Internal),
            "decoder downcast defect was reported as stored data"
        );
    }

    #[test]
    fn output_byte_allowance_is_independent() {
        assert_eq!(
            bounded_output(9, CodecLimits::new(8, 100, FORMAT_DEPTH, 1024)).err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            }),
            "output byte allowance was bypassed"
        );
    }

    #[test]
    fn sections_share_items_and_output_capacity() {
        let mut gnodes = Arena::<GNode<u64, u64>>::new();
        gnodes.alloc(GNode::root(0));
        let mut vnodes = Arena::<VNode<u64>>::new();
        vnodes.alloc(VNode::default());
        let gview = gnodes.physical();
        let vview = vnodes.physical();
        let mut budget = RunningBudget::new(CodecLimits::new(1024, 6, FORMAT_DEPTH, 1024));
        let ga = measure_arena_bookkeeping(&gview, &mut budget).unwrap();
        let va = measure_arena_bookkeeping(&vview, &mut budget).unwrap();
        let (gr, coordinate, gvalue, g_payload) = measure_g_records(&gview, &mut budget).unwrap();
        let (vr, vvalue) = measure_v_records(&vview, &mut budget).unwrap();
        assert_eq!(budget.records, 0, "physical sections did not share the item allowance");
        let total = checked_width([ga, va, gr, vr]).unwrap();
        let mut output = BoundedOutput::new(total, &mut budget).unwrap();
        write_arena_bookkeeping(&gview, &mut output).unwrap();
        write_arena_bookkeeping(&vview, &mut output).unwrap();
        write_g_records(&gview, coordinate, gvalue, g_payload, &mut output).unwrap();
        write_v_records(&vview, vvalue, &mut output).unwrap();
        let bytes = output.finish().unwrap();
        assert_eq!(bytes.len(), total, "shared output lost section bytes");
        let mut decoded = RunningBudget::new(CodecLimits::new(total, 6, FORMAT_DEPTH, total));
        super::validate_arena_bookkeeping(&bytes[..ga], &mut decoded).unwrap();
        super::validate_arena_bookkeeping(&bytes[ga..ga + va], &mut decoded).unwrap();
        decoded.charge_bytes(gr + vr).unwrap();
        validate_records(&bytes[ga + va..ga + va + gr], &mut decoded).unwrap();
        validate_records(&bytes[ga + va + gr..], &mut decoded).unwrap();
        assert_eq!(decoded.records, 0);
        assert_eq!(decoded.bytes, 0);
        assert_eq!(decoded.allocation, 0);

        let too_few_items = CodecLimits::new(total + 9, 5, FORMAT_DEPTH, total + 9);
        assert_eq!(
            validate_owned_sections(
                &ValidatedSections {
                    coordinate: ScalarEncoding::U64,
                    value: ScalarEncoding::U64,
                    depth: 8,
                    g_arena: bytes[..ga].to_vec(),
                    v_arena: bytes[ga..ga + va].to_vec(),
                    g_records: bytes[ga + va..ga + va + gr].to_vec(),
                    v_records: bytes[ga + va + gr..].to_vec(),
                    metadata: metadata_fixture(ScalarEncoding::U64),
                    evidence: vec![1],
                    repair: 0_u64.to_le_bytes().to_vec(),
                    plateau: None,
                },
                too_few_items,
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "section validation restarted the item allowance"
        );
        assert_eq!(
            BoundedOutput::new(
                total,
                &mut RunningBudget::new(CodecLimits::new(total - 1, 6, FORMAT_DEPTH, total))
            )
            .err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            }),
            "section output restarted the byte allowance"
        );
    }

    #[test]
    fn physical_node_records_keep_fixed_storage() {
        let mut gnodes = Arena::<GNode<u64, u64>>::with_public_handles();
        let mut gnode = GNode::root(12);
        gnode.depth = 3;
        gnode.set_own_value(5);
        gnode.set_sum_center_for_test(7);
        gnode.parent = Some(GSlotPointer::from_index(7));
        gnode.left = Some(GSlotPointer::from_index(2));
        gnode.right = Some(GSlotPointer::from_index(9));
        gnode.entry = Some(VSlotPointer::from_index(4));
        gnodes.alloc(gnode);
        gnodes.alloc(GNode::root(99));
        gnodes.dealloc(1);
        let g_bytes = encode_g_records(&gnodes.physical(), LIMITS).unwrap();
        let mut expected_g = Vec::from(2_u64.to_le_bytes());
        expected_g.extend(44_u64.to_le_bytes());
        expected_g.extend(12_u64.to_le_bytes());
        expected_g.extend(3_u32.to_le_bytes());
        expected_g.extend(5_u64.to_le_bytes());
        expected_g.extend(7_u64.to_le_bytes());
        expected_g.extend(8_u32.to_le_bytes());
        expected_g.extend(3_u32.to_le_bytes());
        expected_g.extend(10_u32.to_le_bytes());
        expected_g.extend(5_u32.to_le_bytes());
        expected_g.extend(44_u64.to_le_bytes());
        expected_g.extend([0; 44]);
        assert_eq!(g_bytes, expected_g, "G slot fields or pointer words changed");

        let mut children = PackedChildren::new_2((VSlotPointer::from_index(0), 3_u64), (VSlotPointer::from_index(1), 4_u64));
        children.len = 3;
        children.set_intensity_pair(2, Tracked::leaf_for_test(13_u64));
        children.ids[2] = Some(VSlotPointer::from_index(8));
        children.len = 2;
        let vnode = VNode {
            intensity: Tracked::leaf_for_test(7_u64),
            parent: Some(VSlotPointer::from_index(6)),
            cached_depth: std::sync::atomic::AtomicU32::new(9),
            kind: VKind::Structural {
                children,
                has_evictable: true,
            },
        };
        let mut vnodes = Arena::<VNode<u64>>::new();
        vnodes.alloc(vnode);
        vnodes.alloc(VNode::default());
        vnodes.dealloc(1);
        let v_bytes = encode_v_records(&vnodes.physical(), LIMITS).unwrap();
        let mut expected_v = Vec::from(2_u64.to_le_bytes());
        expected_v.extend(55_u64.to_le_bytes());
        expected_v.extend(7_u64.to_le_bytes());
        expected_v.extend(7_u32.to_le_bytes());
        expected_v.extend(9_u32.to_le_bytes());
        expected_v.extend([2, 1, 2]);
        for (center, pointer) in [(3_u64, 1_u32), (4, 2), (13, 9)] {
            expected_v.extend(center.to_le_bytes());
            expected_v.extend(pointer.to_le_bytes());
        }
        expected_v.extend(23_u64.to_le_bytes());
        expected_v.extend(0_u64.to_le_bytes());
        expected_v.extend(0_u32.to_le_bytes());
        expected_v.extend(u32::MAX.to_le_bytes());
        expected_v.push(1);
        expected_v.extend(1_u32.to_le_bytes());
        expected_v.extend([0, 0]);
        assert_eq!(v_bytes, expected_v, "V fixed-array tail or stored fields changed");
    }

    #[test]
    fn live_entry_flags_remain_distinct() {
        let vnode = VNode {
            intensity: Tracked::leaf_for_test(5_u64),
            parent: None,
            cached_depth: std::sync::atomic::AtomicU32::new(4),
            kind: VKind::Entry {
                gnode: GSlotPointer::from_index(11),
                is_exposed: true,
                is_evictable: false,
            },
        };
        let mut vnodes = Arena::<VNode<u64>>::new();
        vnodes.alloc(vnode);
        let bytes = encode_v_records(&vnodes.physical(), LIMITS).unwrap();
        let mut expected = Vec::from(1_u64.to_le_bytes());
        expected.extend(23_u64.to_le_bytes());
        expected.extend(5_u64.to_le_bytes());
        expected.extend(0_u32.to_le_bytes());
        expected.extend(4_u32.to_le_bytes());
        expected.push(1);
        expected.extend(12_u32.to_le_bytes());
        expected.extend([1, 0]);
        assert_eq!(bytes, expected, "entry exposure and eviction flags were exchanged");
    }

    #[test]
    fn floating_node_bits_keep_special_values_and_tail() {
        use crate::traits::consistency::FloatRadius;

        let nan = f32::from_bits(0x7fc0_1234);
        let negative_radius = (-0.25_f64).to_bits();
        let mut gnode = GNode::<u64, f32>::root(7);
        gnode.set_own_value(-0.0);
        gnode.set_sum_pair(Tracked::stored_for_test(
            nan,
            FloatRadius::from_bits_for_test(negative_radius),
        ));
        let mut gnodes = Arena::<GNode<u64, f32>>::new();
        gnodes.alloc(gnode);
        let g_bytes = encode_g_records(&gnodes.physical(), LIMITS).unwrap();
        let mut expected_g = Vec::from(1_u64.to_le_bytes());
        expected_g.extend(44_u64.to_le_bytes());
        expected_g.extend(7_u64.to_le_bytes());
        expected_g.extend(0_u32.to_le_bytes());
        expected_g.extend((-0.0_f32).to_bits().to_le_bytes());
        expected_g.extend(0x7fc0_1234_u32.to_le_bytes());
        expected_g.extend(negative_radius.to_le_bytes());
        expected_g.extend([0; 16]);
        assert_eq!(g_bytes, expected_g, "floating G bits or negative radius changed");
        assert_eq!(
            validate_g_records(
                &g_bytes,
                ScalarEncoding::U64,
                ScalarEncoding::F32,
                &mut RunningBudget::new(LIMITS)
            ),
            Ok(()),
            "valid floating G radius was refused"
        );

        let child_fields = [
            (1.0_f32.to_bits(), 0.25_f64.to_bits(), 1_u32),
            ((-0.0_f32).to_bits(), f64::INFINITY.to_bits(), 2),
            (0x7fc0_5678, (-0.5_f64).to_bits(), 10),
        ];
        let mut children = PackedChildren::new_2((VSlotPointer::from_index(0), 1.0), (VSlotPointer::from_index(1), -0.0));
        children.len = 3;
        for (index, (center, radius, _)) in child_fields.into_iter().enumerate() {
            children.set_intensity_pair(
                index,
                Tracked::stored_for_test(f32::from_bits(center), FloatRadius::from_bits_for_test(radius)),
            );
        }
        children.ids[2] = Some(VSlotPointer::from_index(9));
        children.len = 1;
        let vnode = VNode {
            intensity: Tracked::stored_for_test(f32::NEG_INFINITY, FloatRadius::from_bits_for_test((-0.0_f64).to_bits())),
            parent: None,
            cached_depth: std::sync::atomic::AtomicU32::new(0),
            kind: VKind::Structural {
                children,
                has_evictable: false,
            },
        };
        let mut vnodes = Arena::<VNode<f32>>::new();
        vnodes.alloc(vnode);
        let v_bytes = encode_v_records(&vnodes.physical(), LIMITS).unwrap();
        let mut expected_v = Vec::from(1_u64.to_le_bytes());
        expected_v.extend(71_u64.to_le_bytes());
        expected_v.extend(f32::NEG_INFINITY.to_bits().to_le_bytes());
        expected_v.extend((-0.0_f64).to_bits().to_le_bytes());
        expected_v.extend([0; 8]);
        expected_v.extend([2, 0, 1]);
        for (center, radius, pointer) in child_fields {
            expected_v.extend(center.to_le_bytes());
            expected_v.extend(radius.to_le_bytes());
            expected_v.extend(pointer.to_le_bytes());
        }
        assert_eq!(v_bytes, expected_v, "floating V bits or unused child tail changed");
        assert_eq!(
            validate_v_records(&v_bytes, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Ok(()),
            "valid floating V radii were refused"
        );
    }

    #[test]
    fn mixed_scalar_widths_validate_physical_sections() {
        let graph = checked_graph::<u8, u64, 8>(2, 3, None);
        let sections = ValidatedSections {
            coordinate: ScalarEncoding::U8,
            value: ScalarEncoding::U64,
            depth: 8,
            g_arena: encode_arena_bookkeeping(&graph.gnodes.physical(), LIMITS).unwrap(),
            v_arena: encode_arena_bookkeeping(&graph.vnodes.physical(), LIMITS).unwrap(),
            g_records: encode_g_records(&graph.gnodes.physical(), LIMITS).unwrap(),
            v_records: encode_v_records(&graph.vnodes.physical(), LIMITS).unwrap(),
            metadata: encoded_metadata(&graph),
            evidence: encode_numerical_evidence::<u64>(&graph.consistency_evidence, LIMITS).unwrap(),
            repair: encode_repair_work(&graph.violations, LIMITS).unwrap(),
            #[cfg(feature = "dynamic-contour-tracking")]
            plateau: Some(encode_plateau_state(&graph, LIMITS).unwrap()),
            #[cfg(not(feature = "dynamic-contour-tracking"))]
            plateau: None,
        };
        assert!(
            validate_owned_sections(&sections, LIMITS).is_ok(),
            "unequal coordinate and value widths were confused"
        );
    }

    #[test]
    fn physical_float_evidence_fields_are_encoded() {
        let evidence = crate::traits::consistency::FloatEvidence::from_physical_for_test(Some(5), false, true, None, 173);
        assert_eq!(
            evidence.physical_fields(),
            crate::traits::consistency::PhysicalEvidence {
                count: Some(5),
                domain_ok: false,
                plateau_history_ok: true,
                nonfinite_entries: None,
                governance: 173,
            },
            "stored float evidence changed"
        );
        let encoded = encode_numerical_evidence::<f32>(&evidence, LIMITS).unwrap();
        let mut expected = Vec::from([2, 1]);
        expected.extend(5_u64.to_le_bytes());
        expected.extend([0, 1, 0]);
        expected.extend(0_u64.to_le_bytes());
        expected.push(173);
        assert_eq!(encoded, expected, "float evidence fields changed");
        validate_numerical_evidence(&encoded, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)).unwrap();
        let wide = encode_numerical_evidence::<f64>(&evidence, LIMITS).unwrap();
        expected[0] = 3;
        assert_eq!(wide, expected, "binary64 evidence shape changed");
        validate_numerical_evidence(&wide, ScalarEncoding::F64, &mut RunningBudget::new(LIMITS)).unwrap();
    }

    #[test]
    fn validated_sections_remain_inert_through_ownership() {
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let g_arena = encode_arena_bookkeeping(&graph.gnodes.physical(), LIMITS).unwrap();
        let v_arena = encode_arena_bookkeeping(&graph.vnodes.physical(), LIMITS).unwrap();
        let g_records = encode_g_records(&graph.gnodes.physical(), LIMITS).unwrap();
        let v_records = encode_v_records(&graph.vnodes.physical(), LIMITS).unwrap();
        let evidence = encode_numerical_evidence::<u64>(&graph.consistency_evidence, LIMITS).unwrap();
        let repair = encode_repair_work(&graph.violations, LIMITS).unwrap();
        #[cfg(feature = "dynamic-contour-tracking")]
        let plateau = Some(encode_plateau_state(&graph, LIMITS).unwrap());
        #[cfg(not(feature = "dynamic-contour-tracking"))]
        let plateau = None;
        let expected = [g_arena.clone(), v_arena.clone(), g_records.clone(), v_records.clone()];
        let sections = validate_owned_sections(
            &ValidatedSections {
                coordinate: ScalarEncoding::U64,
                value: ScalarEncoding::U64,
                depth: 8,
                g_arena,
                v_arena,
                g_records,
                v_records,
                metadata: encoded_metadata(&graph),
                evidence: evidence.clone(),
                repair: repair.clone(),
                plateau: plateau.clone(),
            },
            LIMITS,
        )
        .unwrap();
        let degraded = DegradedGraph::<u64, u64, 8>::from_validated_sections(sections, DegradationCause::Interrupted).unwrap();
        let owner = GraphOwner::from_degraded(degraded);
        assert!(owner.ready().is_none(), "imported bytes acquired a ready graph");
        assert_eq!(owner.degraded().unwrap().cause(), DegradationCause::Interrupted);
        let GraphOwnership::Degraded(degraded) = owner.into_inner() else {
            panic!("imported bytes were extracted as ready storage");
        };
        assert!(degraded.live_storage().is_none(), "imported bytes acquired live storage");
        assert!(
            degraded.imported_sections().is_some(),
            "imported section bytes were dropped during the owner move"
        );
        let CodecStorageRef::Imported(imported) = degraded.codec_storage().unwrap() else {
            panic!("imported bytes acquired live storage");
        };
        assert_eq!(imported.g_arena, expected[0]);
        let retained = degraded.imported_sections().unwrap();
        assert_eq!(
            [&retained.g_arena, &retained.v_arena, &retained.g_records, &retained.v_records],
            expected.each_ref(),
            "imported section bytes changed during the owner move"
        );
        assert_eq!(retained.evidence, evidence, "imported numerical evidence changed");
        assert_eq!(retained.repair, repair, "imported repair queue changed");
        assert_eq!(retained.plateau, plateau, "imported contour section changed");
    }

    #[cfg(not(feature = "dynamic-contour-tracking"))]
    #[test]
    fn featureless_import_retains_contour_section() {
        let graph = checked_graph::<u64, f32, 8>(2.0, 3, None);
        let plateau = populated_plateau_fixture();
        let sections = validate_owned_sections(
            &ValidatedSections {
                coordinate: ScalarEncoding::U64,
                value: ScalarEncoding::F32,
                depth: 8,
                g_arena: encode_arena_bookkeeping(&graph.gnodes.physical(), LIMITS).unwrap(),
                v_arena: encode_arena_bookkeeping(&graph.vnodes.physical(), LIMITS).unwrap(),
                g_records: encode_g_records(&graph.gnodes.physical(), LIMITS).unwrap(),
                v_records: encode_v_records(&graph.vnodes.physical(), LIMITS).unwrap(),
                metadata: encoded_metadata(&graph),
                evidence: encode_numerical_evidence::<f32>(&graph.consistency_evidence, LIMITS).unwrap(),
                repair: encode_repair_work(&graph.violations, LIMITS).unwrap(),
                plateau: Some(plateau.clone()),
            },
            LIMITS,
        )
        .unwrap();
        let owner = GraphOwner::from_degraded(
            DegradedGraph::<u64, f32, 8>::from_validated_sections(sections, DegradationCause::Interrupted).unwrap(),
        );
        assert!(owner.ready().is_none(), "feature-bearing import became ready");
        let GraphOwnership::Degraded(degraded) = owner.into_inner() else {
            panic!("feature-bearing import was extracted as ready storage");
        };
        assert_eq!(
            degraded.imported_sections().unwrap().plateau,
            Some(plateau.clone()),
            "feature-bearing payload was dropped without contour support"
        );
        let bytes = degraded.encode_bytes(LIMITS).unwrap();
        assert_eq!(bytes[21], 1, "feature-bearing archive lost its stored shape");
        let decoded = DegradedGraph::<u64, f32, 8>::decode_bytes(&bytes, LIMITS).unwrap();
        assert_eq!(
            decoded.imported_sections().unwrap().plateau,
            Some(plateau),
            "public featureless import discarded contour records"
        );
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    #[test]
    fn plateau_containers_keep_independent_records() {
        let mut graph = checked_graph::<u64, u64, 8>(2, 3, None);
        let plateau = graph.plateaus.values_mut().next().unwrap();
        plateau.basis_edge = BasisEdge(Endpoint::Value(99));
        plateau.start = 11;
        plateau.depth = 2;
        plateau.sum = 23;
        graph
            .plateau_basis
            .insert(BasisEdge(Endpoint::AboveMax), GSlotPointer::from_index(77));
        graph
            .plateau_basis
            .insert_forward_only_for_test(BasisEdge(Endpoint::Value(0)), GSlotPointer::from_index(77));
        graph
            .plateau_basis
            .insert_forward_only_for_test(BasisEdge(Endpoint::Value(0)), GSlotPointer::from_index(80));
        graph
            .plateau_basis
            .insert_back_only_for_test(GSlotPointer::from_index(81), BasisEdge(Endpoint::AboveMax));
        graph
            .pending_p_i4
            .push((GSlotPointer::from_index(7), BasisEdge(Endpoint::AboveMax)));
        graph
            .pending_p_i4
            .push((GSlotPointer::from_index(9), BasisEdge(Endpoint::Value(17))));
        graph.plateaus_dirty = true;
        let bytes = encode_plateau_state(&graph, LIMITS).unwrap();
        assert_eq!(
            validate_plateau_state(&bytes, ScalarEncoding::U64, ScalarEncoding::U64, LIMITS),
            Ok(()),
            "valid physical plateau section was refused"
        );
        assert_eq!(
            validate_plateau_state(
                &bytes,
                ScalarEncoding::U64,
                ScalarEncoding::U64,
                CodecLimits::new(bytes.len(), 7, FORMAT_DEPTH, bytes.len())
            ),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "forward members bypassed the shared item allowance"
        );
        let mut cursor = Cursor::new(&bytes);
        assert_distinct_plateau_map(&mut cursor);

        let mut forward = Vec::new();
        assert_eq!(cursor.u64().unwrap(), 2);
        for _ in 0..2 {
            let mut record = record_payload(&mut cursor).unwrap();
            let key = if record.u8().unwrap() == 0 {
                None
            } else {
                Some(record.u64().unwrap())
            };
            let count = record.u64().unwrap();
            let mut members = Vec::new();
            for _ in 0..count {
                members.push(record.u32().unwrap());
            }
            members.sort_unstable();
            forward.push((key, members));
            assert_eq!(record.finish(), Ok(()));
        }
        assert_eq!(
            forward,
            vec![(Some(0), vec![1, 78, 81]), (None, vec![78])],
            "ordered forward records or member multiplicity changed"
        );
        let mut back = Vec::new();
        assert_eq!(cursor.u64().unwrap(), 3);
        for _ in 0..3 {
            let mut record = record_payload(&mut cursor).unwrap();
            let member = record.u32().unwrap();
            let key = if record.u8().unwrap() == 0 {
                None
            } else {
                Some(record.u64().unwrap())
            };
            back.push((member, key));
            assert_eq!(record.finish(), Ok(()));
        }
        back.sort_unstable();
        assert_eq!(back, vec![(1, Some(0)), (78, None), (82, None)], "back records changed");
        assert_pending_order(&mut cursor);
    }

    #[cfg(feature = "dynamic-contour-tracking")]
    #[test]
    fn float_plateau_radius_bits_are_stored() {
        let mut graph = checked_graph::<u64, f32, 8>(2.0, 3, None);
        let radius_bits = (-0.75_f64).to_bits();
        graph
            .plateau_radii
            .set_bits_for_test(BasisEdge(Endpoint::Value(0)), radius_bits);
        assert!(graph.plateaus.remove(&BasisEdge(Endpoint::Value(0))).is_some());
        let bytes = encode_plateau_state(&graph, LIMITS).unwrap();
        assert_eq!(
            validate_plateau_state(&bytes, ScalarEncoding::U64, ScalarEncoding::F32, LIMITS),
            Ok(())
        );
        let mut cursor = Cursor::new(&bytes);
        assert_eq!(cursor.u64().unwrap(), 0, "radius key was restored into the plateau map");
        assert_eq!(cursor.u64().unwrap(), 1);
        let mut radius = record_payload(&mut cursor).unwrap();
        assert_eq!((radius.u8().unwrap(), radius.u64().unwrap()), (1, 0));
        assert_eq!(radius.u64().unwrap(), radius_bits, "floating plateau radius bits changed");
        assert_eq!(radius.finish(), Ok(()));

        let endpoint_bits = (-0.0_f32).to_bits();
        let mut endpoint_output = bounded_output(5, LIMITS).unwrap();
        write_endpoint(
            Endpoint::Value(f32::from_bits(endpoint_bits)),
            ScalarEncoding::F32,
            &mut endpoint_output,
        )
        .unwrap();
        let endpoint = endpoint_output.finish().unwrap();
        assert_eq!(endpoint, [1, 0, 0, 0, 128], "binary32 endpoint bits changed");
        let mut endpoint_cursor = Cursor::new(&endpoint);
        assert_eq!(read_endpoint(&mut endpoint_cursor, ScalarEncoding::F32), Ok(()));
        assert_eq!(endpoint_cursor.finish(), Ok(()));
    }

    #[test]
    fn custom_types_are_refused_at_dispatch() {
        struct CustomCoordinate(u64);
        struct CustomValue(u64);
        let _ = CustomCoordinate(0).0;
        let _ = CustomValue(0).0;
        assert_eq!(
            coordinate_encoding::<CustomCoordinate>(),
            Err(CodecError::UnsupportedEncoding),
            "custom coordinate was accepted"
        );
        assert_eq!(
            value_encoding::<CustomValue>(),
            Err(CodecError::UnsupportedEncoding),
            "custom value was accepted"
        );
        assert_eq!(coordinate_encoding::<SignedF32>(), Err(CodecError::UnsupportedEncoding));
        assert_eq!(value_encoding::<SignedF32>(), Ok(ScalarEncoding::SignedF32));
        assert_eq!(value_encoding::<SignedF64>(), Ok(ScalarEncoding::SignedF64));
    }

    #[test]
    fn empty_custom_sections_are_refused_before_any_slot_read() {
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
        struct Custom(u64);

        impl Accumulator for Custom {
            type Consistency = crate::Opaque;
            type Addition = crate::Unspecified;
            type Difference = crate::Unspecified;
            const DOMAIN: crate::ValueDomain = crate::ValueDomain::NonNegative;

            fn zero() -> Self {
                Self(0)
            }

            fn add(self, right: Self) -> Self {
                Self(self.0 + right.0)
            }

            fn checked_add(self, right: Self) -> Option<Self> {
                self.0.checked_add(right.0).map(Self)
            }

            fn sub(self, right: Self) -> Self {
                Self(self.0 - right.0)
            }

            fn checked_sub(self, right: Self) -> Option<Self> {
                self.0.checked_sub(right.0).map(Self)
            }
        }

        let gnodes = Arena::<GNode<u64, Custom>>::new();
        let vnodes = Arena::<VNode<Custom>>::new();
        let graph = checked_graph::<u64, Custom, 8>(Custom(2), 3, None);
        assert_eq!(
            encode_g_records(&gnodes.physical(), LIMITS),
            Err(CodecError::UnsupportedEncoding),
            "empty G section bypassed carrier dispatch"
        );
        assert_eq!(
            encode_v_records(&vnodes.physical(), LIMITS),
            Err(CodecError::UnsupportedEncoding),
            "empty V section bypassed carrier dispatch"
        );
        assert_eq!(
            encode_numerical_evidence::<Custom>(&graph.consistency_evidence, LIMITS),
            Err(CodecError::UnsupportedEncoding),
            "empty evidence section bypassed carrier dispatch"
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        assert_eq!(
            encode_plateau_state(&graph, LIMITS),
            Err(CodecError::UnsupportedEncoding),
            "empty contour section bypassed carrier dispatch"
        );
    }

    #[test]
    fn armed_custom_carrier_is_refused_before_user_operations() {
        let mut gnodes = Arena::<GNode<u64, Bomb>>::new();
        gnodes.alloc(GNode::root(0));
        let mut coordinate_nodes = Arena::<GNode<Bomb, u64>>::new();
        coordinate_nodes.alloc(GNode::root(Bomb(0)));
        let mut vnodes = Arena::<VNode<Bomb>>::new();
        vnodes.alloc(VNode::default());
        let graph = checked_graph::<u64, Bomb, 8>(Bomb(2), 3, None);
        #[cfg(feature = "dynamic-contour-tracking")]
        let coordinate_graph = checked_graph::<Bomb, u64, 8>(2, 3, None);
        #[cfg(feature = "dynamic-contour-tracking")]
        assert!(
            !coordinate_graph.plateaus.is_empty(),
            "custom coordinate fixture has no contour records"
        );
        assert!(
            matches!(
                armed_call(|| encode_g_records(&gnodes.physical(), LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "G section invoked a custom operation"
        );
        assert!(
            matches!(
                armed_call(|| encode_g_records(&coordinate_nodes.physical(), LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "G coordinate role was not refused at dispatch"
        );
        assert!(
            matches!(
                armed_call(|| encode_v_records(&vnodes.physical(), LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "V section invoked a custom operation"
        );
        assert!(
            matches!(
                armed_call(|| encode_numerical_evidence::<Bomb>(&graph.consistency_evidence, LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "evidence section invoked a custom operation"
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        assert!(
            matches!(
                armed_call(|| encode_plateau_state(&graph, LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "contour section invoked a custom operation"
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        assert!(
            matches!(
                armed_call(|| encode_plateau_state(&coordinate_graph, LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "contour coordinate role invoked a custom operation"
        );
        let archive = checked_graph::<u64, u64, 8>(2, 3, None)
            .degrade()
            .encode_bytes(LIMITS)
            .unwrap();
        assert!(
            matches!(
                armed_call(|| graph.degrade().encode_bytes(LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "public encoding invoked a custom value operation"
        );
        assert!(
            matches!(
                armed_call(|| DegradedGraph::<u64, Bomb, 8>::decode_bytes(&archive, LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "public decoding invoked a custom value operation"
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        assert!(
            matches!(
                armed_call(|| coordinate_graph.degrade().encode_bytes(LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "public encoding invoked a custom coordinate operation"
        );
        assert!(
            matches!(
                armed_call(|| DegradedGraph::<Bomb, u64, 8>::decode_bytes(&archive, LIMITS)),
                Ok(Err(CodecError::UnsupportedEncoding))
            ),
            "public decoding invoked a custom coordinate operation"
        );
    }

    #[test]
    fn arena_bookkeeping_preserves_independent_arrays() {
        let mut arena = Arena::<u32>::with_public_handles();
        for value in [10, 11, 12, 13] {
            arena.alloc(value);
        }
        arena.dealloc(1);
        arena.dealloc(3);
        arena.set_generation_for_test(0, u32::MAX);
        arena.dealloc(0);
        let view = arena.physical();
        assert_eq!(view.slots, &[0, 0, 12, 0]);
        assert_eq!(view.occupied, &[4]);
        assert_eq!(view.free, &[1, 3], "retired slot entered free list");
        assert_eq!(view.generations, &[u32::MAX, 1, 0, 1]);
        assert_eq!(view.count, 1);
        assert!(view.retire_exhausted);

        let bytes = encode_arena_bookkeeping(&view, LIMITS).unwrap();
        let section = validate_arena_bookkeeping(&bytes, LIMITS).unwrap();
        assert_eq!(section.slot_len, 4, "physical slot length was lost");
        assert_eq!(section.count, 1);
        assert!(section.retire_exhausted);
        assert_eq!(section.occupied, 4_u64.to_le_bytes());
        assert_eq!(
            section.free,
            [1_u32.to_le_bytes(), 3_u32.to_le_bytes()].concat(),
            "free-list order changed"
        );
        assert_eq!(
            section.generations,
            [
                u32::MAX.to_le_bytes(),
                1_u32.to_le_bytes(),
                0_u32.to_le_bytes(),
                1_u32.to_le_bytes()
            ]
            .concat()
        );

        let mut malformed = bytes.clone();
        malformed[0] = 2;
        assert_eq!(
            validate_arena_bookkeeping(&malformed, LIMITS).err(),
            Some(CodecError::MalformedTag),
            "unknown retirement mode was accepted"
        );
        assert_eq!(
            validate_arena_bookkeeping(&bytes[..bytes.len() - 1], LIMITS).err(),
            Some(CodecError::Truncated),
            "short generation array was accepted"
        );
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(
            validate_arena_bookkeeping(&trailing, LIMITS).err(),
            Some(CodecError::MalformedEnvelope),
            "arena trailing byte was accepted"
        );
        assert_eq!(
            validate_arena_bookkeeping(&bytes, CodecLimits::new(1024, 6, FORMAT_DEPTH, 1024)).err(),
            Some(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "arena arrays bypassed record allowance"
        );
    }

    #[test]
    fn corrupt_arena_lengths_remain_independent() {
        let slots = [1_u32, 2, 3];
        let occupied = [1_u64, 0];
        let free = [7_u32, 7, 0];
        let generations = [2_u32, 3, 4, 5, 6];
        let view = PhysicalArena {
            slots: &slots,
            occupied: &occupied,
            free: &free,
            count: 99,
            generations: &generations,
            retire_exhausted: false,
        };
        let bytes = encode_arena_bookkeeping(&view, LIMITS).unwrap();
        let section = validate_arena_bookkeeping(&bytes, LIMITS).unwrap();
        assert_eq!(section.slot_len, 3, "slot length was reconciled with generations");
        assert_eq!(
            section.occupied,
            [1_u64.to_le_bytes(), 0_u64.to_le_bytes()].concat(),
            "occupancy length was derived"
        );
        assert_eq!(section.count, 99, "recorded count was recomputed");
        assert_eq!(
            section.free,
            [7_u32.to_le_bytes(), 7_u32.to_le_bytes(), 0_u32.to_le_bytes()].concat(),
            "free entries were deduplicated"
        );
        assert_eq!(
            section.generations,
            [
                2_u32.to_le_bytes(),
                3_u32.to_le_bytes(),
                4_u32.to_le_bytes(),
                5_u32.to_le_bytes(),
                6_u32.to_le_bytes()
            ]
            .concat()
        );
        assert!(!section.retire_exhausted);
    }

    #[test]
    fn retired_g_and_reusable_v_slots_stay_distinct() {
        let mut gnodes = Arena::<GNode<u64, u64>>::with_public_handles();
        gnodes.alloc(GNode::root(0));
        gnodes.set_generation_for_test(0, u32::MAX);
        gnodes.dealloc(0);
        let mut vnodes = Arena::<VNode<u64>>::new();
        vnodes.alloc(VNode::default());
        vnodes.set_generation_for_test(0, u32::MAX);
        vnodes.dealloc(0);
        let g_bytes = encode_arena_bookkeeping(&gnodes.physical(), LIMITS).unwrap();
        let v_bytes = encode_arena_bookkeeping(&vnodes.physical(), LIMITS).unwrap();
        let g = validate_arena_bookkeeping(&g_bytes, LIMITS).unwrap();
        let v = validate_arena_bookkeeping(&v_bytes, LIMITS).unwrap();
        assert!(g.retire_exhausted, "G retirement mode was lost");
        assert!(g.free.is_empty(), "retired G slot entered the free list");
        assert_eq!(g.generations, u32::MAX.to_le_bytes());
        assert!(!v.retire_exhausted, "V reuse mode was changed to retirement");
        assert_eq!(v.free, 0_u32.to_le_bytes(), "reusable V slot was lost");
        assert_eq!(v.generations, 0_u32.to_le_bytes());
    }

    fn expected_corrupt_arena_bytes() -> Vec<u8> {
        let mut bytes = Vec::from([1_u8]);
        bytes.extend(99_u32.to_le_bytes());
        for length in [3_u64, 2, 3, 5] {
            bytes.extend(length.to_le_bytes());
        }
        for word in [1_u64, 0] {
            bytes.extend(word.to_le_bytes());
        }
        for entry in [7_u32, 7, 0] {
            bytes.extend(entry.to_le_bytes());
        }
        for generation in [2_u32, 3, 4, 5, 6] {
            bytes.extend(generation.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn corrupt_links_remain_raw_physical_records() {
        fn g_record(output: &mut Vec<u8>, lo: u64, depth: u32, own: u64, sum: u64, links: [u32; 4]) {
            output.extend(44_u64.to_le_bytes());
            output.extend(lo.to_le_bytes());
            output.extend(depth.to_le_bytes());
            output.extend(own.to_le_bytes());
            output.extend(sum.to_le_bytes());
            for pointer in links {
                output.extend(pointer.to_le_bytes());
            }
        }

        let mut graph = checked_graph::<u64, u64, 8>(2, 3, None);
        graph.gnodes.alloc(GNode::root(16));
        graph.gnodes.alloc(GNode::root(32));
        graph.gnodes.dealloc(2);
        graph.g_root = GSlotPointer::from_index(99);
        let root = graph.gnodes.get_mut(0);
        root.parent = Some(GSlotPointer::from_index(100));
        root.left = Some(GSlotPointer::from_index(0));
        root.right = Some(GSlotPointer::from_index(2));
        root.entry = Some(VSlotPointer::from_index(50));
        let orphan = graph.gnodes.get_mut(1);
        orphan.depth = 2;
        orphan.set_own_value(5);
        orphan.set_sum_center_for_test(7);

        let mut children = PackedChildren::new_2((VSlotPointer::from_index(123), 3), (VSlotPointer::from_index(124), 4));
        children.len = 9;
        children.ids[2] = Some(VSlotPointer::from_index(125));
        let vroot = graph.vnodes.get_mut(0);
        vroot.parent = Some(VSlotPointer::from_index(222));
        vroot.cached_depth.store(9, std::sync::atomic::Ordering::Relaxed);
        vroot.kind = VKind::Structural {
            children,
            has_evictable: true,
        };
        graph.violations.push(VSlotPointer::from_index(126));
        graph.violations.push(VSlotPointer::from_index(91));

        let gview = graph.gnodes.physical();
        let occupied = [1_u64, 0];
        let free = [7_u32, 7, 0];
        let generations = [2_u32, 3, 4, 5, 6];
        let corrupt_arena = PhysicalArena {
            slots: gview.slots,
            occupied: &occupied,
            free: &free,
            count: 99,
            generations: &generations,
            retire_exhausted: true,
        };
        let arena_bytes = encode_arena_bookkeeping(&corrupt_arena, LIMITS).unwrap();
        assert_eq!(
            arena_bytes,
            expected_corrupt_arena_bytes(),
            "corrupt arena lengths or free order were reconciled"
        );
        let arena = validate_arena_bookkeeping(&arena_bytes, LIMITS).unwrap();
        assert_eq!(arena.slot_len, 3);
        assert_eq!(arena.count, 99);
        assert_eq!(arena.occupied.len(), 16);
        assert_eq!(arena.free.len(), 12);
        assert_eq!(arena.generations.len(), 20);

        let g_bytes = encode_g_records(&graph.gnodes.physical(), LIMITS).unwrap();
        let mut expected_g = Vec::from(3_u64.to_le_bytes());
        g_record(&mut expected_g, 0, 0, 0, 0, [101, 1, 3, 51]);
        g_record(&mut expected_g, 16, 2, 5, 7, [0; 4]);
        expected_g.extend(44_u64.to_le_bytes());
        expected_g.extend([0; 44]);
        assert_eq!(g_bytes, expected_g, "corrupt G links or orphan were followed or lost");

        let v_bytes = encode_v_records(&graph.vnodes.physical(), LIMITS).unwrap();
        let mut expected_v = Vec::from(1_u64.to_le_bytes());
        expected_v.extend(55_u64.to_le_bytes());
        expected_v.extend(0_u64.to_le_bytes());
        expected_v.extend(223_u32.to_le_bytes());
        expected_v.extend(9_u32.to_le_bytes());
        expected_v.extend([2, 1, 9]);
        for (center, pointer) in [(3_u64, 124_u32), (4, 125), (0, 126)] {
            expected_v.extend(center.to_le_bytes());
            expected_v.extend(pointer.to_le_bytes());
        }
        assert_eq!(
            v_bytes, expected_v,
            "invalid V child length or pointer changed physical storage"
        );

        let repair = encode_repair_work(&graph.violations, LIMITS).unwrap();
        let mut expected_repair = Vec::from(2_u64.to_le_bytes());
        expected_repair.extend(127_u32.to_le_bytes());
        expected_repair.extend(92_u32.to_le_bytes());
        assert_eq!(repair, expected_repair, "invalid violation pointer was resolved or lost");
        assert_eq!(graph.g_root.index(), 99, "corrupt root was repaired during section export");
        let mut budget = RunningBudget::new(LIMITS);
        validate_repair_work(&repair, &mut budget).unwrap();

        assert_corrupt_archive(graph, &expected_g, &expected_v, &expected_repair);
    }

    #[test]
    fn invalid_child_lengths_and_entry_links_remain_raw() {
        let mut arena = Arena::<VNode<u64>>::new();
        let mut expected = Vec::from(4_u64.to_le_bytes());
        for (length, parent, child) in [(0_u8, 201_u32, 211_u32), (1, 202, 212), (255, 203, 213)] {
            let mut children = PackedChildren::new_2((VSlotPointer::from_index(1), 5), (VSlotPointer::from_index(2), 6));
            children.len = length;
            children.ids[2] = Some(VSlotPointer::from_index(usize::try_from(child - 1).unwrap()));
            arena.alloc(VNode {
                intensity: Tracked::leaf_for_test(7),
                parent: Some(VSlotPointer::from_index(usize::try_from(parent - 1).unwrap())),
                cached_depth: std::sync::atomic::AtomicU32::new(8),
                kind: VKind::Structural {
                    children,
                    has_evictable: true,
                },
            });
            expected.extend(55_u64.to_le_bytes());
            expected.extend(7_u64.to_le_bytes());
            expected.extend(parent.to_le_bytes());
            expected.extend(8_u32.to_le_bytes());
            expected.extend([2, 1, length]);
            for (center, pointer) in [(5_u64, 2_u32), (6, 3), (0, child)] {
                expected.extend(center.to_le_bytes());
                expected.extend(pointer.to_le_bytes());
            }
        }
        arena.alloc(VNode {
            intensity: Tracked::leaf_for_test(9),
            parent: None,
            cached_depth: std::sync::atomic::AtomicU32::new(10),
            kind: VKind::Entry {
                gnode: GSlotPointer::from_index(214),
                is_exposed: true,
                is_evictable: false,
            },
        });
        expected.extend(23_u64.to_le_bytes());
        expected.extend(9_u64.to_le_bytes());
        expected.extend(0_u32.to_le_bytes());
        expected.extend(10_u32.to_le_bytes());
        expected.push(1);
        expected.extend(215_u32.to_le_bytes());
        expected.extend([1, 0]);
        let actual = encode_v_records(&arena.physical(), LIMITS).unwrap();
        assert_eq!(actual, expected, "V child lengths or out-of-range links were reconciled");
        validate_v_records(&actual, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)).unwrap();
    }

    #[test]
    fn node_record_syntax_refuses_malformed_payloads() {
        let mut gnodes = Arena::<GNode<u64, u64>>::new();
        gnodes.alloc(GNode::root(0));
        let mut vnodes = Arena::<VNode<u64>>::new();
        vnodes.alloc(VNode::default());

        let mut g_bytes = encode_g_records(&gnodes.physical(), LIMITS).unwrap();
        assert_eq!(
            validate_g_records(
                &g_bytes,
                ScalarEncoding::U64,
                ScalarEncoding::U64,
                &mut RunningBudget::new(LIMITS)
            ),
            Ok(())
        );
        let mut g_trailing = g_bytes.clone();
        g_trailing[8..16].copy_from_slice(&45_u64.to_le_bytes());
        g_trailing.push(0);
        assert_eq!(
            validate_g_records(
                &g_trailing,
                ScalarEncoding::U64,
                ScalarEncoding::U64,
                &mut RunningBudget::new(LIMITS)
            ),
            Err(CodecError::MalformedEnvelope),
            "G payload trailing byte was accepted"
        );
        g_bytes[8..16].copy_from_slice(&43_u64.to_le_bytes());
        g_bytes.pop();
        assert_eq!(
            validate_g_records(
                &g_bytes,
                ScalarEncoding::U64,
                ScalarEncoding::U64,
                &mut RunningBudget::new(LIMITS)
            ),
            Err(CodecError::Truncated),
            "short G payload omitted a physical pointer"
        );

        let mut v_bytes = encode_v_records(&vnodes.physical(), LIMITS).unwrap();
        assert_eq!(
            validate_v_records(&v_bytes, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Ok(())
        );
        v_bytes[32] = 9;
        assert_eq!(
            validate_v_records(&v_bytes, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedTag),
            "unknown V kind was accepted"
        );
        v_bytes[32] = 1;
        v_bytes[37] = 9;
        assert_eq!(
            validate_v_records(&v_bytes, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedTag),
            "invalid V boolean was accepted"
        );
        v_bytes[37] = 0;
        v_bytes[38] = 2;
        assert_eq!(
            validate_v_records(&v_bytes, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedTag),
            "invalid V eviction flag was accepted"
        );

        let mut structural = Arena::<VNode<u64>>::new();
        structural.alloc(VNode {
            intensity: Tracked::leaf_for_test(0),
            parent: None,
            cached_depth: std::sync::atomic::AtomicU32::new(0),
            kind: VKind::Structural {
                children: PackedChildren::new_2((VSlotPointer::from_index(1), 0), (VSlotPointer::from_index(2), 0)),
                has_evictable: false,
            },
        });
        let mut structural_bytes = encode_v_records(&structural.physical(), LIMITS).unwrap();
        assert_eq!(
            validate_v_records(&structural_bytes, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Ok(())
        );
        structural_bytes[33] = 2;
        assert_eq!(
            validate_v_records(&structural_bytes, ScalarEncoding::U64, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedTag),
            "invalid structural eviction flag was accepted"
        );
    }

    #[test]
    fn repair_work_rejects_bad_framing_and_item_allowance() {
        let queue = [VSlotPointer::from_index(7), VSlotPointer::from_index(3)];
        let valid = encode_repair_work(&queue, LIMITS).unwrap();
        assert_eq!(validate_repair_work(&valid, &mut RunningBudget::new(LIMITS)), Ok(()));
        let mut truncated = valid.clone();
        truncated.pop();
        assert_eq!(
            validate_repair_work(&truncated, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::Truncated),
            "short repair queue was accepted"
        );
        let mut trailing = valid.clone();
        trailing.push(0);
        assert_eq!(
            validate_repair_work(&trailing, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedEnvelope),
            "repair queue trailing byte was accepted"
        );
        let one_item = CodecLimits::new(1024, 1, FORMAT_DEPTH, 1024);
        assert_eq!(
            validate_repair_work(&valid, &mut RunningBudget::new(one_item)),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "repair queue exceeded the item allowance"
        );
        assert_eq!(
            encode_repair_work(&queue, one_item),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "repair writer exceeded the item allowance"
        );
        assert_eq!(
            encode_repair_work(&queue, CodecLimits::new(15, 2, FORMAT_DEPTH, 1024)),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            }),
            "repair writer exceeded the byte allowance"
        );
    }

    #[test]
    fn evidence_presence_requires_zero_absent_value() {
        let mut bytes = vec![2_u8, 0];
        bytes.extend(0_u64.to_le_bytes());
        bytes.extend([0, 0, 0]);
        bytes.extend(0_u64.to_le_bytes());
        bytes.push(3);
        assert_eq!(
            validate_numerical_evidence(&bytes, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Ok(())
        );
        bytes[2] = 5;
        assert_eq!(
            validate_numerical_evidence(&bytes, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedEnvelope),
            "absent count retained nonzero data"
        );
        bytes[2] = 0;
        bytes[13] = 7;
        assert_eq!(
            validate_numerical_evidence(&bytes, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedEnvelope),
            "absent nonfinite count retained nonzero data"
        );
    }

    #[test]
    fn evidence_syntax_rejects_closed_tags_and_framing() {
        let mut valid = vec![2_u8, 0];
        valid.extend(0_u64.to_le_bytes());
        valid.extend([0, 1, 0]);
        valid.extend(0_u64.to_le_bytes());
        valid.push(173);
        assert_eq!(
            validate_numerical_evidence(&valid, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Ok(())
        );
        for (bytes, value) in [(vec![1], ScalarEncoding::F32), (vec![2], ScalarEncoding::U64)] {
            assert_eq!(
                validate_numerical_evidence(&bytes, value, &mut RunningBudget::new(LIMITS)),
                Err(CodecError::MalformedTag),
                "evidence shape mismatch was accepted"
            );
        }
        for index in [1, 10, 11, 12] {
            let mut malformed = valid.clone();
            malformed[index] = 2;
            assert_eq!(
                validate_numerical_evidence(&malformed, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
                Err(CodecError::MalformedTag),
                "evidence boolean at {index} was accepted"
            );
        }
        let mut truncated = valid.clone();
        truncated.pop();
        assert_eq!(
            validate_numerical_evidence(&truncated, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::Truncated),
            "short evidence payload was accepted"
        );
        let mut trailing = valid;
        trailing.push(0);
        assert_eq!(
            validate_numerical_evidence(&trailing, ScalarEncoding::F32, &mut RunningBudget::new(LIMITS)),
            Err(CodecError::MalformedEnvelope),
            "evidence trailing byte was accepted"
        );
    }

    #[test]
    fn erased_plateau_has_no_radius_records() {
        let mut bytes = Vec::from(0_u64.to_le_bytes());
        bytes.extend(1_u64.to_le_bytes());
        bytes.extend(9_u64.to_le_bytes());
        bytes.push(0);
        bytes.extend(0_u64.to_le_bytes());
        for _ in 0..3 {
            bytes.extend(0_u64.to_le_bytes());
        }
        bytes.push(0);
        assert_eq!(
            super::validate_plateau_state(
                &bytes,
                ScalarEncoding::U64,
                ScalarEncoding::U64,
                &mut RunningBudget::new(LIMITS)
            ),
            Err(CodecError::MalformedEnvelope),
            "erased radius sequence accepted a record"
        );
    }

    #[test]
    fn malformed_plateau_inputs_are_refused() {
        let empty = vec![0_u8; 41];
        for offset in [0, 8, 16, 24, 32] {
            let mut bytes = empty.clone();
            bytes[offset..offset + 8].copy_from_slice(&101_u64.to_le_bytes());
            assert_eq!(
                super::validate_plateau_state(
                    &bytes,
                    ScalarEncoding::U64,
                    ScalarEncoding::F32,
                    &mut RunningBudget::new(LIMITS)
                ),
                Err(CodecError::ResourceLimit {
                    allowance: CodecAllowance::Items
                }),
                "contour count bypassed the item allowance at {offset}"
            );
        }
        for (limits, allowance) in [
            (CodecLimits::new(40, 100, FORMAT_DEPTH, 1024), CodecAllowance::Bytes),
            (CodecLimits::new(1024, 100, FORMAT_DEPTH, 40), CodecAllowance::Allocation),
            (CodecLimits::new(1024, 100, FORMAT_DEPTH - 1, 1024), CodecAllowance::Nesting),
        ] {
            assert_eq!(
                super::validate_plateau_state(
                    &empty,
                    ScalarEncoding::U64,
                    ScalarEncoding::F32,
                    &mut RunningBudget::new(limits)
                ),
                Err(CodecError::ResourceLimit { allowance }),
                "contour resource refusal was bypassed"
            );
        }
        let check = |bytes: &[u8]| {
            super::validate_plateau_state(
                bytes,
                ScalarEncoding::U64,
                ScalarEncoding::F32,
                &mut RunningBudget::new(LIMITS),
            )
        };
        assert_eq!(
            check(&empty[..40]),
            Err(CodecError::Truncated),
            "short contour section was accepted"
        );
        let mut trailing = empty.clone();
        trailing.push(0);
        assert_eq!(
            check(&trailing),
            Err(CodecError::MalformedEnvelope),
            "contour trailing byte was accepted"
        );
        let mut dirty = empty;
        dirty[40] = 2;
        assert_eq!(
            check(&dirty),
            Err(CodecError::MalformedTag),
            "unknown dirty flag was accepted"
        );

        let framed = |first: u8| {
            let mut bytes = Vec::from(1_u64.to_le_bytes());
            bytes.extend(20_u64.to_le_bytes());
            bytes.push(first);
            bytes.extend([0; 19]);
            bytes.extend([0; 33]);
            bytes
        };
        assert_eq!(
            check(&framed(2)),
            Err(CodecError::MalformedTag),
            "unknown endpoint was accepted"
        );
        assert_eq!(
            check(&framed(0)),
            Err(CodecError::MalformedEnvelope),
            "record trailing byte was accepted"
        );

        let mut forward = Vec::from(0_u64.to_le_bytes());
        forward.extend(0_u64.to_le_bytes());
        forward.extend(1_u64.to_le_bytes());
        forward.extend(17_u64.to_le_bytes());
        forward.push(0);
        forward.extend(2_u64.to_le_bytes());
        forward.extend([0; 8]);
        forward.extend([0; 17]);
        assert_eq!(
            super::validate_plateau_state(
                &forward,
                ScalarEncoding::U64,
                ScalarEncoding::F32,
                &mut RunningBudget::new(CodecLimits::new(1024, 2, FORMAT_DEPTH, 1024))
            ),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            }),
            "forward members bypassed the item allowance"
        );
    }

    #[test]
    fn contour_subrecords_refuse_tags_lengths_and_member_overrun() {
        fn section(group: usize, payload: &[u8]) -> Vec<u8> {
            let mut section = Vec::new();
            for index in 0..5 {
                section.extend(u64::from(index == group).to_le_bytes());
                if index == group {
                    section.extend(u64::try_from(payload.len()).unwrap().to_le_bytes());
                    section.extend(payload);
                }
            }
            section.push(0);
            section
        }
        let validate = |bytes: &[u8]| {
            super::validate_plateau_state(
                bytes,
                ScalarEncoding::U64,
                ScalarEncoding::F32,
                &mut RunningBudget::new(LIMITS),
            )
        };
        let mut forward = vec![0_u8];
        forward.extend(1_u64.to_le_bytes());
        forward.extend(7_u32.to_le_bytes());
        let mut back = Vec::from(7_u32.to_le_bytes());
        back.push(0);
        let records = [(1, vec![0_u8; 9], 0), (2, forward, 0), (3, back.clone(), 4), (4, back, 4)];
        for (group, payload, tag_offset) in records {
            assert_eq!(
                validate(&section(group, &payload)),
                Ok(()),
                "valid contour group {group} was refused"
            );
            let mut trailing = payload.clone();
            trailing.push(0);
            assert_eq!(
                validate(&section(group, &trailing)),
                Err(CodecError::MalformedEnvelope),
                "contour group {group} accepted a trailing record byte"
            );
            let mut tag = payload;
            tag[tag_offset] = 2;
            assert_eq!(
                validate(&section(group, &tag)),
                Err(CodecError::MalformedTag),
                "contour group {group} accepted an endpoint tag"
            );
        }
        let mut short_members = vec![0_u8];
        short_members.extend(2_u64.to_le_bytes());
        short_members.extend(7_u32.to_le_bytes());
        assert_eq!(
            validate(&section(2, &short_members)),
            Err(CodecError::Truncated),
            "forward members exceeded their record"
        );
    }

    #[test]
    fn section_encoders_refuse_small_allowances() {
        let limits = CodecLimits::new(0, 0, FORMAT_DEPTH, 0);
        let gnodes = Arena::<GNode<u64, u64>>::new();
        let vnodes = Arena::<VNode<u64>>::new();
        let graph = checked_graph::<u64, u64, 8>(2, 3, None);
        assert_eq!(
            encode_arena_bookkeeping(&gnodes.physical(), limits),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            }),
            "arena writer bypassed the byte allowance"
        );
        assert_eq!(
            encode_g_records(&gnodes.physical(), limits),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            })
        );
        assert_eq!(
            encode_v_records(&vnodes.physical(), limits),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            })
        );
        assert_eq!(
            encode_numerical_evidence::<u64>(&graph.consistency_evidence, limits),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            })
        );
        assert_eq!(
            encode_repair_work(&graph.violations, limits),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Bytes
            })
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        assert_eq!(
            encode_plateau_state(&graph, limits),
            Err(CodecError::ResourceLimit {
                allowance: CodecAllowance::Items
            })
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        {
            let mut graph = graph;
            graph
                .pending_p_i4
                .push((GSlotPointer::from_index(7), BasisEdge(Endpoint::Value(0))));
            assert_eq!(
                encode_plateau_state(&graph, CodecLimits::new(1024, 0, FORMAT_DEPTH, 1024)),
                Err(CodecError::ResourceLimit {
                    allowance: CodecAllowance::Items
                }),
                "contour writer bypassed the item allowance"
            );
        }
    }
}
