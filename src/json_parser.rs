use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use alloy::primitives::{FixedBytes, keccak256};
use rand::Rng;
use rs_merkle::{Hasher, MerkleTree};
use serde_json::Value;

pub enum JsonParserErrors {
    FileMustBeJson,
    FileDoesNotExist,
    FileReadFailure,
    SerializationError,
}

pub fn merklize_json(path: impl AsRef<Path>) -> Result<MerkleData, JsonParserErrors> {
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
    let mut rng = rand::rng();
    flatten_json(&json, String::new(), &mut data);
    let mut salts: Vec<[u8; 32]> = Vec::with_capacity(data.len());
    let leaves: Vec<[u8; 32]> = data
        .iter()
        .map(|item| {
            let mut salt = [0u8; 32];
            rng.fill_bytes(&mut salt);
            salts.push(salt);
            let mut payload = Vec::with_capacity(item.len() + 32);
            payload.extend_from_slice(item.as_bytes());
            payload.extend_from_slice(&salt);
            AlloyKeccak256::hash(item.as_bytes())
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
        salts: salts.into_iter().map(FixedBytes::from).collect(),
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
