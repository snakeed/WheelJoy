//! Read-only reader for the AC EVO Windows memory-mapped pages.
//!
//! The game creates three page-file mappings (`Local\acevo_pmf_{physics,graphics,static}`) and
//! we only ever map them with `FILE_MAP_READ`. Nothing in this module writes to the mapped
//! memory: see `AGENTS.md` §6 (shared memory is read-only).
//!
//! Two hazards drive the design:
//!
//! * **Torn reads.** The game updates the pages while we read them, so a copy can mix old and
//!   new fields. Pages carrying a `packet_id` are read with a sequence-check loop
//!   ([`ShmPage::read_consistent`]) which is *best effort*: after a bounded number of attempts
//!   it returns the last copy rather than blocking.
//! * **Short mappings.** A mapping may be smaller than the struct we expect (older game build,
//!   or a third-party stub created it first). The mapped region is measured with `VirtualQuery`
//!   and rejected as [`ShmError::TooSmall`] instead of being read past its end.

use core::marker::PhantomData;
use core::mem::size_of;
use core::ptr::NonNull;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE};
use windows_sys::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery,
};

use super::raw::{GraphicsPageNatural, GraphicsPagePacked4, HasPacketId, PhysicsPage, RawPage, StaticPage};

/// Names of the three mappings published by the game.
pub const PHYSICS_MAPPING: &str = "Local\\acevo_pmf_physics";
/// Graphics / HUD page mapping.
pub const GRAPHICS_MAPPING: &str = "Local\\acevo_pmf_graphics";
/// Static session metadata mapping.
pub const STATIC_MAPPING: &str = "Local\\acevo_pmf_static";

/// Maximum number of copies attempted by [`ShmPage::read_consistent`].
const CONSISTENT_READ_ATTEMPTS: usize = 4;

/// Errors returned while opening or reading a shared-memory page.
#[derive(Debug, thiserror::Error)]
pub enum ShmError {
    /// The mapping does not exist, which normally means the game is not running.
    #[error("AC EVO shared-memory mapping not found (is the game running?)")]
    NotRunning,
    /// The mapped region is smaller than the expected structure.
    #[error("AC EVO shared-memory region is smaller than the expected structure")]
    TooSmall,
    /// Any other Win32 failure, carrying the raw `GetLastError` code.
    #[error("Win32 error {0}")]
    Os(u32),
}

/// A read-only view of one memory-mapped page-file region.
///
/// `T` is the expected structure and must implement the sealed [`RawPage`] trait (a plain-old-data
/// mirror for which every bit pattern is valid): [`Self::read`] bit-copies it out of the game's
/// memory. `T` is `u8` when the region hosts several layouts (see [`GraphicsPage`]).
///
/// Types that are not raw pages are rejected at compile time:
///
/// ```compile_fail,E0277
/// let _ = wheeljoy_telemetry::acevo::shm::ShmPage::<bool>::open("wheeljoy_doctest");
/// ```
///
/// ```no_run
/// let _ = wheeljoy_telemetry::acevo::shm::ShmPage::<u8>::open("wheeljoy_doctest");
/// ```
pub struct ShmPage<T: RawPage> {
    /// Mapping handle returned by `OpenFileMappingW`.
    handle: HANDLE,
    /// Base address of the mapped view, valid until `Drop`.
    base: NonNull<u8>,
    /// Size of the mapped region in bytes, as reported by `VirtualQuery`.
    view_size: usize,
    /// `T` is never stored inline; it only names the expected layout.
    _layout: PhantomData<T>,
}

impl<T: RawPage> ShmPage<T> {
    /// Opens `name` and verifies that the region is at least `size_of::<T>()` bytes.
    ///
    /// Returns [`ShmError::NotRunning`] when the mapping does not exist.
    pub fn open(name: &str) -> Result<Self, ShmError> {
        Self::open_sized(name, size_of::<T>())
    }

    /// Opens `name` and verifies that the region is at least `min_size` bytes.
    ///
    /// This is the entry point used when `T` is `[u8]` and the required size is decided by the
    /// caller, such as the two graphics-page layouts.
    fn open_sized(name: &str, min_size: usize) -> Result<Self, ShmError> {
        let wide_name = to_wide_string(name);
        // SAFETY: `wide_name` is a NUL-terminated UTF-16 buffer that outlives this call, which is
        // exactly what `OpenFileMappingW` requires. `FILE_MAP_READ` requests read-only access, so
        // this can never create a writable view of the game's memory.
        let handle = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, wide_name.as_ptr()) };
        if handle.is_null() {
            // SAFETY: `GetLastError` takes no arguments and has no preconditions; it reads the
            // calling thread's last-error value.
            return Err(match unsafe { GetLastError() } {
                ERROR_FILE_NOT_FOUND => ShmError::NotRunning,
                code => ShmError::Os(code),
            });
        }

        // SAFETY: `handle` is a live mapping handle owned by this function; a zero offset and a
        // zero byte count ask Windows for the entire mapping starting at offset 0. The resulting
        // view is read-only because the handle was opened with `FILE_MAP_READ`.
        let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0) };
        if view.Value.is_null() {
            // SAFETY: `GetLastError` has no preconditions. The handle is closed immediately
            // afterwards because this call takes ownership of it.
            let code = unsafe { GetLastError() };
            // SAFETY: `handle` was opened above and is non-null; nothing else uses it.
            unsafe { CloseHandle(handle) };
            return Err(ShmError::Os(code));
        }

        // SAFETY: `NonNull::new_unchecked` is safe because the null case was just handled.
        let base = unsafe { NonNull::new_unchecked(view.Value.cast::<u8>()) };

        // SAFETY: `MEMORY_BASIC_INFORMATION` is a plain C struct of pointers and integers; the
        // all-zero bit pattern is valid for every field and `VirtualQuery` overwrites it.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { core::mem::zeroed() };
        // SAFETY: `info` is a valid, writable `MEMORY_BASIC_INFORMATION` and `size_of_val` reports
        // its exact size, which is what `VirtualQuery` expects. `base` points inside the mapped
        // view, so the query targets mapped memory.
        let written = unsafe {
            VirtualQuery(
                base.as_ptr().cast::<core::ffi::c_void>(),
                &raw mut info,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if written == 0 {
            // SAFETY: `GetLastError` has no preconditions.
            let code = unsafe { GetLastError() };
            // SAFETY: both resources were created above and are released exactly once.
            unsafe {
                UnmapViewOfFile(view);
                CloseHandle(handle);
            }
            return Err(ShmError::Os(code));
        }

        if info.RegionSize < min_size {
            // SAFETY: both resources were created above and are released exactly once.
            unsafe {
                UnmapViewOfFile(view);
                CloseHandle(handle);
            }
            return Err(ShmError::TooSmall);
        }

        Ok(Self {
            handle,
            base,
            view_size: info.RegionSize,
            _layout: PhantomData,
        })
    }

    /// Base address of the mapped region.
    pub fn base(&self) -> *const u8 {
        self.base.as_ptr()
    }

    /// Size of the mapped region in bytes.
    pub fn len(&self) -> usize {
        self.view_size
    }

    /// Returns `true` when the region is empty. A mapped file is never empty in practice.
    pub fn is_empty(&self) -> bool {
        self.view_size == 0
    }

    /// Copies the region into a `T`, without any consistency check.
    ///
    /// The region is guaranteed to hold at least `size_of::<T>()` bytes by [`Self::open`]. The
    /// copy is unaligned because a packed layout may not be aligned for `T`.
    pub fn read(&self) -> T {
        // SAFETY: `open` verified that the region is at least `size_of::<T>()` bytes, so the read
        // stays inside the view. `read_unaligned` imposes no alignment requirement, and
        // `T: RawPage` guarantees that any bit pattern is a valid `T`. The source is only read.
        unsafe { core::ptr::read_unaligned(self.base.as_ptr().cast::<T>()) }
    }

    /// Copies the first `min(out.len(), self.len())` bytes of the mapping into `out`, returning
    /// how many bytes were copied.
    ///
    /// This is how pages **with padding** (`StaticPage`, `GraphicsPageNatural`) are recorded: the
    /// bytes come straight from the mapped memory, which is always initialised, instead of from
    /// the byte image of a typed copy, whose padding bytes would be uninitialised.
    pub fn read_bytes_into(&self, out: &mut [u8]) -> usize {
        let len = out.len().min(self.view_size);
        // SAFETY: `len <= view_size`, so the source range lies inside the mapped view, and
        // `len <= out.len()`, so the destination range lies inside `out`. The mapping is a
        // separate allocation from `out`, so the ranges cannot overlap. The source is only read.
        unsafe { core::ptr::copy_nonoverlapping(self.base.as_ptr(), out.as_mut_ptr(), len) };
        len
    }
}

impl<T: HasPacketId + RawPage> ShmPage<T> {
    /// Copies the region into a `T`, retrying until the `packet_id` is stable.
    ///
    /// This is **best effort**: at most [`CONSISTENT_READ_ATTEMPTS`] copies are made, and the
    /// last one is returned even if the game kept updating the page throughout. Retrying forever
    /// is not an option because the page is written at frame/step rate.
    ///
    /// The check detects a write that happens *between the two `packet_id` reads*. A write racing
    /// the copy itself can still slip through, and the game may wrap or reuse a `packet_id`;
    /// callers must not treat the result as a transaction.
    pub fn read_consistent(&self) -> T {
        let mut copies = 0;
        loop {
            let before = self.packet_id_field();
            let value = self.read();
            let after = self.packet_id_field();
            copies += 1;
            if before == after || copies >= CONSISTENT_READ_ATTEMPTS {
                return value;
            }
        }
    }

    /// Reads `T`'s `packet_id` field straight from the page, without copying the whole structure.
    fn packet_id_field(&self) -> i32 {
        // SAFETY: `open` verified the region holds at least `size_of::<T>()` bytes and
        // `offset_of!(T, packet_id) == 0` is asserted at compile time for every implementor of
        // `HasPacketId`, so four bytes at the base address are in bounds. `read_unaligned` needs
        // no alignment; the page is only read.
        unsafe { core::ptr::read_unaligned(self.base.as_ptr().cast::<i32>()) }
    }
}

impl<T: RawPage> Drop for ShmPage<T> {
    fn drop(&mut self) {
        // SAFETY: both resources were created by `open_sized` and are released exactly once here.
        // `base` is the same pointer that `UnmapViewOfFile` returned a view for.
        unsafe {
            UnmapViewOfFile(windows_sys::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.base.as_ptr().cast::<core::ffi::c_void>(),
            });
            CloseHandle(self.handle);
        }
    }
}

impl<T: RawPage> core::fmt::Debug for ShmPage<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ShmPage")
            .field("base", &self.base.as_ptr())
            .field("view_size", &self.view_size)
            .field("layout", &core::any::type_name::<T>())
            .finish()
    }
}

/// The graphics page, which has two candidate layouts.
///
/// Because `#pragma pack(4)` is ambiguous in the sources (see `docs/acevo_shared_memory_layout.md`),
/// the raw bytes are kept and both [`GraphicsPageNatural`] and [`GraphicsPagePacked4`] are offered.
/// The caller decides which one yields plausible values (`status ∈ 0..=3`, readable `car_model`,
/// `npos ∈ [0, 1]`).
#[derive(Debug)]
pub struct GraphicsPage {
    /// Raw bytes of the mapping; `u8` because the layout is not yet decided.
    page: ShmPage<u8>,
}

impl GraphicsPage {
    /// The larger of the two graphics layouts.
    const MIN_SIZE: usize = max_usize(size_of::<GraphicsPageNatural>(), size_of::<GraphicsPagePacked4>());

    /// Opens the graphics mapping and verifies it can hold either layout.
    pub fn open() -> Result<Self, ShmError> {
        Ok(Self {
            page: ShmPage::open_sized(GRAPHICS_MAPPING, Self::MIN_SIZE)?,
        })
    }

    /// Reads the raw `packet_id` (the first four bytes of the page, which both layouts agree on).
    pub fn packet_id(&self) -> i32 {
        // SAFETY: `open` verified the region is at least `MIN_SIZE` bytes, and `MIN_SIZE` is far
        // larger than four; `read_unaligned` needs no alignment. Read-only.
        unsafe { core::ptr::read_unaligned(self.page.base().cast::<i32>()) }
    }

    /// Interprets the page with natural C alignment.
    pub fn natural(&self) -> GraphicsPageNatural {
        // SAFETY: the region holds at least `MIN_SIZE >= size_of::<GraphicsPageNatural>()` bytes,
        // so the read stays inside the view. The bytes originate from the game's page; the raw
        // mirror admits any bit pattern and the read copies before interpreting.
        unsafe { core::ptr::read_unaligned(self.page.base().cast::<GraphicsPageNatural>()) }
    }

    /// Interprets the page with `#pragma pack(4)`.
    pub fn packed4(&self) -> GraphicsPagePacked4 {
        // SAFETY: the region holds at least `MIN_SIZE >= size_of::<GraphicsPagePacked4>()` bytes,
        // so the read stays inside the view. `read_unaligned` handles the 4-byte alignment of the
        // packed layout regardless of the mapping's own alignment.
        unsafe { core::ptr::read_unaligned(self.page.base().cast::<GraphicsPagePacked4>()) }
    }

    /// Natural-alignment copy with a best-effort `packet_id` consistency check.
    ///
    /// See [`ShmPage::read_consistent`] for the caveats.
    pub fn natural_consistent(&self) -> GraphicsPageNatural {
        consistent_copy(|| self.packet_id(), || self.natural())
    }

    /// `packed(4)` copy with a best-effort `packet_id` consistency check.
    ///
    /// See [`ShmPage::read_consistent`] for the caveats.
    pub fn packed4_consistent(&self) -> GraphicsPagePacked4 {
        consistent_copy(|| self.packet_id(), || self.packed4())
    }

    /// Copies the page's raw bytes into `out` (see [`ShmPage::read_bytes_into`]) with the same
    /// best-effort `packet_id` consistency check; returns how many bytes were copied.
    pub fn read_bytes_into_consistent(&self, out: &mut [u8]) -> usize {
        let mut copies = 0;
        loop {
            let before = self.packet_id();
            let len = self.page.read_bytes_into(out);
            let after = self.packet_id();
            copies += 1;
            if before == after || copies >= CONSISTENT_READ_ATTEMPTS {
                return len;
            }
        }
    }
}

/// Bounded stability loop shared by the two graphics layouts.
///
/// Both layouts agree on where `packet_id` lives (the first four bytes), so a single reader
/// serves them. See [`ShmPage::read_consistent`] for why the loop is bounded and best effort.
fn consistent_copy<T: HasPacketId>(mut packet_id: impl FnMut() -> i32, mut copy: impl FnMut() -> T) -> T {
    let mut copies = 0;
    loop {
        let before = packet_id();
        let value = copy();
        let after = packet_id();
        copies += 1;
        if before == after || copies >= CONSISTENT_READ_ATTEMPTS {
            return value;
        }
    }
}

/// The three AC EVO pages, opened together.
///
/// Opening the facade twice is legal but pointless; each instance holds its own mapping handles.
#[derive(Debug)]
pub struct AcEvoShm {
    /// Physics page, updated every simulation step.
    physics: ShmPage<PhysicsPage>,
    /// Graphics / HUD page with two candidate layouts.
    graphics: GraphicsPage,
    /// Static session metadata, written once per session.
    statics: ShmPage<StaticPage>,
}

impl AcEvoShm {
    /// Opens all three mappings, read-only.
    ///
    /// Returns [`ShmError::NotRunning`] when the game is closed. If only some mappings exist, the
    /// error from the first missing one is returned and any already-opened mappings are released.
    pub fn open() -> Result<Self, ShmError> {
        let physics = ShmPage::<PhysicsPage>::open(PHYSICS_MAPPING)?;
        let graphics = GraphicsPage::open()?;
        let statics = ShmPage::<StaticPage>::open(STATIC_MAPPING)?;
        Ok(Self {
            physics,
            graphics,
            statics,
        })
    }

    /// Latest physics page, using the best-effort consistency check.
    pub fn physics(&self) -> PhysicsPage {
        self.physics.read_consistent()
    }

    /// Current static page (written once per session, so no consistency check is needed).
    pub fn statics(&self) -> StaticPage {
        self.statics.read()
    }

    /// Raw bytes of the static page, copied straight from the mapping (see
    /// [`ShmPage::read_bytes_into`]); returns how many bytes were copied.
    pub fn statics_bytes_into(&self, out: &mut [u8]) -> usize {
        self.statics.read_bytes_into(out)
    }

    /// Graphics page interpreted with natural C alignment.
    pub fn graphics_natural(&self) -> GraphicsPageNatural {
        self.graphics.natural_consistent()
    }

    /// Graphics page interpreted with `#pragma pack(4)`.
    pub fn graphics_packed4(&self) -> GraphicsPagePacked4 {
        self.graphics.packed4_consistent()
    }

    /// The graphics page, for callers that want to compare both layouts.
    pub fn graphics(&self) -> &GraphicsPage {
        &self.graphics
    }
}

/// Converts a mapping name into a NUL-terminated UTF-16 buffer.
fn to_wide_string(name: &str) -> Vec<u16> {
    name.encode_utf16().chain(core::iter::once(0)).collect()
}

/// `core::cmp::max` for `usize` in a `const` context.
const fn max_usize(left: usize, right: usize) -> usize {
    if left > right { left } else { right }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acevo::raw::GraphicsView;

    /// The game is expected to be closed while the suite runs, so opening must fail cleanly with
    /// `NotRunning` rather than panicking or blocking. Skips itself if the game is open.
    #[test]
    fn open_fails_cleanly_when_the_game_is_closed() {
        match AcEvoShm::open() {
            Err(ShmError::NotRunning) => {}
            Err(other) => panic!("expected NotRunning, got {other:?}"),
            // The game being open is a legitimate state (the user may be running the live
            // test): there is nothing to assert then, so skip instead of failing the suite.
            Ok(_) => eprintln!("AC EVO is running; skipping the closed-game check"),
        }
    }

    /// Manual check against a running game:
    /// `cargo test -p wheeljoy-telemetry -- --ignored --nocapture`
    #[test]
    #[ignore = "requires the AC EVO game running with a session loaded"]
    fn reads_live_game() {
        let shm = AcEvoShm::open().expect("open the three AC EVO mappings");
        let physics = shm.physics();
        let statics = shm.statics();
        let graphics = shm.graphics_natural();

        println!("physics.packet_id = {}", physics.packet_id);
        println!("physics.speed_kmh = {}", physics.speed_kmh);
        println!(
            "static.track      = {:?}",
            super::super::text::c_str(&statics.track)
        );
        println!("graphics.status   = {}", graphics.status());
    }
}
