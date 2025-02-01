use std::{error::Error, fs::File, io::Read};

use xxhash_rust::xxh3::Xxh3;

fn hash(
    file: &mut File,
    hasher: &mut Xxh3,
    buffer: &mut [u8], // 1024 * 16
) -> std::io::Result<u128> {
    let mut n = 1;
    hasher.reset();
    while n > 0 {
        n = file.read(buffer)?;
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.digest128())
}

/**
 * Used to generate file hashes
 */
pub struct FileHasher {
    hasher: Xxh3,
    buffer: [u8; 1024 * 16],
}

impl FileHasher {
    pub fn new() -> Self {
        Self {
            hasher: Xxh3::new(),
            buffer: [0u8; 1024 * 16],
        }
    }

    pub fn hash(&mut self, file: &mut File) -> std::io::Result<u128> {
        hash(file, &mut self.hasher, self.buffer.as_mut_slice())
    }
}

/**
 * Extracts all kinds of useful information
 */
pub struct FileExtractor {
    hasher: FileHasher,
}

impl FileExtractor {
    pub fn new() -> Self {
        Self {
            hasher: FileHasher::new(),
        }
    }
}
