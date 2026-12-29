use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::checksum::{Hash, checksum};

const MAIN_FILE: &str = "SKILL.md";
const LEFT_OUT: [&str; 2] = [".git", ".DS_Store"];
const MAX_FILES: usize = 5_000;
const MAX_FOLDERS: usize = 50_000;
const MAX_BYTES: u64 = 200_000_000;
/// A longer text is not searched.
pub(crate) const MAX_TEXT_BYTES: u64 = 1_000_000;
const BUFFER_LEN: usize = 64 * 1024;
const OWNER_EXECUTES: u32 = 0o100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    File,
    Executable,
    Link,
}

impl FileKind {
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::File => 0,
            Self::Executable => 1,
            Self::Link => 2,
        }
    }
}

/// One entry of a skill. The last three fields tell whether the hash is still valid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// Relative to the skill folder.
    pub path: String,
    pub kind: FileKind,
    pub size: u64,
    pub hash: Hash,
    device: u64,
    inode: u64,
    changed: (i64, i64),
}

/// Why a skill has no checksum that can be approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "kebab-case")]
pub enum Unchecked {
    #[error("A file in this skill can't be read.")]
    Unreadable,
    #[error("This skill is too large to check.")]
    TooLarge,
    #[error("A file in this skill that can run isn't text, so it can't be searched.")]
    NotSearched,
    #[error("This skill contains something that is not a file, folder or link.")]
    SpecialFile,
    #[error("A link in this skill leads outside its folder, where files can change unnoticed.")]
    OutsideFolder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub files: Vec<File>,
    /// Links to something that the checksum does not cover.
    pub outside_links: Vec<String>,
    /// Links out of the folder to something that doesn't exist. When it appears, the next listing
    /// has them in `outside_links`.
    pub broken_links: Vec<String>,
    /// It has a `.git` folder of its own, which the checksum does not cover.
    pub(crate) has_git: bool,
    pub(crate) root: PathBuf,
    /// The file with the instructions.
    pub(crate) main: String,
}

impl Listing {
    pub fn checksum(&self) -> Result<String, Unchecked> {
        if self.outside_links.is_empty() {
            Ok(checksum(&self.files))
        } else {
            Err(Unchecked::OutsideFolder)
        }
    }

    pub fn read_text(&self, path: &str) -> io::Result<String> {
        read_text(&self.root.join(path))
    }

    /// True for a file that says which program runs it.
    pub(crate) fn names_its_program(&self, path: &str) -> bool {
        let place = self.root.join(path);
        let mut start = [0; 2];
        fs::metadata(&place).is_ok_and(|metadata| metadata.is_file())
            && fs::File::open(place)
                .and_then(|mut file| file.read_exact(&mut start))
                .is_ok()
            && start == *b"#!"
    }
}

/// The text of one file of a skill, of at most a megabyte.
///
/// A link can lead anywhere, also to a device that never ends or to a pipe that never answers,
/// so only a regular file is opened.
///
/// # Errors
///
/// When the file can't be read, is too long, or is not a regular file.
pub fn read_text(place: &Path) -> io::Result<String> {
    if !fs::metadata(place)?.is_file() {
        return Err(io::Error::other("not a file"));
    }
    let mut bytes = Vec::new();
    let file = fs::File::open(place)?;
    file.take(MAX_TEXT_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_TEXT_BYTES {
        return Err(io::Error::other("too long"));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Lists a skill folder. `known` files are not read again if they have not changed.
pub fn list_folder(folder: &Path, known: &[File]) -> Result<Listing, Unchecked> {
    let root = fs::canonicalize(folder).map_err(|_| Unchecked::Unreadable)?;
    let mut reader = Reader::new(known);
    let mut outside_links = Vec::new();
    let mut broken_links = Vec::new();
    let mut folders = vec![String::new()];
    let mut folder_count = 0;
    let mut has_git = false;
    while let Some(inside) = folders.pop() {
        folder_count += 1;
        if folder_count > MAX_FOLDERS {
            return Err(Unchecked::TooLarge);
        }
        for entry in fs::read_dir(root.join(&inside)).map_err(|_| Unchecked::Unreadable)? {
            let entry = entry.map_err(|_| Unchecked::Unreadable)?;
            let name = entry.file_name();
            let name = name.to_str().ok_or(Unchecked::Unreadable)?;
            if LEFT_OUT.contains(&name) {
                has_git |= name == ".git" && entry.path().is_dir();
                continue;
            }
            let path = match inside.as_str() {
                "" => name.to_owned(),
                _ => format!("{inside}/{name}"),
            };
            let metadata = entry.metadata().map_err(|_| Unchecked::Unreadable)?;
            if metadata.is_dir() {
                folders.push(path);
            } else if metadata.is_symlink() {
                let target = fs::read_link(entry.path()).map_err(|_| Unchecked::Unreadable)?;
                if leaves(&root, &inside, &target) {
                    let links = match leads_nowhere(&entry.path()) {
                        true => &mut broken_links,
                        false => &mut outside_links,
                    };
                    links.push(path.clone());
                }
                reader.add_link(path, &target, &metadata)?;
            } else {
                reader.add_file(path, &entry.path(), &metadata)?;
            }
        }
    }
    outside_links.sort();
    broken_links.sort();
    let mut files = reader.files;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut paths = files.iter().map(|file| &file.path);
    let main = paths.find(|path| path.eq_ignore_ascii_case(MAIN_FILE));
    let main = main.map_or(MAIN_FILE, String::as_str).to_owned();
    Ok(Listing {
        files,
        outside_links,
        broken_links,
        has_git,
        root,
        main,
    })
}

/// Lists a command file, which is a skill of one file.
pub fn list_file(file: &Path, known: &[File]) -> Result<Listing, Unchecked> {
    let name = file.file_name().and_then(|name| name.to_str());
    let name = name.ok_or(Unchecked::Unreadable)?.to_owned();
    let metadata = fs::metadata(file).map_err(|_| Unchecked::Unreadable)?;
    let mut reader = Reader::new(known);
    reader.add_file(name.clone(), file, &metadata)?;
    Ok(Listing {
        files: reader.files,
        outside_links: Vec::new(),
        broken_links: Vec::new(),
        has_git: false,
        root: file.parent().unwrap_or(Path::new("/")).to_owned(),
        main: name,
    })
}

struct Reader<'k> {
    known: HashMap<&'k str, &'k File>,
    files: Vec<File>,
    bytes: u64,
}

impl<'k> Reader<'k> {
    fn new(known: &'k [File]) -> Self {
        let known = known.iter().map(|file| (file.path.as_str(), file));
        Self {
            known: known.collect(),
            files: Vec::new(),
            bytes: 0,
        }
    }

    fn add_link(
        &mut self,
        path: String,
        target: &Path,
        metadata: &Metadata,
    ) -> Result<(), Unchecked> {
        let content = target.as_os_str().as_bytes();
        let size = content.len() as u64;
        let hash = Hash::of(content);
        self.add(path, FileKind::Link, size, hash, metadata)
    }

    fn add_file(
        &mut self,
        path: String,
        place: &Path,
        metadata: &Metadata,
    ) -> Result<(), Unchecked> {
        if !metadata.is_file() {
            return Err(Unchecked::SpecialFile);
        }
        if self.bytes + metadata.len() > MAX_BYTES {
            return Err(Unchecked::TooLarge);
        }
        let known = self.known.get(path.as_str());
        let known = known.filter(|file| file.kind != FileKind::Link && file.is_same(metadata));
        let hash = match known {
            Some(file) => file.hash,
            None => hash_file(place, metadata)?,
        };
        let kind = match metadata.mode() & OWNER_EXECUTES {
            0 => FileKind::File,
            _ => FileKind::Executable,
        };
        self.add(path, kind, metadata.len(), hash, metadata)
    }

    fn add(
        &mut self,
        path: String,
        kind: FileKind,
        size: u64,
        hash: Hash,
        metadata: &Metadata,
    ) -> Result<(), Unchecked> {
        self.bytes += size;
        if self.files.len() >= MAX_FILES || self.bytes > MAX_BYTES {
            return Err(Unchecked::TooLarge);
        }
        self.files.push(File {
            path,
            kind,
            size,
            hash,
            device: metadata.dev(),
            inode: metadata.ino(),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        });
        Ok(())
    }
}

impl File {
    fn is_same(&self, metadata: &Metadata) -> bool {
        self.size == metadata.len()
            && self.device == metadata.dev()
            && self.inode == metadata.ino()
            && self.changed == (metadata.ctime(), metadata.ctime_nsec())
    }
}

/// A file that changes while it is read counts as unreadable.
fn hash_file(place: &Path, metadata: &Metadata) -> Result<Hash, Unchecked> {
    let mut file = fs::File::open(place).map_err(|_| Unchecked::Unreadable)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; BUFFER_LEN];
    let mut size = 0;
    loop {
        let len = file.read(&mut buffer).map_err(|_| Unchecked::Unreadable)?;
        if len == 0 {
            break;
        }
        size += len as u64;
        if size > metadata.len() {
            return Err(Unchecked::Unreadable);
        }
        hasher.update(&buffer[..len]);
    }
    let after = file.metadata().map_err(|_| Unchecked::Unreadable)?;
    let is_same = after.ino() == metadata.ino()
        && (after.ctime(), after.ctime_nsec()) == (metadata.ctime(), metadata.ctime_nsec());
    if size == metadata.len() && is_same {
        Ok(Hash::finish(hasher))
    } else {
        Err(Unchecked::Unreadable)
    }
}

/// Any other error, such as a missing permission, can hide a file that is there.
fn leads_nowhere(link: &Path) -> bool {
    fs::metadata(link).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// True when a link leads out of the folder, or to something in it that is left out.
fn leaves(root: &Path, inside: &str, target: &Path) -> bool {
    let link_folder = root.join(inside);
    let place = fs::canonicalize(link_folder.join(target));
    let place = place.unwrap_or_else(|_| without_dots(&link_folder.join(target)));
    let Ok(rest) = place.strip_prefix(root) else {
        return true;
    };
    let mut parts = rest.components();
    parts.any(|part| LEFT_OUT.iter().any(|name| part.as_os_str() == *name))
}

fn without_dots(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            other => plain.push(other),
        }
    }
    plain
}
