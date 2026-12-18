.PHONY: all build build-contracts build-rust test test-contracts test-russt anvil-start anvil-stop clean


all: build
build: build-contracts build-rust
build-contracts: 
	forge build
build-rust:
	cargo build
test: test-contracts test-rust

test-contracts:
	forge test
test-rust: build-contracts
	cargo test
anvil-start:
	start-anvil

anvil-stop:
	stop-anvil
clean:
	forge clean
	cargo clean
purge-anvil:
	-stop-anvil
	rm -rf .anvil
