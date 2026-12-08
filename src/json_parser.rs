use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use alloy::{
    primitives::{B256, FixedBytes, Keccak256, keccak256},
    signers::{SignerSync, local::PrivateKeySigner},
};
use rs_merkle::{Hasher, MerkleTree};
use serde_json::Value;

pub enum JsonParserErrors {
    FileMustBeJson,
    FileDoesNotExist,
    FileReadFailure,
    SerializationError,
    SigningError,
}

pub fn merklize_json(
    path: impl AsRef<Path>,
    signer: &PrivateKeySigner,
) -> Result<MerkleData, JsonParserErrors> {
    let path = path.as_ref();
    if path.extension() != Some(OsStr::new("json")) {
        return Err(JsonParserErrors::FileMustBeJson);
    }
    let raw_json = match fs::exists(path) {
        Ok(true) => match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return Err(JsonParserErrors::FileReadFailure),
        },
        Ok(false) => return Err(JsonParserErrors::FileDoesNotExist),
        Err(_) => return Err(JsonParserErrors::FileReadFailure),
    };
    let json: serde_json::Value = match serde_json::from_str(raw_json.as_str()) {
        Ok(json) => json,
        Err(_) => return Err(JsonParserErrors::SerializationError),
    };
    let mut data = Vec::<String>::new();
    flatten_json(&json, String::new(), &mut data);
    let master_seed = derive_doc_seed(signer, &data).map_err(|_| JsonParserErrors::SigningError)?;

    let mut salts: Vec<FixedBytes<32>> = Vec::with_capacity(data.len());
    let leaves: Vec<[u8; 32]> = data
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let salt = derive_leaf_salt(master_seed, idx as u64);
            salts.push(salt);
            let mut payload = Vec::with_capacity(item.len() + 32);
            payload.extend_from_slice(item.as_bytes());
            payload.extend_from_slice(salt.as_slice());
            AlloyKeccak256::hash(&payload)
        })
        .collect();
    let merkle_tree = MerkleTree::<AlloyKeccak256>::from_leaves(&leaves);
    let root = match merkle_tree.root() {
        Some(root) => root,
        None => return Err(JsonParserErrors::SerializationError),
    };
    let merkle_data = MerkleData {
        leaves_bytes: leaves.into_iter().map(FixedBytes::from).collect(),
        leaves_strings: data,
        salts,
        root: FixedBytes::from(root),
        tree: merkle_tree,
    };
    return Ok(merkle_data);
}

pub fn flatten_json(value: &Value, current_path: String, leaves: &mut Vec<String>) {
    match value {
        Value::Object(obj) => {
            for (k, v) in obj {
                let new_path = if current_path.is_empty() {
                    k.clone()
                } else {
                    format!("{}.{}", current_path, k)
                };
                flatten_json(v, new_path, leaves);
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                let new_path = format!("{}.{}", current_path, i);
                flatten_json(v, new_path, leaves);
            }
        }
        primitive => {
            let finalized_str = format!("{}:{}", current_path, primitive);
            leaves.push(finalized_str);
        }
    }
}

pub struct MerkleData {
    pub root: FixedBytes<32>,
    pub leaves_strings: Vec<String>,
    pub leaves_bytes: Vec<FixedBytes<32>>,
    pub salts: Vec<FixedBytes<32>>,
    pub tree: MerkleTree<AlloyKeccak256>,
}

#[derive(Clone)]
pub struct AlloyKeccak256;
impl Hasher for AlloyKeccak256 {
    type Hash = [u8; 32];
    fn hash(data: &[u8]) -> [u8; 32] {
        keccak256(data).0
    }
}

pub fn derive_doc_seed(
    signer: &PrivateKeySigner,
    leaves: &[String],
) -> Result<B256, alloy::signers::Error> {
    let mut doc_hasher = Keccak256::new();
    for leaf in leaves {
        doc_hasher.update((leaf.len() as u64).to_be_bytes());
        doc_hasher.update(leaf.as_bytes());
    }
    let doc_fingerprint = doc_hasher.finalize();
    let mut msg = Vec::from(b"filever-deterministic-salt-v1:");
    msg.extend_from_slice(doc_fingerprint.as_slice());
    let signature = signer.sign_message_sync(&msg)?;
    Ok(keccak256(signature.as_bytes()))
}

pub fn derive_leaf_salt(master_seed: B256, index: u64) -> FixedBytes<32> {
    let mut hasher = Keccak256::new();
    hasher.update(b"filever-leaf-salt:");
    hasher.update(master_seed.as_slice());
    hasher.update(index.to_be_bytes());
    hasher.finalize()
}
