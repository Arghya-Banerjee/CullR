//! Folder catalog and shared sidecar records.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::{ExifSummary, FileFormat, ImageId, LibraryMetadata, deduplicate_keywords};

/// Stable sidecar slot within a session.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SidecarId(pub u32);

/// A photo discovered by the scanner.
#[derive(Clone, Debug)]
pub struct NewEntry {
    /// Source path.
    pub path: PathBuf,
    /// Detected format.
    pub format: FileFormat,
    /// Size in bytes.
    pub size: u64,
    /// Last modification time.
    pub modified: SystemTime,
    /// Sidecar path with the on-disk spelling.
    pub sidecar_path: PathBuf,
}

/// Indexed source photo.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Stable source ID.
    pub id: ImageId,
    /// Source path.
    pub path: PathBuf,
    /// Display file name.
    pub file_name: String,
    /// Case-insensitive stem.
    pub stem_key: String,
    /// Source format.
    pub format: FileFormat,
    /// Size in bytes.
    pub size: u64,
    /// Last modification time.
    pub modified: SystemTime,
    /// Shared metadata record.
    pub sidecar: SidecarId,
    /// RAW or JPEG peer.
    pub companion: Option<ImageId>,
    /// Source EXIF.
    pub exif: Option<ExifSummary>,
    /// Error message to display in place of the decoded photo.
    pub decode_failed: Option<String>,
    pub(crate) haystack: String,
    pub(crate) sort_name: String,
    hidden_when_grouped: bool,
}

/// Sidecar metadata and every associated source ID.
#[derive(Clone, Debug)]
pub struct SidecarRecord {
    /// Path used for reading and writing.
    pub path: PathBuf,
    /// Current library metadata.
    pub metadata: LibraryMetadata,
    /// Live members of this record.
    pub members: Vec<ImageId>,
}

/// In-memory index of one folder session.
#[derive(Debug, Default)]
pub struct Catalog {
    entries: Vec<Option<Entry>>,
    paths: HashMap<String, ImageId>,
    sidecars: Vec<SidecarRecord>,
    sidecar_paths: HashMap<String, SidecarId>,
}

impl Catalog {
    /// Adds a photo, returning the previous ID if its path is already indexed.
    pub fn insert(&mut self, file: NewEntry) -> Option<ImageId> {
        let key = path_key(&file.path);
        if let Some(&id) = self.paths.get(&key) {
            return Some(id);
        }
        let id = ImageId(u32::try_from(self.entries.len()).ok()?);
        let sidecar = self.ensure_sidecar(file.sidecar_path)?;
        let file_name = file
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let stem_key = file
            .path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let sort_name = file_name.to_lowercase();
        let haystack = search_text(&sort_name, &self.sidecars[sidecar.0 as usize].metadata);
        self.entries.push(Some(Entry {
            id,
            path: file.path,
            file_name,
            stem_key,
            format: file.format,
            size: file.size,
            modified: file.modified,
            sidecar,
            companion: None,
            exif: None,
            decode_failed: None,
            haystack,
            sort_name,
            hidden_when_grouped: false,
        }));
        self.paths.insert(key, id);
        self.sidecars[sidecar.0 as usize].members.push(id);
        self.pair(sidecar);
        Some(id)
    }

    /// Removes a photo and tombstones its ID.
    pub fn remove(&mut self, id: ImageId) -> Option<Entry> {
        let entry = self.entries.get_mut(id.index())?.take()?;
        self.paths.remove(&path_key(&entry.path));
        self.detach(entry.sidecar, id);
        Some(entry)
    }

    /// Updates an indexed path without allocating a new image ID.
    pub fn rename(&mut self, id: ImageId, path: PathBuf, sidecar_path: PathBuf) -> bool {
        let Some(entry) = self.entry(id) else {
            return false;
        };
        let old_key = path_key(&entry.path);
        let old_sidecar = entry.sidecar;
        let key = path_key(&path);
        if self.paths.get(&key).is_some_and(|&found| found != id) {
            return false;
        }
        let Some(sidecar) = self.ensure_sidecar(sidecar_path) else {
            return false;
        };
        let entry = self.entries[id.index()]
            .as_mut()
            .expect("live slot checked before rename");
        entry.file_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        entry.stem_key = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        entry.sort_name = entry.file_name.to_lowercase();
        entry.path = path;
        entry.sidecar = sidecar;
        self.paths.remove(&old_key);
        self.paths.insert(key, id);
        if old_sidecar != sidecar {
            self.detach(old_sidecar, id);
            self.sidecars[sidecar.0 as usize].members.push(id);
        }
        self.refresh_sidecar(sidecar);
        self.pair(sidecar);
        true
    }

    /// Looks up a live photo by ID.
    pub fn entry(&self, id: ImageId) -> Option<&Entry> {
        self.entries.get(id.index())?.as_ref()
    }

    /// Looks up a photo by normalized path.
    pub fn by_path(&self, path: &Path) -> Option<&Entry> {
        self.entry(*self.paths.get(&path_key(path))?)
    }

    /// Returns the record for a live sidecar.
    pub fn sidecar(&self, id: SidecarId) -> Option<&SidecarRecord> {
        self.sidecars
            .get(id.0 as usize)
            .filter(|record| !record.members.is_empty())
    }

    /// Looks up a record by normalized sidecar path.
    pub fn sidecar_id(&self, path: &Path) -> Option<SidecarId> {
        self.sidecar_paths.get(&path_key(path)).copied()
    }

    /// Returns a photo's shared library metadata.
    pub fn metadata(&self, id: ImageId) -> Option<&LibraryMetadata> {
        Some(&self.sidecar(self.entry(id)?.sidecar)?.metadata)
    }

    /// Stores source EXIF.
    pub fn set_exif(&mut self, id: ImageId, exif: ExifSummary) {
        if let Some(Some(entry)) = self.entries.get_mut(id.index()) {
            entry.exif = Some(exif);
        }
    }

    /// Sets or clears a photo's decode error message.
    pub fn set_decode_failed(&mut self, id: ImageId, message: Option<String>) {
        if let Some(Some(entry)) = self.entries.get_mut(id.index()) {
            entry.decode_failed = message;
        }
    }

    /// Replaces shared metadata after reading the sidecar.
    pub fn set_metadata_from_disk(&mut self, id: SidecarId, mut metadata: LibraryMetadata) {
        if let Some(current) = self.metadata_mut(id) {
            deduplicate_keywords(&mut metadata.keywords);
            *current = metadata;
            self.refresh_sidecar(id);
        }
    }

    /// Returns live source IDs with optional RAW+JPEG grouping.
    pub fn view_items(&self, grouped: bool) -> impl Iterator<Item = ImageId> + '_ {
        self.entries
            .iter()
            .flatten()
            .filter(move |entry| !grouped || !entry.hidden_when_grouped)
            .map(|entry| entry.id)
    }

    pub(crate) fn metadata_mut(&mut self, id: SidecarId) -> Option<&mut LibraryMetadata> {
        self.sidecars
            .get_mut(id.0 as usize)
            .filter(|record| !record.members.is_empty())
            .map(|record| &mut record.metadata)
    }

    pub(crate) fn refresh_sidecar(&mut self, id: SidecarId) {
        let record = &self.sidecars[id.0 as usize];
        for id in &record.members {
            if let Some(entry) = &mut self.entries[id.index()] {
                entry.haystack = search_text(&entry.sort_name, &record.metadata);
            }
        }
    }

    fn ensure_sidecar(&mut self, path: PathBuf) -> Option<SidecarId> {
        let key = path_key(&path);
        if let Some(&id) = self.sidecar_paths.get(&key) {
            return Some(id);
        }
        let id = SidecarId(u32::try_from(self.sidecars.len()).ok()?);
        self.sidecars.push(SidecarRecord {
            path,
            metadata: LibraryMetadata::default(),
            members: Vec::new(),
        });
        self.sidecar_paths.insert(key, id);
        Some(id)
    }

    fn detach(&mut self, sidecar: SidecarId, id: ImageId) {
        let record = &mut self.sidecars[sidecar.0 as usize];
        record.members.retain(|&member| member != id);
        if record.members.is_empty() {
            self.sidecar_paths.remove(&path_key(&record.path));
        } else {
            self.pair(sidecar);
        }
    }

    fn pair(&mut self, sidecar: SidecarId) {
        let ids = &self.sidecars[sidecar.0 as usize].members;
        let mut raw = None;
        let mut jpeg = None;
        for &id in ids {
            if let Some(entry) = &self.entries[id.index()] {
                match entry.format {
                    FileFormat::Raw(kind) => {
                        if raw.is_none_or(|existing| (kind, id) < existing) {
                            raw = Some((kind, id));
                        }
                    }
                    FileFormat::Jpeg => {
                        jpeg = Some(jpeg.map_or(id, |existing: ImageId| existing.min(id)));
                    }
                    _ => {}
                }
            }
        }

        for &id in ids {
            if let Some(entry) = &mut self.entries[id.index()] {
                entry.hidden_when_grouped = false;
                entry.companion = None;
                if let Some(((_, raw_id), jpeg_id)) = raw.zip(jpeg) {
                    match entry.format {
                        FileFormat::Raw(_) => entry.companion = Some(jpeg_id),
                        FileFormat::Jpeg => entry.companion = Some(raw_id),
                        _ => {}
                    }
                    entry.hidden_when_grouped = entry.companion.is_some() && id != raw_id;
                }
            }
        }
    }
}

pub(crate) fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

fn search_text(name: &str, metadata: &LibraryMetadata) -> String {
    let mut text = name.to_owned();
    for field in [&metadata.title, &metadata.caption]
        .into_iter()
        .chain(&metadata.keywords)
    {
        text.push('\u{1f}');
        text.push_str(&field.to_lowercase());
    }
    text
}

#[cfg(test)]
pub(crate) fn test_photo(catalog: &mut Catalog, path: &str) -> ImageId {
    let path = PathBuf::from(path);
    let format = FileFormat::from_extension(path.extension().unwrap()).unwrap();
    let sidecar_path = path.with_extension("xmp");
    catalog
        .insert(NewEntry {
            path,
            format,
            size: 100,
            modified: SystemTime::UNIX_EPOCH,
            sidecar_path,
        })
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_metadata_and_chooses_raw_by_format_order() {
        let mut catalog = Catalog::default();
        let jpg = test_photo(&mut catalog, "shoot/Dsc.jpg");
        let nef = test_photo(&mut catalog, "shoot/dsc.nef");
        let arw = test_photo(&mut catalog, "shoot/DSC.arw");
        let sidecar = catalog.entry(jpg).unwrap().sidecar;
        assert_eq!(catalog.sidecar(sidecar).unwrap().members, [jpg, nef, arw]);
        assert_eq!(catalog.view_items(true).collect::<Vec<_>>(), [arw]);
        assert_eq!(
            catalog.by_path(Path::new("SHOOT\\dsc.JPG")).unwrap().id,
            jpg
        );
        catalog.remove(arw);
        assert_eq!(catalog.view_items(true).collect::<Vec<_>>(), [nef]);
        assert!(test_photo(&mut catalog, "shoot/dsc.arw") > arw);
    }
}
