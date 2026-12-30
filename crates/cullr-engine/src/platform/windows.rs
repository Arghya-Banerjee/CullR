//! Windows volume attributes and non-replacing renames.

#![allow(unsafe_code)]

use std::{
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

use windows::{
    Win32::Storage::FileSystem::{
        GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW, MOVE_FILE_FLAGS, MoveFileExW,
    },
    core::PCWSTR,
};

use crate::{DriveInfo, DriveKind};

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

pub(super) fn drives() -> Vec<DriveInfo> {
    // SAFETY: No buffer is passed on the first call, requesting its required capacity.
    let needed = unsafe { GetLogicalDriveStringsW(None) };
    if needed == 0 || needed > 32_768 {
        return Vec::new();
    }
    let mut buffer = vec![0; needed as usize];
    // SAFETY: The UTF-16 output slice has the capacity reported by the first call.
    let written = unsafe { GetLogicalDriveStringsW(Some(&mut buffer)) };
    buffer.truncate(written as usize);
    buffer
        .split(|&unit| unit == 0)
        .filter(|part| !part.is_empty())
        .map(|part| volume(PathBuf::from(std::ffi::OsString::from_wide(part))))
        .collect()
}

pub(super) fn volume(root: PathBuf) -> DriveInfo {
    let path = wide(&root);
    let mut label = [0; 256];
    let mut flags = 0;
    // SAFETY: The root is NUL terminated and writable outputs remain live.
    let (drive_type, label_ok) = unsafe {
        let drive_type = GetDriveTypeW(PCWSTR(path.as_ptr()));
        let ok = GetVolumeInformationW(
            PCWSTR(path.as_ptr()),
            Some(&mut label),
            None,
            None,
            Some(&mut flags),
            None,
        )
        .is_ok();
        (drive_type, ok)
    };
    let kind = match drive_type {
        2 => DriveKind::Removable,
        3 => {
            if seek_penalty(&root) {
                DriveKind::FixedHdd
            } else {
                DriveKind::FixedSsd
            }
        }
        4 => DriveKind::Network,
        _ => DriveKind::Unknown,
    };
    let label = if label_ok {
        let length = label
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(label.len());
        String::from_utf16_lossy(&label[..length])
    } else {
        String::new()
    };
    DriveInfo {
        root,
        label,
        kind,
        has_recycle_bin: drive_type == 3,
        read_only: flags & 0x0008_0000 != 0,
    }
}

fn seek_penalty(root: &Path) -> bool {
    use windows::Win32::{
        Foundation::CloseHandle,
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        },
        System::{
            IO::DeviceIoControl,
            Ioctl::{
                DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY,
                PropertyStandardQuery, STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
            },
        },
    };

    let root = root.as_os_str().to_string_lossy();
    let name = root.trim_end_matches('\\');
    if !name.ends_with(':') {
        return false;
    }
    let device: Vec<_> = format!(r"\\.\{name}").encode_utf16().chain([0]).collect();
    // SAFETY: The device name is NUL terminated, no access or security attributes are requested.
    let Ok(handle) = (unsafe {
        CreateFileW(
            PCWSTR(device.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }) else {
        return false;
    };
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut descriptor = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut written = 0;
    // SAFETY: The handle is live, and both pointers are backed by correctly sized storage.
    let result = unsafe {
        let result = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const query).cast()),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&raw mut descriptor).cast()),
            size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut written),
            None,
        );
        let _ = CloseHandle(handle);
        result
    };
    result.is_ok() && written >= 9 && descriptor.IncursSeekPenalty != 0
}

pub(super) fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide(from), wide(to));
    // SAFETY: Both filenames are NUL terminated and live until the call returns.
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVE_FILE_FLAGS(0),
        )
    }
    .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))
}
