use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use alloy::primitives::Keccak256;

use crate::{ReceiptFile, verification::ProofFile};

pub fn save_proof_file(
    receipt_file_path: impl AsRef<Path>,
    proof_file_data: ProofFile,
) -> io::Result<PathBuf> {
    let path = receipt_file_path.as_ref();
    let mut counter = 4;
    let path_str = path.to_string_lossy();
    let file_bytes = serde_json::to_vec_pretty(&proof_file_data)?;
    let mut proof_file_name_tag_hash = Keccak256::new();
    proof_file_name_tag_hash.update(proof_file_data.tx_hash);
    proof_file_name_tag_hash.update(proof_file_data.proof);
    let proof_tag_bytes = proof_file_name_tag_hash.finalize();
    loop {
        let candidate_str = format!(
            "{path_str}{}.json",
            alloy::hex::encode(&proof_tag_bytes[..counter])
        );
        let candidate = PathBuf::from(candidate_str);
        match File::create_new(&candidate) {
            Ok(mut file_path) => {
                file_path.write_all(&file_bytes)?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                counter += 1;
            }
            Err(e) => return Err(e),
        }
    }
}
pub fn save_proof_file_as(
    proof_file_data: ProofFile,
    proof_file_path: impl AsRef<Path>,
) -> io::Result<PathBuf> {
    let path = proof_file_path.as_ref();
    match fs::exists(path) {
        Ok(true) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Cannot overwrite file. Please choose a different name, or delete current file",
            ));
        }
        Ok(false) => {}
        Err(e) => return Err(e),
    };
    let path_str = path.to_string_lossy();
    let file_bytes = serde_json::to_vec_pretty(&proof_file_data)?;
    let candidate_str = format!("{path_str}",);
    let candidate = PathBuf::from(candidate_str);
    match File::create_new(&candidate) {
        Ok(mut file_path) => {
            file_path.write_all(&file_bytes)?;
            return Ok(candidate);
        }
        Err(e) => return Err(e),
    }
}
pub fn save_receipt_file(path: impl AsRef<Path>, file: ReceiptFile) -> io::Result<PathBuf> {
    let path = path.as_ref();

    let mut counter = 0;
    let path_str = path.to_string_lossy();
    let file_bytes = serde_json::to_vec_pretty(&file)?;
    let mut candidate_str = format!("{path_str}.receipt.json");
    let candidate = PathBuf::from(candidate_str);
    match File::create_new(&candidate) {
        Ok(mut file_path) => {
            file_path.write_all(&file_bytes)?;
            return Ok(candidate);
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            counter += 1;
        }
        Err(e) => return Err(e),
    }
    loop {
        candidate_str = format!("{path_str}{counter}.receipt.json");
        let candidate = PathBuf::from(candidate_str);
        match File::create_new(&candidate) {
            Ok(mut file_path) => {
                file_path.write_all(&file_bytes)?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                counter += 1;
            }
            Err(e) => return Err(e),
        }
    }
}
