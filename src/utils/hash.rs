use anyhow::Context;
use sha2::{Digest, Sha256};
use std::path::Path;

/// File hashes keyed by path relative to the scanned directory.
pub type Files = std::collections::BTreeMap<String, String>;

pub struct Scan {
    /// Combined content hash, the one stored as `PathConfig.hash`.
    pub hash: String,
    pub files: Files,
}

pub struct Hash;

impl Hash {
    fn hash_file(path: &Path) -> anyhow::Result<String> {
        let mut file = std::fs::File::open(path)
            .with_context(|| format!("failed to read file: {:?}", path))?;

        let mut hasher = Sha256::new();
        std::io::copy(&mut file, &mut hasher)
            .with_context(|| format!("failed to read file: {:?}", path))?;

        Ok(format!("{:x}", hasher.finalize()))
    }

    /// The relative path of `file` as the hash sees it: components joined by
    /// `/` and Unicode in NFC, so Windows separators and macOS (NFD) names give
    /// the same key as Linux.
    fn hash_key(relative: &Path) -> String {
        use unicode_normalization::UnicodeNormalization;

        relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().nfc().collect::<String>())
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Hashes every file in parallel, then combines `key NUL hash NUL` per file
    /// sorted by [`hash_key`](Self::hash_key). The result depends neither on
    /// thread scheduling, nor on the order the filesystem lists entries in
    /// (tmpfs and ext4 differ), nor on the OS. Paths are part of it, so a
    /// rename or move changes the hash.
    fn scan_directory(path: &Path) -> anyhow::Result<Scan> {
        use rayon::prelude::*;

        let mut entries: Vec<(String, std::path::PathBuf)> = walkdir::WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .map(|e| {
                let file = e.into_path();
                let key = Self::hash_key(file.strip_prefix(path).unwrap_or(&file));
                (key, file)
            })
            .collect();

        entries.sort_by(|a, b| a.0.cmp(&b.0));

        let file_hashes = entries
            .par_iter()
            .map(|(_, file)| {
                Self::hash_file(file).with_context(|| format!("failed to hash file: {:?}", file))
            })
            .collect::<anyhow::Result<Vec<String>>>()?;

        let mut hasher = Sha256::new();
        for ((key, _), hash) in entries.iter().zip(&file_hashes) {
            hasher.update(key.as_bytes());
            hasher.update([0]);
            hasher.update(hash.as_bytes());
            hasher.update([0]);
        }

        let files = entries
            .iter()
            .zip(file_hashes)
            .map(|((_, file), hash)| {
                let relative = file.strip_prefix(path).unwrap_or(file);
                (relative.to_string_lossy().into_owned(), hash)
            })
            .collect();

        Ok(Scan {
            hash: format!("{:x}", hasher.finalize()),
            files,
        })
    }

    /// Content hash plus the hash of every file, in a single pass.
    pub fn scan(path: &Path) -> anyhow::Result<Scan> {
        if !path.exists() {
            anyhow::bail!("path does not exists: {:?}", path);
        }

        if path.is_dir() {
            return Self::scan_directory(path);
        }

        let hash = Self::hash_file(path)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        Ok(Scan {
            files: Files::from([(name, hash.clone())]),
            hash,
        })
    }

    pub fn hash_path(path: &Path) -> anyhow::Result<String> {
        Self::scan(path).map(|scan| scan.hash)
    }

    pub fn hash_bytes(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        format!("{:x}", hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combine(entries: &[(&str, &[u8])]) -> String {
        let mut hasher = Sha256::new();
        for (key, content) in entries {
            hasher.update(key.as_bytes());
            hasher.update([0]);
            hasher.update(Hash::hash_bytes(content).as_bytes());
            hasher.update([0]);
        }
        format!("{:x}", hasher.finalize())
    }

    #[test]
    fn directory_hash_is_sorted_keys_and_file_hashes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub/b"), "b").unwrap();
        std::fs::write(dir.path().join("a"), "a").unwrap();
        std::fs::write(dir.path().join("sub-c"), "c").unwrap();

        let expected = combine(&[("a", b"a"), ("sub-c", b"c"), ("sub/b", b"b")]);

        assert_eq!(Hash::hash_path(dir.path()).unwrap(), expected);
    }

    #[test]
    fn directory_hash_does_not_depend_on_creation_order() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();

        for i in 0..20 {
            std::fs::write(first.path().join(format!("f{i}")), format!("{i}")).unwrap();
        }
        for i in (0..20).rev() {
            std::fs::write(second.path().join(format!("f{i}")), format!("{i}")).unwrap();
        }

        assert_eq!(
            Hash::hash_path(first.path()).unwrap(),
            Hash::hash_path(second.path()).unwrap()
        );
    }

    #[test]
    fn directory_hash_changes_on_rename() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a"), "same").unwrap();
        let before = Hash::hash_path(dir.path()).unwrap();

        std::fs::rename(dir.path().join("a"), dir.path().join("b")).unwrap();

        assert_ne!(before, Hash::hash_path(dir.path()).unwrap());
    }

    #[test]
    fn hash_key_uses_slash_and_nfc() {
        let decomposed = Path::new("caf\u{0065}\u{0301}").join("x");

        assert_eq!(Hash::hash_key(&decomposed), "caf\u{00e9}/x");
    }
}
