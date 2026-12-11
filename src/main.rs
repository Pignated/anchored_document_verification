use crate::file_io::{save_proof_file, save_proof_file_as, save_receipt_file};
use std::{
    fmt,
    fs::File,
    io::{self, BufRead, BufReader},
    path::PathBuf,
    str::FromStr,
};

use alloy::{
    hex::FromHexError,
    network::{EthereumWallet, ReceiptResponse},
    primitives::{Address, B256, FixedBytes, Keccak256},
    providers::{Provider, ProviderBuilder},
    signers::local::{LocalSignerError, PrivateKeySigner},
    sol,
};
use clap::{
    Arg, ArgAction, Command, arg,
    builder::{RangedU64ValueParser, ValueParser},
    value_parser,
};
use serde::{Deserialize, Serialize};

use crate::{
    json_parser::{MerkleData, merklize_json},
    verification::{CONNECTION_STRING, CONTRACT_ADDRESS},
};
mod file_io;
mod json_parser;
mod verification;
sol!(
    #[sol(rpc)]
    "foundry/src/FileRegistry.sol"
);
fn parse_user_address(input: &str) -> Result<Address, FromHexError> {
    let clean_input = input.trim();
    Address::from_str(clean_input)
}
fn parse_private_key(input: &str) -> Result<PrivateKeySigner, LocalSignerError> {
    let clean_input = input.trim();
    PrivateKeySigner::from_str(clean_input)
}

#[tokio::main]
async fn main() -> Result<(), ()> {
    let cmd = Command::new("filever")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .bin_name("filever")
        .subcommand(
            Command::new("search")
                .about("Search for specific transactions")
                .arg(
                    arg!(-a --address <ADDRESS> "user address")
                        .required(false)
                        .value_parser(value_parser!(String)),
                )
                .arg(
                    Arg::new("from-block")
                        .long("from-block")
                        .help("The block to start the query at")
                        .required(false)
                        .value_parser(RangedU64ValueParser::<u64>::new()),
                )
                .arg(
                    Arg::new("to-block")
                        .long("to-block")
                        .help("The block to end the query at")
                        .required(false)
                        .value_parser(RangedU64ValueParser::<u64>::new()),
                )
                .arg(
                    Arg::new("file")
                        .short('f')
                        .long("file")
                        .help("Show only events referring to file hashes")
                        .required(false)
                        .action(ArgAction::SetTrue),
                )
                .arg(
                    Arg::new("merkle")
                        .short('m')
                        .long("merkle")
                        .help("Show only events referring to merkle roots")
                        .required(false)
                        .action(ArgAction::SetTrue),
                ),
        )
        .subcommand(
            Command::new("upload")
                .subcommand(
                    Command::new("file").about("upload a file hash").arg(
                        Arg::new("filepath")
                            .value_parser(ValueParser::path_buf())
                            .help("Path to file"),
                    ),
                )
                .subcommand(
                    Command::new("merkle").about("upload a merkle root").arg(
                        Arg::new("filepath")
                            .value_parser(ValueParser::path_buf())
                            .help("Path to file"),
                    ),
                )
                .arg(
                    Arg::new("priv_key")
                        .short('k')
                        .long("private-key")
                        .alias("pk")
                        .value_parser(ValueParser::string())
                        .help("Uploader's private key")
                        .global(true),
                ),
        )
        .subcommand(
            Command::new("proof")
                .subcommand(
                    Command::new("verify").arg(
                        Arg::new("file")
                            .short('f')
                            .long("file")
                            .required(true)
                            .value_parser(ValueParser::path_buf())
                            .help("Proof file to verify"),
                    ),
                )
                .subcommand(
                    Command::new("generate")
                        .arg(
                            Arg::new("file")
                                .short('f')
                                .long("file")
                                .required(true)
                                .help("File from which to generate proof")
                                .value_parser(ValueParser::path_buf()),
                        )
                        .arg(
                            Arg::new("indices")
                                .short('i')
                                .long("indices")
                                .required(true)
                                .num_args(1..)
                                .value_delimiter(',')
                                .value_parser(RangedU64ValueParser::<u64>::new())
                                .help(
                                    "Indicies to create the proof on (e.g. -i 1 2 3 or -i 1,2,3 )",
                                ),
                        )
                        .arg(
                            Arg::new("out")
                                .short('o')
                                .long("out")
                                .help("File to output the proof into")
                                .required(false)
                                .value_parser(ValueParser::path_buf()),
                        ),
                ),
        );
    let matches = cmd.get_matches();
    match matches.subcommand() {
        Some(("search", search_matches)) => {
            let provider = match ProviderBuilder::new().connect(CONNECTION_STRING).await {
                Ok(p) => p,
                Err(_) => {
                    eprintln!("Couldn't connect to {CONNECTION_STRING}");
                    return Err(());
                }
            };
            let contract = FileRegister::new(CONTRACT_ADDRESS, provider.clone());
            let mut filter = contract.AnchorRecord_filter();
            if let Some(address) = search_matches.get_one::<String>("address") {
                match parse_user_address(address) {
                    Ok(addr) => {
                        filter = filter.topic1(addr);
                    }
                    Err(e) => {
                        match e {
                            FromHexError::InvalidHexCharacter { c, index } => {
                                eprintln!(
                                    "Invalid hex character in address: index: {index}, char: {c}"
                                )
                            }
                            FromHexError::InvalidStringLength | FromHexError::OddLength => {
                                eprintln!("Must be 32 bytes worth of hex")
                            }
                        };
                        return Err(());
                    }
                }
            }
            if let Some(from) = search_matches.get_one::<u64>("from-block") {
                filter = filter.from_block(*from);
            } else {
                filter = filter.from_block(0);
            }
            if let Some(to) = search_matches.get_one::<u64>("to-block") {
                filter = filter.to_block(*to);
            }
            let file_flag = search_matches.get_flag("file");
            let merkle_flag = search_matches.get_flag("merkle");
            let logs = match contract.provider().get_logs(&filter.filter).await {
                Ok(logs) => logs,
                Err(_) => {
                    println!("Failed sending request to provider");
                    return Err(());
                }
            };

            let mut first = true;
            for log in logs {
                if let Ok(decoded) = log.log_decode::<FileRegister::AnchorRecord>() {
                    let anchor = decoded.inner.data;
                    match anchor.recordType {
                        FileRegister::HashType::MerkleRoot => {
                            if file_flag && !merkle_flag {
                                continue;
                            }
                        }
                        FileRegister::HashType::RawFileHash => {
                            if merkle_flag && !file_flag {
                                continue;
                            }
                        }
                        FileRegister::HashType::__Invalid => {
                            continue; //Should never happen
                        }
                    }
                    if first {
                        first = false
                    } else {
                        println!("--------------------------------------------");
                    }
                    println!("User: {:?}", anchor.user);
                    println!("Hash Value: {:?}", anchor.hashValue);
                    println!("Record Type: {:?}", anchor.recordType);
                    let unix_seconds = anchor.timestamp.to::<u64>() as i64;
                    if let Ok(datetime) = time::OffsetDateTime::from_unix_timestamp(unix_seconds) {
                        println!("Timestamp: {}", datetime);
                    } else {
                        println!("Timestamp: {:?}", anchor.timestamp);
                    }
                }
            }
        }

        Some(("upload", upload_matches)) => {
            let private_key: PrivateKeySigner;
            if let Some(upload_pk_str) = upload_matches.get_one::<String>("priv_key") {
                match parse_private_key(upload_pk_str) {
                    Ok(key) => {
                        private_key = key;
                    }
                    Err(e) => {
                        eprintln!("Problem reading in private key: {e}");
                        return Err(());
                    }
                }
            } else {
                eprintln!("Missing uploader private key");
                return Err(());
            }
            let filepath: &PathBuf;
            let upload_data = match upload_matches.subcommand() {
                Some(("file", file_matches)) => {
                    if let Some(fp) = file_matches.get_one::<PathBuf>("filepath") {
                        filepath = fp;
                        if let Ok(file) = File::open(filepath) {
                            let mut reader = BufReader::new(file);
                            let mut hasher = Keccak256::new();
                            let hash_result: io::Result<B256> = (|| {
                                loop {
                                    match reader.fill_buf() {
                                        Ok([]) => break,
                                        Ok(chunk) => {
                                            hasher.update(chunk);
                                            let len = chunk.len();
                                            reader.consume(len);
                                        }
                                        Err(e) => return Err(e),
                                    }
                                }
                                Ok(hasher.finalize())
                            })();
                            match hash_result {
                                Err(_) => {
                                    eprintln!("File read error");
                                    return Err(());
                                }
                                Ok(hash) => UploadData::File(hash),
                            }
                        } else {
                            eprintln!("File not found");
                            return Err(());
                        }
                    } else {
                        eprintln!("File not given");
                        return Err(());
                    }
                }
                Some(("merkle", merkle_matches)) => {
                    match merkle_matches.get_one::<PathBuf>("filepath") {
                        Some(fp) => {
                            //TODO Add error printing for the different merklize_json errors
                            filepath = fp;
                            let merkle_data = match merklize_json(filepath, &private_key) {
                                Ok(data) => data,
                                Err(_) => return Err(()),
                            };
                            UploadData::Merkle(merkle_data)
                        }
                        None => return Err(()),
                    }
                }
                Some((_, _)) | None => {
                    eprintln!("Must use either file or merkle subcommand!!");
                    return Err(());
                }
            };
            let wallet = EthereumWallet::from(private_key.clone());
            let provider = match ProviderBuilder::new()
                .wallet(wallet)
                .connect(CONNECTION_STRING)
                .await
            {
                Ok(p) => p,
                Err(_) => {
                    eprintln!("Couldn't connect to {CONNECTION_STRING}");
                    return Err(());
                }
            };
            let contract = FileRegister::new(CONTRACT_ADDRESS, provider.clone());
            let cost = match contract.getCost().call().await {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("Failed getting the cost of the requested transaction");
                    eprintln!("{e}");
                    return Err(());
                }
            };
            println!("Signer addr: {}", private_key.address());
            let transaction = match upload_data {
                UploadData::File(file_hash) => {
                    match contract
                        .uploadHash(file_hash)
                        .value(cost)
                        .from(private_key.address())
                        .send()
                        .await
                    {
                        Ok(tx) => tx,
                        Err(_) => {
                            //TODO add better error handling here
                            eprintln!("Transaction failed");
                            return Err(());
                        }
                    }
                }
                UploadData::Merkle(ref merkle_data) => {
                    match contract
                        .uploadRoot(merkle_data.root.clone())
                        .value(cost)
                        .from(private_key.address())
                        .send()
                        .await
                    {
                        Ok(tx) => tx,
                        Err(e) => {
                            //TODO add better error handling here
                            eprintln!("Transaction failed: {e}");
                            return Err(());
                        }
                    }
                }
            };
            let receipt = match transaction.get_receipt().await {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Transaction failed while waiting for receipt: {e}");
                    return Err(());
                }
            };
            let receipt_file_data = match upload_data {
                UploadData::Merkle(merkle_data) => ReceiptFile::Merkle(MerkleFileData {
                    root: merkle_data.root,
                    contract_address: receipt
                        .to
                        .expect("Transaction should have a 'to' address for a contract call"),
                    uploader_address: receipt.from,
                    tx_hash: receipt.transaction_hash,
                    leaves_strings: merkle_data.leaves_strings,
                    leaves_bytes: merkle_data.leaves_bytes,
                    salts: merkle_data.salts,
                }),
                UploadData::File(fixed_bytes) => ReceiptFile::File(FileFileData {
                    hash: fixed_bytes,
                    contract_address: receipt
                        .to
                        .expect("Transaction should have a 'to' address for a contract call"),
                    uploader_address: receipt.from,
                    tx_hash: receipt.transaction_hash,
                }),
            };
            let receipt_path = match save_receipt_file(filepath, receipt_file_data) {
                Ok(path) => path,
                Err(e) => {
                    eprintln!("Failed saving receipt file: {e}");
                    return Err(());
                }
            };
            println!("Transaction confirmed: {}", receipt.transaction_hash());
            println!("Receipt saved to {}", receipt_path.display());
        }
        Some(("proof", proof_matches)) => match proof_matches.subcommand() {
            Some(("verify", verify_matches)) => {
                let proof_path = verify_matches
                    .get_one::<PathBuf>("file")
                    .expect("file argument is required for verification");
                match verification::verify_proof_file(proof_path).await {
                    Ok(disclosed_leaves) => {
                        println!("Proof verified successfully!!");
                        println!("----------------------------------------------------");
                        for leaf in disclosed_leaves {
                            println!("[Index {}] {}", leaf.index, leaf.data);
                        }
                    }
                    Err(_e) => {
                        eprintln!("Failed to verify!");
                        todo!();
                    }
                }
            }
            Some(("generate", generate_matches)) => {
                let receipt_path = generate_matches
                    .get_one::<PathBuf>("file")
                    .expect("file argument is required for proof generation");
                let mut indices: Vec<u64> = generate_matches
                    .get_many::<u64>("indices")
                    .expect("Must add indices for proof to be generated")
                    .copied()
                    .collect();
                indices.sort_unstable();
                indices.dedup();
                let proof_file = match verification::generate_proof_file(receipt_path, indices) {
                    Ok(pf) => pf,
                    Err(_e) => {
                        eprintln!("Failed to generate proof: #TODO: ADD ERROR PRINTING");
                        todo!();
                    }
                };
                match match generate_matches.get_one::<PathBuf>("out") {
                    Some(path) => save_proof_file_as(proof_file, path),
                    None => save_proof_file(receipt_path, proof_file),
                } {
                    Ok(saved_path) => {
                        println!("Saved proof to: {}", saved_path.display());
                    }
                    Err(_e) => {
                        eprintln!("Saving proof failed");
                        todo!();
                    }
                };
            }
            Some((_, _)) | None => {
                eprintln!("proof must be followed by subcommand verify or generate");
                return Err(());
            }
        },
        Some((_, _)) => {
            println!("");
        }
        None => eprintln!("No arguments provided"),
    }
    Ok(())
}

impl fmt::Debug for FileRegister::HashType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileRegister::HashType::MerkleRoot => write!(f, "Merkle Root"),
            FileRegister::HashType::RawFileHash => write!(f, "File Hash"),
            FileRegister::HashType::__Invalid => write!(f, "Invalid"),
        }
    }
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
