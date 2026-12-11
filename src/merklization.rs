use alloy::{
    primitives::{B256, FixedBytes, Keccak256, keccak256},
    signers::{Signer, SignerSync},
};
use rs_merkle::{Hasher, MerkleTree};

use crate::{
    core::{AlloyKeccak256, MerkleData},
    error::FileverError,
};

pub fn merklize_items<S>(
    items: &[S],
    signer: &(impl Signer + SignerSync),
) -> Result<MerkleData, FileverError>
where
    S: AsRef<str>,
{
    let master_seed = derive_doc_seed(signer, items)?;
    let mut salts: Vec<FixedBytes<32>> = Vec::with_capacity(items.len());
    let leaves: Vec<[u8; 32]> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let item = item.as_ref();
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
        None => return Err(FileverError::RootCreationError),
    };
    let merkle_data = MerkleData {
        leaves_bytes: leaves.into_iter().map(FixedBytes::from).collect(),
        leaves_strings: items.iter().map(|s| s.as_ref().to_owned()).collect(),
        salts,
        root: FixedBytes::from(root),
        tree: merkle_tree,
    };
    Ok(merkle_data)
}
pub fn derive_doc_seed<S>(
    signer: &(impl Signer + SignerSync),
    leaves: &[S],
) -> Result<B256, alloy::signers::Error>
where
    S: AsRef<str>,
{
    let mut doc_hasher = Keccak256::new();
    for leaf in leaves {
        let leaf = leaf.as_ref();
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
