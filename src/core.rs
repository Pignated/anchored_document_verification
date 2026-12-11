use alloy::{
    primitives::{Address, FixedBytes, keccak256},
    sol,
};
use rs_merkle::{Hasher, MerkleTree};
use serde::{Deserialize, Serialize};

sol!(
    #[sol(rpc, all_derives)]
    "foundry/src/FileRegistry.sol"
);

pub enum UploadType {
    FileHash,
    MerkleRoot,
}
pub enum UploadData {
    Merkle(MerkleData),
    File(FixedBytes<32>),
}
#[derive(Serialize, Deserialize)]
pub struct MerkleFileData {
    pub root: FixedBytes<32>,
    pub contract_address: Address,
    pub uploader_address: Address,
    pub tx_hash: FixedBytes<32>,
    pub leaves_strings: Vec<String>,
    pub leaves_bytes: Vec<FixedBytes<32>>,
    pub salts: Vec<FixedBytes<32>>,
}
#[derive(Serialize, Deserialize)]
pub struct FileFileData {
    pub hash: FixedBytes<32>,
    pub contract_address: Address,
    pub uploader_address: Address,
    pub tx_hash: FixedBytes<32>,
}
#[derive(Serialize, Deserialize)]
pub enum ReceiptFile {
    Merkle(MerkleFileData),
    File(FileFileData),
}
impl ReceiptFile {
    pub fn transaction_hash(&self) -> FixedBytes<32> {
        match self {
            ReceiptFile::Merkle(merkle_file_data) => merkle_file_data.tx_hash,
            ReceiptFile::File(file_file_data) => file_file_data.tx_hash,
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
