use std::io;

use alloy::{
    contract::Error, hex::FromHexError, providers::PendingTransactionError,
    transports::TransportError,
};

pub enum FileverError {
    FromHexError(FromHexError),
    TransportError(TransportError),
    ContractError(Error),
    PendingTransactionError(PendingTransactionError),
    SignerError(alloy::signers::Error),
    RootCreationError, //When it fails to generate the merkle root
}
impl From<alloy::signers::Error> for FileverError {
    fn from(value: alloy::signers::Error) -> Self {
        Self::SignerError(value)
    }
}
