//! Handle-relative Windows reads. Reparse points are opened without following
//! them and rejected before traversing further. No path is reopened by name.
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle},
    },
    path::Path,
};
type Handle = *mut c_void;
#[repr(C)]
struct FileInfo {
    attributes: u32,
    creation: [u32; 2],
    access: [u32; 2],
    write: [u32; 2],
    volume: u32,
    size_high: u32,
    size_low: u32,
    links: u32,
    index_high: u32,
    index_low: u32,
}
#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}
#[repr(C)]
struct ObjectAttributes {
    length: u32,
    root: Handle,
    name: *mut UnicodeString,
    attributes: u32,
    security: *mut c_void,
    quality: *mut c_void,
}
#[repr(C)]
struct IoStatus {
    status: usize,
    information: usize,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetFileInformationByHandle(file: Handle, info: *mut FileInfo) -> i32;
    fn GetFileInformationByHandleEx(file: Handle, class: i32, info: *mut c_void, size: u32) -> i32;
}
#[link(name = "ntdll")]
extern "system" {
    fn NtCreateFile(
        file: *mut Handle,
        access: u32,
        attributes: *mut ObjectAttributes,
        io: *mut IoStatus,
        allocation: *mut i64,
        file_attributes: u32,
        share: u32,
        disposition: u32,
        options: u32,
        ea: *mut c_void,
        ea_length: u32,
    ) -> i32;
}
fn info(f: &File) -> Result<FileInfo> {
    let mut out: FileInfo = unsafe { std::mem::zeroed() };
    ensure!(
        unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut out) } != 0,
        "Cannot inspect file handle"
    );
    Ok(out)
}
fn root_file(path: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(0x02000000 | 0x00200000)
        .open(path)?;
    let i = info(&f)?;
    ensure!(
        i.attributes & 0x400 == 0 && i.attributes & 0x10 != 0,
        "Unsafe root directory"
    );
    Ok(f)
}
fn identity(f: &File) -> Result<String> {
    let i = info(f)?;
    Ok(format!("{}:{}:{}", i.volume, i.index_high, i.index_low))
}
pub fn root_identity(path: &Path) -> Result<String> {
    identity(&root_file(path)?)
}
pub fn open_scoped(
    root: &Path,
    parts: &[&str],
    directory: bool,
    expected: &str,
    write: bool,
) -> Result<File> {
    let mut f = root_file(root)?;
    ensure!(identity(&f)? == expected, "Granted directory changed");
    for (index, part) in parts.iter().enumerate() {
        let mut name: Vec<u16> = part.encode_utf16().collect();
        ensure!(name.len() <= 255, "Path component too long");
        let mut name_info = UnicodeString {
            length: (name.len() * 2) as u16,
            maximum_length: (name.len() * 2) as u16,
            buffer: name.as_mut_ptr(),
        };
        let mut attrs = ObjectAttributes {
            length: std::mem::size_of::<ObjectAttributes>() as u32,
            root: f.as_raw_handle(),
            name: &mut name_info,
            attributes: 0x40,
            security: std::ptr::null_mut(),
            quality: std::ptr::null_mut(),
        };
        let mut io: IoStatus = unsafe { std::mem::zeroed() };
        let mut h: Handle = std::ptr::null_mut();
        // Type-neutral open, synchronous, with the final reparse point unopened.
        let status = unsafe {
            NtCreateFile(
                &mut h,
                if write && index + 1 == parts.len() {
                    0x0012019f
                } else {
                    0x00120089
                },
                &mut attrs,
                &mut io,
                std::ptr::null_mut(),
                0,
                7,
                1,
                0x00200000 | 0x20,
                std::ptr::null_mut(),
                0,
            )
        };
        ensure!(status >= 0 && !h.is_null(), "Path unavailable or unsafe");
        let next = unsafe { File::from_raw_handle(h) };
        let metadata = next.metadata()?;
        ensure!(
            metadata.file_attributes() & 0x400 == 0,
            "Reparse points are not allowed"
        );
        f = next;
    }
    ensure!(f.metadata()?.is_dir() == directory, "Unexpected file type");
    Ok(f)
}
#[repr(C)]
struct DirInfo {
    next: u32,
    index: u32,
    creation: i64,
    access: i64,
    write: i64,
    change: i64,
    end: i64,
    allocation: i64,
    attributes: u32,
    name_length: u32,
    ea: u32,
    short_length: i8,
    short_name: [u16; 12],
    file_id: i64,
    name: [u16; 1],
}
pub fn list(f: &File) -> Result<Vec<Value>> {
    let mut result = Vec::new();
    let mut buffer = [0u64; 8192];
    loop {
        let ok = unsafe {
            GetFileInformationByHandleEx(
                f.as_raw_handle(),
                10,
                buffer.as_mut_ptr().cast(),
                std::mem::size_of_val(&buffer) as u32,
            )
        };
        if ok == 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(18) {
                break;
            }
            return Err(e.into());
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), std::mem::size_of_val(&buffer))
        };
        let mut offset = 0usize;
        loop {
            let header = bytes
                .get(offset..offset + std::mem::size_of::<DirInfo>())
                .context("Invalid directory response")?;
            let item = unsafe { std::ptr::read_unaligned(header.as_ptr().cast::<DirInfo>()) };
            let start = offset + std::mem::offset_of!(DirInfo, name);
            let end = start
                .checked_add(item.name_length as usize)
                .context("Invalid name length")?;
            let raw = bytes.get(start..end).context("Invalid directory name")?;
            ensure!(raw.len() % 2 == 0, "Invalid directory name");
            let words: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let name = String::from_utf16(&words)?;
            if !name.starts_with('.') && item.attributes & 0x400 == 0 {
                result.push(json!({"name":name,"directory":item.attributes&0x10!=0,"size":item.end,"modified":item.write}));
                ensure!(result.len() <= 500, "Directory exceeds listing limit");
            }
            if item.next == 0 {
                break;
            }
            ensure!(
                item.next as usize >= std::mem::size_of::<DirInfo>(),
                "Invalid directory offset"
            );
            offset = offset
                .checked_add(item.next as usize)
                .context("Invalid directory offset")?;
        }
    }
    Ok(result)
}
pub fn create_file(parent: &File, name: &str) -> Result<File> {
    let mut name: Vec<u16> = name.encode_utf16().collect();
    ensure!(!name.is_empty() && name.len() <= 255, "Invalid output name");
    let mut n = UnicodeString {
        length: (name.len() * 2) as u16,
        maximum_length: (name.len() * 2) as u16,
        buffer: name.as_mut_ptr(),
    };
    let mut attrs = ObjectAttributes {
        length: std::mem::size_of::<ObjectAttributes>() as u32,
        root: parent.as_raw_handle(),
        name: &mut n,
        attributes: 0x40,
        security: std::ptr::null_mut(),
        quality: std::ptr::null_mut(),
    };
    let mut io: IoStatus = unsafe { std::mem::zeroed() };
    let mut h: Handle = std::ptr::null_mut();
    let status = unsafe {
        NtCreateFile(
            &mut h,
            0x0012019f,
            &mut attrs,
            &mut io,
            std::ptr::null_mut(),
            0,
            0,
            2,
            0x00200000 | 0x20 | 0x40,
            std::ptr::null_mut(),
            0,
        )
    };
    ensure!(status >= 0 && !h.is_null(), "Cannot create new output file");
    Ok(unsafe { File::from_raw_handle(h) })
}
