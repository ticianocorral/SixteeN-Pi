//! Hand-written bindings for the rcheevos disc-hashing subset (`rc_hash.h`)
//! the PSX hash uses. The `rc_client` side lives in `client.rs`, behind a C
//! shim that only passes numbers and strings.
#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, c_uint, c_void};

// --- rhash (disc hashing; include/rc_hash.h) -------------------------------

/// `RC_CONSOLE_PLAYSTATION` — the console id the RA server hashes PSX discs
/// against (`include/rc_consoles.h`).
pub const RC_CONSOLE_PLAYSTATION: c_uint = 12;

/// The hash buffer `rc_hash_*` writes into: 32 hex chars + NUL.
pub const RC_HASH_SIZE: usize = 33;

pub type rc_hash_open_track_fn =
    unsafe extern "C" fn(path: *const c_char, track: c_uint) -> *mut c_void;
pub type rc_hash_read_sector_fn = unsafe extern "C" fn(
    track_handle: *mut c_void,
    sector: c_uint,
    buffer: *mut c_void,
    requested_bytes: usize,
) -> usize;
pub type rc_hash_close_track_fn = unsafe extern "C" fn(track_handle: *mut c_void);
pub type rc_hash_first_track_sector_fn = unsafe extern "C" fn(track_handle: *mut c_void) -> c_uint;
pub type rc_hash_open_track_iterator_fn = unsafe extern "C" fn(
    path: *const c_char,
    track: c_uint,
    iterator: *const c_void,
) -> *mut c_void;

/// `struct rc_hash_cdreader` — field order is the ABI.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct rc_hash_cdreader_t {
    pub open_track: Option<rc_hash_open_track_fn>,
    pub read_sector: Option<rc_hash_read_sector_fn>,
    pub close_track: Option<rc_hash_close_track_fn>,
    pub first_track_sector: Option<rc_hash_first_track_sector_fn>,
    pub open_track_iterator: Option<rc_hash_open_track_iterator_fn>,
}

pub type rc_hash_message_callback_t = unsafe extern "C" fn(msg: *const c_char);

pub type rc_hash_open_file_fn = unsafe extern "C" fn(path: *const c_char) -> *mut c_void;
pub type rc_hash_seek_fn =
    unsafe extern "C" fn(file_handle: *mut c_void, offset: i64, origin: c_int);
pub type rc_hash_tell_fn = unsafe extern "C" fn(file_handle: *mut c_void) -> i64;
pub type rc_hash_read_fn = unsafe extern "C" fn(
    file_handle: *mut c_void,
    buffer: *mut c_void,
    requested_bytes: usize,
) -> usize;
pub type rc_hash_close_file_fn = unsafe extern "C" fn(file_handle: *mut c_void);

/// `struct rc_hash_filereader` — field order is the ABI.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct rc_hash_filereader_t {
    pub open: Option<rc_hash_open_file_fn>,
    pub seek: Option<rc_hash_seek_fn>,
    pub tell: Option<rc_hash_tell_fn>,
    pub read: Option<rc_hash_read_fn>,
    pub close: Option<rc_hash_close_file_fn>,
}

extern "C" {
    pub fn rc_hash_init_custom_filereader(reader: *const rc_hash_filereader_t);
    pub fn rc_hash_generate_from_file(
        hash: *mut c_char,
        console_id: c_uint,
        path: *const c_char,
    ) -> c_int;
    pub fn rc_hash_init_custom_cdreader(reader: *const rc_hash_cdreader_t);
    pub fn rc_hash_get_default_cdreader(cdreader: *mut rc_hash_cdreader_t);
    pub fn rc_hash_init_error_message_callback(callback: Option<rc_hash_message_callback_t>);
    pub fn rc_hash_init_verbose_message_callback(callback: Option<rc_hash_message_callback_t>);
}
