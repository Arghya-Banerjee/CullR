//! Positioned reads bounded by the source file length.

use std::{fs::File, io, path::Path};

#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::FileExt;

use crate::{DecodeError, Result};

pub(crate) const HEADER_BYTES: u64 = 65_536;
pub(crate) const MAX_BUFFER: u64 = 512 * 1024 * 1024;

pub(crate) struct RangeFile {
    file: File,
    pub(crate) len: u64,
}

impl RangeFile {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Self { file, len })
    }

    pub(crate) fn header(&self) -> Result<Vec<u8>> {
        self.read(0, self.len.min(HEADER_BYTES))
    }

    pub(crate) fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>> {
        self.validate_range(offset, length)?;
        let length = usize::try_from(length)
            .map_err(|_| DecodeError::Corrupt("range exceeds address space".into()))?;
        let mut buffer = vec![0; length];
        self.read_exact_at(offset, &mut buffer)?;
        Ok(buffer)
    }

    pub(crate) fn validate_range(&self, offset: u64, length: u64) -> Result<()> {
        if length > MAX_BUFFER || offset.checked_add(length).is_none_or(|end| end > self.len) {
            return Err(DecodeError::Corrupt("file range exceeds limits".into()));
        }
        Ok(())
    }

    pub(crate) fn read_exact_at(&self, mut offset: u64, mut bytes: &mut [u8]) -> Result<()> {
        if offset
            .checked_add(bytes.len() as u64)
            .is_none_or(|end| end > self.len)
        {
            return Err(DecodeError::Corrupt(
                "range extends past end of file".into(),
            ));
        }
        while !bytes.is_empty() {
            match self.read_at(offset, bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into()),
                Ok(read) => {
                    offset += read as u64;
                    bytes = &mut bytes[read..];
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    fn read_at(&self, offset: u64, bytes: &mut [u8]) -> io::Result<usize> {
        #[cfg(windows)]
        {
            self.file.seek_read(bytes, offset)
        }
        #[cfg(unix)]
        {
            self.file.read_at(bytes, offset)
        }
        #[cfg(not(any(windows, unix)))]
        {
            use std::io::{Read, Seek, SeekFrom};

            let mut file = self.file.try_clone()?;
            file.seek(SeekFrom::Start(offset))?;
            file.read(bytes)
        }
    }
}
