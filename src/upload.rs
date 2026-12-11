use std::io::{self, Read};

use alloy::{
    network::EthereumWallet,
    primitives::{Address, B256, Keccak256},
    providers::ProviderBuilder,
    signers::local::PrivateKeySigner,
};

use crate::{
    core::{
        FileFileData,
        FileRegister::{self},
        MerkleFileData, ReceiptFile, UploadData,
    },
    error::FileverError,
};

pub fn hash_reader<R: Read>(mut reader: R) -> io::Result<B256> {
    let mut hasher = Keccak256::new();
    let mut buffer = [0u8; 8192];
    loop {
        let bytes_read = reader.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }
    return Ok(hasher.finalize());
}

pub async fn submit_upload(
    upload_data: UploadData,
    private_key: PrivateKeySigner,
    connection_string: &str,
    contract_address: Address,
) -> Result<ReceiptFile, FileverError> {
    let wallet = EthereumWallet::from(private_key.clone());
    let provider = match ProviderBuilder::new()
        .wallet(wallet)
        .connect(connection_string)
        .await
    {
        Ok(p) => p,
        Err(e) => return Err(FileverError::TransportError(e)),
    };
    let contract = FileRegister::new(contract_address, provider);
    let cost = match contract.getCost().call().await {
        Ok(c) => c,
        Err(e) => return Err(FileverError::ContractError(e)),
    };
    let transaction = match upload_data {
        UploadData::File(bytes) => {
            match contract
                .uploadHash(bytes)
                .value(cost)
                .from(private_key.address())
                .send()
                .await
            {
                Ok(tx) => tx,
                Err(e) => return Err(FileverError::ContractError(e)),
            }
        }
        UploadData::Merkle(ref merkle_data) => {
            match contract
                .uploadRoot(merkle_data.root)
                .value(cost)
                .from(private_key.address())
                .send()
                .await
            {
                Ok(tx) => tx,
                Err(e) => return Err(FileverError::ContractError(e)),
            }
        }
    };
    let receipt = match transaction.get_receipt().await {
        Ok(r) => r,
        Err(e) => return Err(FileverError::PendingTransactionError(e)),
    };
    let receipt_data = match upload_data {
        UploadData::Merkle(merkle_data) => ReceiptFile::Merkle(MerkleFileData {
            root: merkle_data.root,
            contract_address: contract_address,
            uploader_address: receipt.from,
            tx_hash: receipt.transaction_hash,
            leaves_strings: merkle_data.leaves_strings,
            leaves_bytes: merkle_data.leaves_bytes,
            salts: merkle_data.salts,
        }),
        UploadData::File(file_bytes) => ReceiptFile::File(FileFileData {
            hash: file_bytes,
            contract_address,
            uploader_address: receipt.from,
            tx_hash: receipt.transaction_hash,
        }),
    };
    return Ok(receipt_data);
}
