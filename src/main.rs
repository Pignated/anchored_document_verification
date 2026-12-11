use crate::{
    core::{FileRegister, UploadData},
    file_io::{save_proof_file, save_proof_file_as, save_receipt_file},
    search::Searcher,
    upload::{hash_reader, submit_upload},
};
use std::str::FromStr;
use std::{fs::File, io::BufReader, path::PathBuf};

use alloy::{
    hex::FromHexError,
    primitives::Address,
    signers::local::{LocalSignerError, PrivateKeySigner},
};
use clap::{
    Arg, ArgAction, Command, arg,
    builder::{RangedU64ValueParser, ValueParser},
    value_parser,
};

use crate::{
    json_parser::merklize_json,
    verification::{CONNECTION_STRING, CONTRACT_ADDRESS},
};
mod core;
mod error;
mod file_io;
mod json_parser;
mod merklization;
mod search;
mod upload;
mod verification;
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
            let mut searcher = match Searcher::new(CONNECTION_STRING, CONTRACT_ADDRESS).await {
                Ok(s) => s,
                Err(error::FileverError::TransportError(e)) => {
                    eprintln!("{e}");
                    return Err(());
                }
                Err(_e) => {
                    eprintln!("Need full error implementation");
                    todo!()
                }
            };
            if let Some(address) = search_matches.get_one::<String>("address") {
                match parse_user_address(address) {
                    Ok(addr) => {
                        searcher.set_addr(addr);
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
                searcher.set_from_block(*from);
            } else {
                searcher.set_from_block(0);
            }
            if let Some(to) = search_matches.get_one::<u64>("to-block") {
                searcher.set_to_block(*to);
            }
            let file_flag = search_matches.get_flag("file");
            let merkle_flag = search_matches.get_flag("merkle");
            if file_flag == merkle_flag {
                searcher.set_search_type(search::TypeToSearchFor::Both)
            } else if file_flag {
                searcher.set_search_type(search::TypeToSearchFor::FileOnly);
            } else {
                searcher.set_search_type(search::TypeToSearchFor::MerkleOnly);
            }
            let logs = match searcher.search().await {
                Ok(l) => l,
                Err(_e) => {
                    eprintln!("Search failed! Please implement errors");
                    todo!()
                }
            };

            let mut first = true;
            for log in logs {
                if let Ok(decoded) = log.log_decode::<FileRegister::AnchorRecord>() {
                    let anchor = decoded.inner.data;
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
                            let reader = BufReader::new(file);

                            match hash_reader(reader) {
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
            let receipt_data = match submit_upload(
                upload_data,
                private_key,
                CONNECTION_STRING,
                CONTRACT_ADDRESS,
            )
            .await
            {
                Ok(r) => r,
                Err(_e) => {
                    eprintln!("Failed submitting file upload");
                    todo!();
                }
            };
            let receipt_path = match save_receipt_file(filepath, receipt_data) {
                Ok(path) => path,
                Err(e) => {
                    eprintln!("Failed saving receipt file: {e}");
                    return Err(());
                }
            };

            println!("Transaction confirmed: {}", receipt_data.transaction_hash());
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
