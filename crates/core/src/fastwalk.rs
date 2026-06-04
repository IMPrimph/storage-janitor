//! Fast directory walking via the macOS `getattrlistbulk(2)` syscall.
//!
//! A naive walk does one `readdir` + one `stat` *per file*; on a cache with
//! hundreds of thousands of files those syscalls dominate. `getattrlistbulk`
//! returns a batch of entries **with their sizes** in a single syscall, so we
//! pay roughly one syscall per ~hundreds of files. Recursion across
//! subdirectories is parallelised with rayon. Sizes are logical (data-fork
//! length, matching `stat`'s `st_size`), so totals stay consistent with the
//! rest of the app — nothing is cached.

use rayon::prelude::*;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

// Constants from <sys/attr.h> and <sys/vnode.h>.
const ATTR_BIT_MAP_COUNT: u16 = 5;
const ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;
const ATTR_CMN_NAME: u32 = 0x0000_0001;
const ATTR_CMN_OBJTYPE: u32 = 0x0000_0008;
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
const ATTR_FILE_DATALENGTH: u32 = 0x0000_0200;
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
struct Entry {
    name: String,
    is_dir: bool,
    is_file: bool,
    size: u64,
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
/// size; directories carry 0 and must be recursed). Returns empty on any error
/// (unreadable directory, permission denied) so the walk degrades gracefully.
fn read_dir(path: &Path) -> Vec<Entry> {
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return Vec::new();
    };
    let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDONLY) };
    if fd < 0 {
        return Vec::new();
    }
    let _guard = OwnedFd(fd);

    let mut attrlist = Attrlist {
        bitmapcount: ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: ATTR_CMN_RETURNED_ATTRS | ATTR_CMN_NAME | ATTR_CMN_OBJTYPE | ATTR_CMN_ERROR,
        volattr: 0,
        dirattr: 0,
        fileattr: ATTR_FILE_DATALENGTH,
        forkattr: 0,
    };

    let mut buf = vec![0u8; 128 * 1024];
    let mut entries = Vec::new();

    loop {
        let count = unsafe {
            getattrlistbulk(
                fd,
                &mut attrlist as *mut _ as *mut c_void,
                buf.as_mut_ptr() as *mut c_void,
                buf.len(),
                0,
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
                let mut field = entry_ptr.add(4);

                // ATTR_CMN_RETURNED_ATTRS is always first: attribute_set_t (5×u32).
                let returned_common = read_u32(field);
                let returned_file = read_u32(field.add(12));
                field = field.add(20);

                let mut name = String::new();
                let mut objtype = 0u32;
                let mut size = 0u64;

                // Attributes follow in ascending bit order: NAME, OBJTYPE, ERROR.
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
                if returned_common & ATTR_CMN_ERROR != 0 {
                    field = field.add(4);
                }
                if returned_file & ATTR_FILE_DATALENGTH != 0 {
                    size = read_u64(field);
                }

                let is_dir = objtype == VDIR;
                let is_file = objtype == VREG;
                if (is_dir || is_file) && name != "." && name != ".." {
                    entries.push(Entry { name, is_dir, is_file, size });
                }

                entry_ptr = entry_ptr.add(length);
            }
        }
    }
    entries
}

/// Total logical size of all regular files under `path` (symlinks not followed).
pub fn dir_total(path: &Path) -> u64 {
    read_dir(path)
        .par_iter()
        .map(|entry| {
            if entry.is_file {
                entry.size
            } else if entry.is_dir {
                dir_total(&path.join(&entry.name))
            } else {
                0
            }
        })
        .sum()
}

pub struct Child {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
}

/// Immediate children of `root` with aggregated sizes, largest first.
pub fn child_sizes(root: &Path) -> Vec<Child> {
    let mut children: Vec<Child> = read_dir(root)
        .par_iter()
        .map(|entry| {
            let path = root.join(&entry.name);
            let size = if entry.is_dir { dir_total(&path) } else { entry.size };
            Child {
                name: entry.name.clone(),
                path,
                size,
                is_dir: entry.is_dir,
            }
        })
        .filter(|child| child.size > 0)
        .collect();
    children.sort_by(|left, right| right.size.cmp(&left.size));
    children
}

/// Every regular file under `root`, with its path and size.
pub fn collect_files(root: &Path) -> Vec<(PathBuf, u64)> {
    read_dir(root)
        .par_iter()
        .flat_map_iter(|entry| {
            let path = root.join(&entry.name);
            if entry.is_file {
                vec![(path, entry.size)]
            } else if entry.is_dir {
                collect_files(&path)
            } else {
                Vec::new()
            }
        })
        .collect()
}
