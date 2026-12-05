//! `.wjrec` telemetry recording container for AC EVO shared-memory dumps.
//!
//! A recording is a flat sequence of page snapshots taken from the game's memory-mapped files,
//! kept byte-exact so offline work (replay, algorithm calibration) sees exactly what the game
//! published. The container is deliberately dumb: no compression and no per-page schema beyond
//! the sizes in the header.
//!
//! # File layout (all integers little-endian)
//!
//! ## Header — fixed 30 bytes
//!
//! | offset | size | field                                                     |
//! |-------:|-----:|:------------------------------------------------------------|
//! |   0    |   6  | magic, `b"WJREC\0"`                                         |
//! |   6    |   2  | format version, currently [`VERSION`] (`1`)                 |
//! |   8    |   2  | reserved, written as `0`                                    |
//! |  10    |   8  | `unix_ms`: wall-clock start timestamp (ms since Unix epoch) |
//! |  18    |   4  | `physics_size`: `size_of::<PhysicsPage>()`                  |
//! |  22    |   4  | `graphics_size`: size of the recorded graphics layout       |
//! |  26    |   4  | `static_size`: `size_of::<StaticPage>()`                    |
//!
//! ## Records — repeated until EOF
//!
//! | size | field                                                   |
//! |-----:|:--------------------------------------------------------|
//! |   1  | `record_type`: 1 = physics, 2 = graphics, 3 = static      |
//! |   8  | `ns_since_start`: nanoseconds since the recording start   |
//! |   4  | `len`: byte length of `data`                             |
//! |  len | `data`: raw page bytes                                  |
//!
//! `graphics_size` tells a reader which graphics layout the file holds (`4904` = natural
//! alignment, `4900` = `#pragma pack(4)`); see [`crate::acevo::raw`].
//!
//! The writer serialises pages as their in-memory byte image on purpose: the recording must not
//! depend on the game's fields being re-transcribed, only on the raw layer matching the game.

use core::mem::size_of;
use std::io::{self, BufWriter, Read, Write};

use crate::acevo::{GraphicsPageNatural, PhysicsPage, StaticPage};

/// Magic at the start of every recording: `WJREC` followed by a NUL byte.
pub const MAGIC: [u8; 6] = *b"WJREC\0";
/// Container format version written by this build.
pub const VERSION: u16 = 1;
/// Size of the fixed header in bytes.
pub const HEADER_SIZE: usize = 30;

/// Record type for a physics-page snapshot.
pub const RECORD_TYPE_PHYSICS: u8 = 1;
/// Record type for a graphics-page snapshot.
pub const RECORD_TYPE_GRAPHICS: u8 = 2;
/// Record type for a static-page snapshot.
pub const RECORD_TYPE_STATIC: u8 = 3;

/// Buffer size used by [`RecordingWriter`]: big enough that a 1 kHz loop never touches the disk.
const WRITE_BUFFER_CAPACITY: usize = 1024 * 1024;

/// Upper bound accepted for a single record, so a corrupt file cannot request a huge allocation.
const MAX_RECORD_LEN: u32 = 16 * 1024 * 1024;

/// Header of a `.wjrec` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingHeader {
    /// Container format version (see [`VERSION`]).
    pub version: u16,
    /// Wall-clock start timestamp in milliseconds since the Unix epoch.
    pub unix_ms: u64,
    /// `size_of::<PhysicsPage>()` at the time of writing.
    pub physics_size: u32,
    /// Size of the graphics layout that was recorded.
    pub graphics_size: u32,
    /// `size_of::<StaticPage>()` at the time of writing.
    pub static_size: u32,
}

/// One record read back from a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// `1` = physics, `2` = graphics, `3` = static.
    pub record_type: u8,
    /// Nanoseconds since the start of the recording.
    pub ns_since_start: u64,
    /// Raw page bytes; length is given by the record header.
    pub data: Vec<u8>,
}

/// Errors returned while writing or reading a recording.
#[derive(Debug, thiserror::Error)]
pub enum RecordingError {
    /// The file does not start with [`MAGIC`].
    #[error("not a WheelJoy recording (bad magic)")]
    BadMagic,
    /// The file was written by a different container version.
    #[error("unsupported recording version {found} (this build reads version {expected})")]
    UnsupportedVersion {
        /// Version found in the file.
        found: u16,
        /// Version this build understands.
        expected: u16,
    },
    /// Any I/O failure, including a truncated file.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Writes `.wjrec` records through a large [`BufWriter`].
#[derive(Debug)]
pub struct RecordingWriter<W: Write> {
    /// Buffered sink; flushed by [`Self::finish`].
    inner: BufWriter<W>,
    /// Number of records accepted so far.
    records_written: u64,
}

impl<W: Write> RecordingWriter<W> {
    /// Wraps `inner` and writes the file header.
    ///
    /// `graphics_size` must be the size of the graphics layout the caller is going to write
    /// (natural or `packed(4)`); it is stored so a reader can pick the right struct.
    pub fn new(
        inner: W,
        unix_ms: u64,
        physics_size: u32,
        graphics_size: u32,
        static_size: u32,
    ) -> Result<Self, RecordingError> {
        let mut inner = BufWriter::with_capacity(WRITE_BUFFER_CAPACITY, inner);
        inner.write_all(&MAGIC)?;
        inner.write_all(&VERSION.to_le_bytes())?;
        inner.write_all(&0u16.to_le_bytes())?;
        inner.write_all(&unix_ms.to_le_bytes())?;
        inner.write_all(&physics_size.to_le_bytes())?;
        inner.write_all(&graphics_size.to_le_bytes())?;
        inner.write_all(&static_size.to_le_bytes())?;
        Ok(Self {
            inner,
            records_written: 0,
        })
    }

    /// Appends one record with an opaque payload.
    pub fn write_record(
        &mut self,
        record_type: u8,
        ns_since_start: u64,
        data: &[u8],
    ) -> Result<(), RecordingError> {
        let len = u32::try_from(data.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "record payload does not fit in a u32 length",
            )
        })?;
        self.inner.write_all(&[record_type])?;
        self.inner.write_all(&ns_since_start.to_le_bytes())?;
        self.inner.write_all(&len.to_le_bytes())?;
        self.inner.write_all(data)?;
        self.records_written += 1;
        Ok(())
    }

    /// Writes a physics-page snapshot (record type [`RECORD_TYPE_PHYSICS`]).
    pub fn write_physics(&mut self, page: &PhysicsPage, ns_since_start: u64) -> Result<(), RecordingError> {
        self.write_page(RECORD_TYPE_PHYSICS, ns_since_start, page)
    }

    /// Writes a static-page snapshot (record type [`RECORD_TYPE_STATIC`]).
    pub fn write_static(&mut self, page: &StaticPage, ns_since_start: u64) -> Result<(), RecordingError> {
        self.write_page(RECORD_TYPE_STATIC, ns_since_start, page)
    }

    /// Writes a natural-alignment graphics-page snapshot.
    ///
    /// The `packed(4)` variant is written through [`Self::write_page`] with
    /// [`RECORD_TYPE_GRAPHICS`], because holding a reference to that struct is only legal for the
    /// whole value, not for its fields.
    pub fn write_graphics(
        &mut self,
        page: &GraphicsPageNatural,
        ns_since_start: u64,
    ) -> Result<(), RecordingError> {
        self.write_page(RECORD_TYPE_GRAPHICS, ns_since_start, page)
    }

    /// Writes the byte image of any plain-old-data page under `record_type`.
    ///
    /// The caller is responsible for keeping `record_type` consistent with the header's
    /// `graphics_size`.
    pub fn write_page<T: Copy>(
        &mut self,
        record_type: u8,
        ns_since_start: u64,
        page: &T,
    ) -> Result<(), RecordingError> {
        self.write_record(record_type, ns_since_start, page_bytes(page))
    }

    /// Flushes the buffer and returns how many records were written.
    pub fn finish(mut self) -> Result<u64, RecordingError> {
        self.inner.flush()?;
        Ok(self.records_written)
    }

    /// Number of records accepted so far, without flushing.
    pub fn records_written(&self) -> u64 {
        self.records_written
    }
}

/// Views a plain-old-data value as its byte image.
///
/// # Safety
///
/// This is sound for the types it is used with — the `#[repr(C)]` shared-memory pages — because
/// every byte, padding included, is initialised: the values come either from
/// `read_unaligned` of the game's mapped page or from a zeroed aggregate. The returned slice
/// borrows the value read-only; `T: Copy` guarantees no destructor can observe the duplicate.
fn page_bytes<T: Copy>(page: &T) -> &[u8] {
    // SAFETY: see the function contract: `T` is a plain-old-data mirror whose bytes (padding
    // included) are all initialised, `size_of::<T>()` bytes are in bounds of the value, and
    // `u8` requires no alignment beyond 1. The slice is read-only and lives no longer than
    // `page`.
    unsafe { core::slice::from_raw_parts((page as *const T).cast::<u8>(), size_of::<T>()) }
}

/// Reads `.wjrec` records as an iterator.
#[derive(Debug)]
pub struct RecordingReader<R: Read> {
    /// Source of the records, positioned after the header.
    inner: R,
    /// Validated header.
    header: RecordingHeader,
    /// Set once EOF or a read error has been reported.
    done: bool,
}

impl<R: Read> RecordingReader<R> {
    /// Reads and validates the header, leaving the reader positioned at the first record.
    pub fn new(inner: R) -> Result<Self, RecordingError> {
        let mut inner = inner;
        let magic = read_array::<6, _>(&mut inner)?;
        if magic != MAGIC {
            return Err(RecordingError::BadMagic);
        }
        let version = u16::from_le_bytes(read_array::<2, _>(&mut inner)?);
        if version != VERSION {
            return Err(RecordingError::UnsupportedVersion {
                found: version,
                expected: VERSION,
            });
        }
        // Reserved, currently unused.
        let _reserved = read_array::<2, _>(&mut inner)?;
        let unix_ms = u64::from_le_bytes(read_array::<8, _>(&mut inner)?);
        let physics_size = u32::from_le_bytes(read_array::<4, _>(&mut inner)?);
        let graphics_size = u32::from_le_bytes(read_array::<4, _>(&mut inner)?);
        let static_size = u32::from_le_bytes(read_array::<4, _>(&mut inner)?);
        Ok(Self {
            inner,
            header: RecordingHeader {
                version,
                unix_ms,
                physics_size,
                graphics_size,
                static_size,
            },
            done: false,
        })
    }

    /// Header of the recording.
    pub fn header(&self) -> &RecordingHeader {
        &self.header
    }
}

impl<R: Read> Iterator for RecordingReader<R> {
    type Item = io::Result<Record>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let mut record_type = [0u8; 1];
        match self.inner.read_exact(&mut record_type) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                // A clean end of file between records is the normal termination.
                self.done = true;
                return None;
            }
            Err(error) => {
                self.done = true;
                return Some(Err(error));
            }
        }
        let record = read_record(&mut self.inner, record_type[0]);
        match record {
            Ok(record) => Some(Ok(record)),
            Err(error) => {
                self.done = true;
                Some(Err(error))
            }
        }
    }
}

/// Reads one record body after its type byte.
fn read_record<R: Read>(inner: &mut R, record_type: u8) -> io::Result<Record> {
    let ns_since_start = u64::from_le_bytes(read_array::<8, _>(inner)?);
    let len = u32::from_le_bytes(read_array::<4, _>(inner)?);
    if len > MAX_RECORD_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("record payload of {len} bytes exceeds the {MAX_RECORD_LEN}-byte limit"),
        ));
    }
    let mut data = vec![0u8; len as usize];
    inner.read_exact(&mut data)?;
    Ok(Record {
        record_type,
        ns_since_start,
        data,
    })
}

/// Reads exactly `N` bytes, reporting a truncated file as [`io::ErrorKind::UnexpectedEof`].
fn read_array<const N: usize, R: Read>(inner: &mut R) -> io::Result<[u8; N]> {
    let mut buffer = [0u8; N];
    inner.read_exact(&mut buffer)?;
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    /// Serialises records into a buffer and returns it with the writer's record count.
    fn build_recording() -> (Vec<u8>, u64) {
        let mut sink = Vec::new();
        let count = {
            let mut writer = RecordingWriter::new(&mut sink, 1_700_000_000_123, 800, 4904, 208)
                .expect("write the header into a Vec");
            writer
                .write_record(RECORD_TYPE_STATIC, 0, &[0xAA, 0xBB, 0xCC])
                .expect("write a static record");
            writer
                .write_record(RECORD_TYPE_PHYSICS, 1_000, &[1, 2, 3, 4, 5])
                .expect("write a physics record");
            writer
                .write_record(RECORD_TYPE_GRAPHICS, 2_500, &[9; 7])
                .expect("write a graphics record");
            writer.finish().expect("flush the recording")
        };
        (sink, count)
    }

    #[test]
    fn round_trip_preserves_header_and_records() {
        let (bytes, count) = build_recording();
        assert_eq!(count, 3);

        let reader = RecordingReader::new(Cursor::new(bytes)).expect("read the written header");
        assert_eq!(
            *reader.header(),
            RecordingHeader {
                version: VERSION,
                unix_ms: 1_700_000_000_123,
                physics_size: 800,
                graphics_size: 4904,
                static_size: 208,
            }
        );

        let records: Vec<Record> = reader
            .collect::<io::Result<Vec<_>>>()
            .expect("read all records back");
        assert_eq!(
            records,
            vec![
                Record {
                    record_type: RECORD_TYPE_STATIC,
                    ns_since_start: 0,
                    data: vec![0xAA, 0xBB, 0xCC],
                },
                Record {
                    record_type: RECORD_TYPE_PHYSICS,
                    ns_since_start: 1_000,
                    data: vec![1, 2, 3, 4, 5],
                },
                Record {
                    record_type: RECORD_TYPE_GRAPHICS,
                    ns_since_start: 2_500,
                    data: vec![9; 7],
                },
            ]
        );
    }

    #[test]
    fn header_is_little_endian_at_documented_offsets() {
        let (bytes, _) = build_recording();

        assert_eq!(&bytes[0..6], b"WJREC\0");
        assert_eq!(bytes[6..8], VERSION.to_le_bytes());
        assert_eq!(bytes[8..10], [0, 0]);
        assert_eq!(bytes[10..18], 1_700_000_000_123u64.to_le_bytes());
        assert_eq!(bytes[18..22], 800u32.to_le_bytes());
        assert_eq!(bytes[22..26], 4904u32.to_le_bytes());
        assert_eq!(bytes[26..30], 208u32.to_le_bytes());
        assert_eq!(
            bytes.len(),
            HEADER_SIZE + (1 + 8 + 4 + 3) + (1 + 8 + 4 + 5) + (1 + 8 + 4 + 7)
        );

        // First record: type byte at the header size, then the little-endian timestamp.
        assert_eq!(bytes[HEADER_SIZE], RECORD_TYPE_STATIC);
        assert_eq!(bytes[HEADER_SIZE + 1..HEADER_SIZE + 9], 0u64.to_le_bytes());
        assert_eq!(bytes[HEADER_SIZE + 9..HEADER_SIZE + 13], 3u32.to_le_bytes());
    }

    #[test]
    fn rejects_bad_magic() {
        let mut bytes = vec![0u8; HEADER_SIZE];
        bytes[0..6].copy_from_slice(b"WJRXC\0");
        match RecordingReader::new(Cursor::new(bytes)) {
            Err(RecordingError::BadMagic) => {}
            other => panic!("expected BadMagic, got {other:?}"),
        }
    }

    #[test]
    fn rejects_unsupported_version() {
        let mut bytes = vec![0u8; HEADER_SIZE];
        bytes[0..6].copy_from_slice(&MAGIC);
        bytes[6..8].copy_from_slice(&2u16.to_le_bytes());
        match RecordingReader::new(Cursor::new(bytes)) {
            Err(RecordingError::UnsupportedVersion {
                found: 2,
                expected: VERSION,
            }) => {}
            other => panic!("expected UnsupportedVersion, got {other:?}"),
        }
    }

    #[test]
    fn typed_helpers_write_the_page_byte_image() {
        // SAFETY: `PhysicsPage` is a `#[repr(C)]` aggregate of integers, floats and arrays of
        // them; the all-zero bit pattern is a valid value for every field.
        let mut page: PhysicsPage = unsafe { core::mem::zeroed() };
        page.packet_id = 7;
        page.speed_kmh = 12.5;

        let mut sink = Vec::new();
        {
            let mut writer =
                RecordingWriter::new(&mut sink, 0, 800, 4904, 208).expect("write the header into a Vec");
            writer.write_physics(&page, 42).expect("write the physics page");
            writer
                .write_graphics(
                    // SAFETY: `GraphicsPageNatural` is the same kind of plain-old-data mirror.
                    &unsafe { core::mem::zeroed() },
                    43,
                )
                .expect("write the graphics page");
            writer.finish().expect("flush the recording");
        }

        let mut records = RecordingReader::new(Cursor::new(sink))
            .expect("read the written header")
            .collect::<io::Result<Vec<_>>>()
            .expect("read all records back");
        assert_eq!(records.len(), 2);
        let physics = records.remove(0);
        assert_eq!(physics.record_type, RECORD_TYPE_PHYSICS);
        assert_eq!(physics.ns_since_start, 42);
        assert_eq!(physics.data.len(), size_of::<PhysicsPage>());
        assert_eq!(
            i32::from_le_bytes([physics.data[0], physics.data[1], physics.data[2], physics.data[3],]),
            7
        );
        let graphics = records.remove(0);
        assert_eq!(graphics.record_type, RECORD_TYPE_GRAPHICS);
        assert_eq!(graphics.data.len(), size_of::<GraphicsPageNatural>());
    }

    #[test]
    fn rejects_a_record_larger_than_the_limit() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&0u64.to_le_bytes());
        bytes.extend_from_slice(&800u32.to_le_bytes());
        bytes.extend_from_slice(&4904u32.to_le_bytes());
        bytes.extend_from_slice(&208u32.to_le_bytes());
        bytes.push(RECORD_TYPE_PHYSICS);
        bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(&(MAX_RECORD_LEN + 1).to_le_bytes());

        let mut reader = RecordingReader::new(Cursor::new(bytes)).expect("valid header");
        match reader.next() {
            Some(Err(error)) => assert_eq!(error.kind(), io::ErrorKind::InvalidData),
            other => panic!("expected an InvalidData error, got {other:?}"),
        }
        // Once a record fails, the iterator stops instead of looping on the same offset.
        assert!(reader.next().is_none());
    }

    #[test]
    fn truncated_header_is_an_io_error() {
        match RecordingReader::new(Cursor::new(b"WJREC\0".to_vec())) {
            Err(RecordingError::Io(error)) => {
                assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
            }
            other => panic!("expected an UnexpectedEof error, got {other:?}"),
        }
    }
}
