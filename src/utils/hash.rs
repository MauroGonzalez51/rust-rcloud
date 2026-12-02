use anyhow::Context;
use sha2::{Digest, Sha256};
use std::path::Path;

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

    /// Hashes every file in parallel. The per-file hashes are combined in
    /// walk order, so the result does not depend on thread scheduling.
    fn hash_directory(path: &Path) -> anyhow::Result<String> {
        use rayon::prelude::*;

        let files: Vec<_> = walkdir::WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .collect();

        let file_hashes = files
            .par_iter()
            .map(|file| {
                Self::hash_file(file).with_context(|| format!("failed to hash file: {:?}", file))
            })
            .collect::<anyhow::Result<Vec<String>>>()?;

        let mut hasher = Sha256::new();
        for hash in file_hashes {
            hasher.update(hash.as_bytes());
        }

        Ok(format!("{:x}", hasher.finalize()))
    }

    pub fn hash_path(path: &Path) -> anyhow::Result<String> {
        if !path.exists() {
            anyhow::bail!("path does not exists: {:?}", path);
        }

        match path.is_dir() {
            true => Self::hash_directory(path),
            false => Self::hash_file(path),
        }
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

    #[test]
    fn directory_hash_is_file_hashes_in_walk_order() {
        let dir = tempfile::tempdir().unwrap();

        for i in 0..20 {
            std::fs::write(dir.path().join(format!("f{i}")), format!("content {i}")).unwrap();
        }

        let expected = {
            let mut hasher = Sha256::new();

            for entry in walkdir::WalkDir::new(dir.path())
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_file())
            {
                let content = std::fs::read(entry.path()).unwrap();
                hasher.update(Hash::hash_bytes(&content).as_bytes());
            }

            format!("{:x}", hasher.finalize())
        };

        assert_eq!(Hash::hash_path(dir.path()).unwrap(), expected);
    }
}
