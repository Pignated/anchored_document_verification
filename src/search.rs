use alloy::{
    primitives::Address,
    providers::{DynProvider, Provider, ProviderBuilder},
    rpc::types::Log,
};

use crate::{
    core::FileRegister::{self, FileRegisterInstance},
    error::FileverError,
};

pub struct Searcher {
    pub type_to_search_for: TypeToSearchFor,
    pub from_block: Option<u64>,
    pub to_block: Option<u64>,
    pub addr: Option<Address>,
    pub contract: FileRegisterInstance<DynProvider>,
}
pub enum TypeToSearchFor {
    FileOnly,
    MerkleOnly,
    Both,
}
impl Searcher {
    pub async fn new(
        connection_string: &str,
        contract_addr: Address,
    ) -> Result<Self, FileverError> {
        let provider = match ProviderBuilder::new().connect(connection_string).await {
            Ok(p) => p.erased(),
            Err(e) => return Err(FileverError::TransportError(e)),
        };
        let contract = FileRegister::new(contract_addr, provider);
        return Ok(Searcher {
            type_to_search_for: TypeToSearchFor::Both,
            from_block: None,
            to_block: None,
            addr: None,
            contract,
        });
    }
    pub fn set_search_type(&mut self, type_to_search: TypeToSearchFor) {
        self.type_to_search_for = type_to_search
    }
    pub fn set_to_block(&mut self, to_block: u64) {
        self.to_block = Some(to_block);
    }
    pub fn set_from_block(&mut self, from_block: u64) {
        self.from_block = Some(from_block);
    }
    pub fn set_addr(&mut self, addr: Address) {
        self.addr = Some(addr);
    }
    pub async fn search(&mut self) -> Result<Vec<Log>, FileverError> {
        let mut filter = self.contract.AnchorRecord_filter();
        if let Some(addr) = self.addr {
            filter = filter.topic1(addr);
        }
        if let Some(to_block) = self.to_block {
            filter = filter.to_block(to_block);
        }
        if let Some(from_block) = self.from_block {
            filter = filter.from_block(from_block);
        }
        let mut logs = match self.contract.provider().get_logs(&filter.filter).await {
            Ok(logs) => logs,
            Err(e) => return Err(FileverError::TransportError(e)),
        };
        logs = logs
            .into_iter()
            .filter(|l| {
                if let Ok(decoded) = l.log_decode::<FileRegister::AnchorRecord>() {
                    let anchor = decoded.inner.data;
                    match self.type_to_search_for {
                        TypeToSearchFor::FileOnly => {
                            return anchor.recordType == FileRegister::HashType::RawFileHash;
                        }
                        TypeToSearchFor::MerkleOnly => {
                            return anchor.recordType == FileRegister::HashType::MerkleRoot;
                        }
                        TypeToSearchFor::Both => return true,
                    }
                } else {
                    return false;
                }
            })
            .collect();
        return Ok(logs);
    }
}
