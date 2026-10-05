//! Fast directory walking via the macOS `getattrlistbulk(2)` syscall.
//!
//! A naive walk does one `readdir` + one `stat` *per file*; on a cache with
//! hundreds of thousands of files those syscalls dominate. `getattrlistbulk`
//! returns a batch of entries **with their sizes** in a single syscall, so we
//! pay roughly one syscall per ~hundreds of files. Recursion across
//! subdirectories is parallelised with rayon. Sizes are logical (data-fork
//! length, matching `stat`'s `st_size`), so totals stay consistent with the
//! rest of the app — nothing is cached.

use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

// Constants from <sys/attr.h> and <sys/vnode.h>.
const ATTR_BIT_MAP_COUNT: u16 = 5;
const ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;
const ATTR_CMN_NAME: u32 = 0x0000_0001;
const ATTR_CMN_OBJTYPE: u32 = 0x0000_0008;
const ATTR_CMN_MODTIME: u32 = 0x0000_0400;
const ATTR_CMN_FILEID: u32 = 0x0200_0000;
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
const ATTR_DIR_MOUNTSTATUS: u32 = 0x0000_0004;
const ATTR_FILE_LINKCOUNT: u32 = 0x0000_0001;
const ATTR_FILE_ALLOCSIZE: u32 = 0x0000_0004;
const ATTR_FILE_DATALENGTH: u32 = 0x0000_0200;
const DIR_MNTSTATUS_MNTPOINT: u32 = 0x0000_0001;
// With FSOPT_ATTR_CMN_EXTENDED, `forkattr` carries these extended common attributes.
const FSOPT_ATTR_CMN_EXTENDED: u64 = 0x0000_0020;
const ATTR_CMNEXT_CLONEID: u32 = 0x0000_0100;
const ATTR_CMNEXT_EXT_FLAGS: u32 = 0x0000_0200;
const EF_MAY_SHARE_BLOCKS: u64 = 0x0000_0001;
const READ_BUFFER_BYTES: usize = 128 * 1024;
const VREG: u32 = 1; // regular file
const VDIR: u32 = 2; // directory

#[repr(C)]
struct Attrlist {
    bitmapcount: u16,
    reserved: u16,
    commonattr: u32,
    volattr: u32,
    dirattr: u32,
    fileattr: u32,
    forkattr: u32,
}

extern "C" {
    fn getattrlistbulk(
        dirfd: c_int,
        attr_list: *mut c_void,
        attr_buf: *mut c_void,
        attr_buf_size: usize,
        options: u64,
    ) -> c_int;
}

/// One immediate child as reported by `getattrlistbulk`.
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub is_file: bool,
    /// Logical size (data-fork length, = `stat`'s `st_size`).
    pub size: u64,
    /// Bytes actually allocated on disk (what deleting the file frees, before clones/snapshots).
    pub alloc_size: u64,
    pub file_id: u64,
    pub link_count: u32,
    /// A directory another volume is mounted on — walking into it would leave this volume.
    pub is_mount_point: bool,
    /// Last modified, seconds since the Unix epoch.
    pub modified: i64,
    /// APFS clone id (same id = pure clones sharing their data).
    pub clone_id: u64,
    /// APFS says this file may share blocks with another (a clone).
    pub may_share_blocks: bool,
}

thread_local! {
    /// One read buffer per worker thread, reused for every directory it lists.
    static READ_BUFFER: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0u8; READ_BUFFER_BYTES]);
}

/// Closes the directory fd when dropped.
struct OwnedFd(c_int);
impl Drop for OwnedFd {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.0);
        }
    }
}

#[inline]
unsafe fn read_u32(ptr: *const u8) -> u32 {
    (ptr as *const u32).read_unaligned()
}
#[inline]
unsafe fn read_i32(ptr: *const u8) -> i32 {
    (ptr as *const i32).read_unaligned()
}
#[inline]
unsafe fn read_u64(ptr: *const u8) -> u64 {
    (ptr as *const u64).read_unaligned()
}

/// Lists the immediate children of `path` with their sizes (files only carry a
/// size; directories carry 0 and must be recursed). `None` means the directory
/// couldn't be opened (permission denied, gone) — callers decide how to report it.
pub fn read_dir(path: &Path) -> Option<Vec<Entry>> {
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY) };
    if fd < 0 {
        return None;
    }
    let _guard = OwnedFd(fd);

    let mut attrlist = Attrlist {
        bitmapcount: ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: ATTR_CMN_RETURNED_ATTRS
            | ATTR_CMN_NAME
            | ATTR_CMN_OBJTYPE
            | ATTR_CMN_MODTIME
            | ATTR_CMN_FILEID
            | ATTR_CMN_ERROR,
        volattr: 0,
        dirattr: ATTR_DIR_MOUNTSTATUS,
        fileattr: ATTR_FILE_LINKCOUNT | ATTR_FILE_ALLOCSIZE | ATTR_FILE_DATALENGTH,
        forkattr: ATTR_CMNEXT_CLONEID | ATTR_CMNEXT_EXT_FLAGS,
    };

    let mut entries = Vec::new();
    READ_BUFFER.with(|cell| {
        let mut buf = cell.borrow_mut();
        loop {
            let count = unsafe {
                getattrlistbulk(
                    fd,
                    &mut attrlist as *mut _ as *mut c_void,
                    buf.as_mut_ptr() as *mut c_void,
                    buf.len(),
                    FSOPT_ATTR_CMN_EXTENDED,
                )
            };
            if count <= 0 {
                break; // 0 = no more entries; <0 = error, skip the rest
            }

            let mut entry_ptr = buf.as_ptr();
            for _ in 0..count {
                // SAFETY: the kernel guarantees `count` well-formed entries within
                // `buf`, each prefixed by its total length; we only read fields the
                // returned-attrs bitmap says are present, using unaligned reads.
                unsafe {
                    let length = read_u32(entry_ptr) as usize;
                    entries.extend(parse_entry(entry_ptr.add(4)));
                    entry_ptr = entry_ptr.add(length);
                }
            }
        }
    });
    Some(entries)
}

/// Parses one getattrlistbulk entry (after its length prefix). `None` for anything
/// that isn't a regular file or directory.
///
/// # Safety
/// `field` must point at a well-formed entry produced by getattrlistbulk with the
/// attribute list `read_dir` requests.
unsafe fn parse_entry(mut field: *const u8) -> Option<Entry> {
    // ATTR_CMN_RETURNED_ATTRS is always first: attribute_set_t (5×u32:
    // common, vol, dir, file, fork/extended).
    let returned_common = read_u32(field);
    let returned_dir = read_u32(field.add(8));
    let returned_file = read_u32(field.add(12));
    let returned_extended = read_u32(field.add(16));
    field = field.add(20);

    let mut name = String::new();
    let mut objtype = 0u32;
    let mut modified = 0i64;
    let mut file_id = 0u64;
    let mut mount_status = 0u32;
    let mut link_count = 1u32;
    let mut alloc_size = 0u64;
    let mut size = 0u64;
    let mut clone_id = 0u64;
    let mut ext_flags = 0u64;

    // ATTR_CMN_ERROR sits directly after the returned-attrs set (see
    // getattrlistbulk(2)); the rest follow in ascending bit order, grouped
    // common → dir → file → extended.
    if returned_common & ATTR_CMN_ERROR != 0 {
        field = field.add(4);
    }
    if returned_common & ATTR_CMN_NAME != 0 {
        let data_offset = read_i32(field) as isize;
        let name_len = read_u32(field.add(4)) as usize;
        let bytes = std::slice::from_raw_parts(
            field.offset(data_offset),
            name_len.saturating_sub(1), // drop trailing NUL
        );
        name = String::from_utf8_lossy(bytes).into_owned();
        field = field.add(8);
    }
    if returned_common & ATTR_CMN_OBJTYPE != 0 {
        objtype = read_u32(field);
        field = field.add(4);
    }
    if returned_common & ATTR_CMN_MODTIME != 0 {
        modified = read_u64(field) as i64; // struct timespec: tv_sec, tv_nsec
        field = field.add(16);
    }
    if returned_common & ATTR_CMN_FILEID != 0 {
        file_id = read_u64(field);
        field = field.add(8);
    }
    if returned_dir & ATTR_DIR_MOUNTSTATUS != 0 {
        mount_status = read_u32(field);
        field = field.add(4);
    }
    if returned_file & ATTR_FILE_LINKCOUNT != 0 {
        link_count = read_u32(field);
        field = field.add(4);
    }
    if returned_file & ATTR_FILE_ALLOCSIZE != 0 {
        alloc_size = read_u64(field);
        field = field.add(8);
    }
    if returned_file & ATTR_FILE_DATALENGTH != 0 {
        size = read_u64(field);
        field = field.add(8);
    }
    if returned_extended & ATTR_CMNEXT_CLONEID != 0 {
        clone_id = read_u64(field);
        field = field.add(8);
    }
    if returned_extended & ATTR_CMNEXT_EXT_FLAGS != 0 {
        ext_flags = read_u64(field);
    }

    let is_dir = objtype == VDIR;
    let is_file = objtype == VREG;
    ((is_dir || is_file) && !name.is_empty() && name != "." && name != "..").then_some(Entry {
        name,
        is_dir,
        is_file,
        size,
        alloc_size,
        file_id,
        link_count,
        is_mount_point: mount_status & DIR_MNTSTATUS_MNTPOINT != 0,
        modified,
        clone_id,
        may_share_blocks: ext_flags & EF_MAY_SHARE_BLOCKS != 0,
    })
}
