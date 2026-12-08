use alloy::primitives::{Address, FixedBytes};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct DisclosedLeaf {
    pub index: u64,
    pub data: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ProofFile {
    pub contract_address: Address,
    pub uploader_address: Address,
    pub merkle_root: FixedBytes<32>,
    pub leaves_data: Vec<DisclosedLeaf>,
    pub total_leaves: u64,
    pub proof: Vec<FixedBytes<32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<FixedBytes<32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_number: Option<u64>,
}
