use std::{fs, io, path::Path};

use alloy::{
    primitives::{Address, FixedBytes, address},
    providers::{Provider, ProviderBuilder},
    sol_types::SolEvent,
};
use rs_merkle::{Hasher, MerkleProof, MerkleTree};
use serde::{Deserialize, Serialize};

use crate::{
    FileRegister::{self},
    MerkleFileData, ReceiptFile,
    json_parser::AlloyKeccak256,
};
pub static CONNECTION_STRING: &str = "http://127.0.0.1:8545";
pub static CONTRACT_ADDRESS: Address = address!("0x5FbDB2315678afecb367f032d93F642f64180aa3");

#[derive(Debug, Serialize, Deserialize)]
pub struct DisclosedLeaf {
    pub index: u64,
    pub salt: FixedBytes<32>,
    pub data: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ProofFile {
    pub contract_address: Address,
    pub uploader_address: Address,
    pub merkle_root: FixedBytes<32>,
    pub tx_hash: FixedBytes<32>,
    pub leaves_data: Vec<DisclosedLeaf>,
    pub total_leaves: u64,
    pub proof: Vec<u8>,
}

pub enum VerificationError {
    FileDoesNotExist,
    FileReadFailure,
    FileCouldNotBeParsed,
    NotMerkleTreeFile,
    CannotRevealNonexistentFields,
    ProofGenerationError,
    FailedDeserializingProof,
    FailedVerification,
    RPCConnectionFailure,
    TxNotFound,
    TxReverted,
}
pub fn generate_proof_file(
    receipt_file_path: impl AsRef<Path>,
    reveal_indicies: Vec<u64>,
) -> Result<ProofFile, VerificationError> {
    let content = match fs::read_to_string(receipt_file_path) {
        Ok(c) => c,
        Err(e) => match e.kind() {
            io::ErrorKind::NotFound => return Err(VerificationError::FileDoesNotExist),
            _ => return Err(VerificationError::FileReadFailure),
        },
    };
    let receipt: MerkleFileData = match serde_json::from_str::<ReceiptFile>(&content) {
        Ok(r) => match r {
            ReceiptFile::Merkle(merkle_file_data) => merkle_file_data,
            ReceiptFile::File(_) => return Err(VerificationError::NotMerkleTreeFile),
        },
        Err(_) => return Err(VerificationError::FileCouldNotBeParsed),
    };
    let leaf_strings = receipt.leaves_strings.clone();
    let leaf_salts = receipt.salts.clone();
    let leaves_data = reveal_indicies
        .iter()
        .map(|i| {
            if *i >= (leaf_strings.len() as u64) || *i >= (leaf_salts.len() as u64) {
                return Err(VerificationError::CannotRevealNonexistentFields);
            }
            return Ok(DisclosedLeaf {
                index: *i,
                salt: leaf_salts[*i as usize].clone(),
                data: leaf_strings[*i as usize].clone(),
            });
        })
        .collect::<Result<Vec<_>, _>>()?;
    let merkle_tree = MerkleTree::<AlloyKeccak256>::from_leaves(
        &receipt.leaves_bytes.iter().map(|o| o.0).collect::<Vec<_>>(),
    );
    let merkle_proof = merkle_tree.proof(
        &reveal_indicies
            .into_iter()
            .map(usize::try_from)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| return VerificationError::ProofGenerationError)?,
    );
    let merkle_proof_bytes = merkle_proof.to_bytes();
    let proof_file = ProofFile {
        contract_address: receipt.contract_address,
        uploader_address: receipt.uploader_address,
        merkle_root: receipt.root,
        leaves_data,
        total_leaves: leaf_strings.len() as u64,
        proof: merkle_proof_bytes,
        tx_hash: receipt.tx_hash,
    };
    return Ok(proof_file);
}

pub async fn verify_proof_file(
    proof_path: impl AsRef<Path>,
) -> Result<Vec<DisclosedLeaf>, VerificationError> {
    let content = match fs::read_to_string(proof_path) {
        Ok(c) => c,
        Err(e) => match e.kind() {
            io::ErrorKind::NotFound => return Err(VerificationError::FileDoesNotExist),
            _ => return Err(VerificationError::FileReadFailure),
        },
    };
    let proof_file: ProofFile = match serde_json::from_str(&content) {
        Ok(f) => f,
        Err(_) => return Err(VerificationError::FileCouldNotBeParsed),
    };
    let merkle_proof = match MerkleProof::<AlloyKeccak256>::from_bytes(&proof_file.proof) {
        Ok(mp) => mp,
        Err(_) => return Err(VerificationError::FailedDeserializingProof),
    };
    let (leaf_hashes, indices): (Vec<[u8; 32]>, Vec<usize>) = proof_file
        .leaves_data
        .iter()
        .map(|i| {
            let mut payload = Vec::with_capacity(i.data.len() + 32);
            payload.extend_from_slice(i.data.as_bytes());
            payload.extend_from_slice(i.salt.as_slice());
            (AlloyKeccak256::hash(&payload), i.index as usize)
        })
        .collect();
    if merkle_proof.verify(
        proof_file.merkle_root.0,
        &indices,
        &leaf_hashes,
        proof_file.total_leaves as usize,
    ) {
        let provider = match ProviderBuilder::new().connect(CONNECTION_STRING).await {
            Ok(p) => p,
            Err(_) => return Err(VerificationError::RPCConnectionFailure),
        };
        let receipt = provider
            .get_transaction_receipt(proof_file.tx_hash)
            .await
            .map_err(|_| VerificationError::RPCConnectionFailure)?
            .ok_or(VerificationError::TxNotFound)?;
        if !receipt.status() {
            return Err(VerificationError::TxReverted);
        }
        for log in receipt.inner.logs() {
            if log.address() != proof_file.contract_address {
                continue;
            }
            if let Ok(decoded) = FileRegister::AnchorRecord::decode_log(&log.inner) {
                if decoded.user == proof_file.uploader_address
                    && decoded.hashValue == proof_file.merkle_root
                {
                    return Ok(proof_file.leaves_data);
                }
            }
        }
    } else {
        return Err(VerificationError::FailedVerification);
    }
    return Err(VerificationError::FailedVerification);
}
