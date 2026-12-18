pragma solidity ^0.8.20;

// SPDX-License-Identifier: MIT
contract FileRegister {
    address public owner;
    enum HashType {
        RawFileHash,
        MerkleRoot
    }
    uint256 public cost = 0 ether;
    mapping(address => bool) public isAllowed;
    bool public active;
    event AnchorRecord(address indexed user, bytes32 indexed hashValue, HashType recordType, uint256 timestamp);
    event IsAllowedUpdated(address indexed user, bool allowed);
    modifier isOwner() {
        require(msg.sender == owner, "Not Authorized");
        _;
    }
    modifier canAfford() {
        require(msg.value >= cost, "Insufficient Payment");
        _;
    }
    modifier userAllowed() {
        require(isAllowed[msg.sender], "Not Authorized");
        _;
    }
    modifier isActive() {
        require(active);
        _;
    }

    function uploadHash(bytes32 fileHash) external payable canAfford userAllowed isActive {
        emit AnchorRecord(msg.sender, fileHash, HashType.RawFileHash, block.timestamp);
    }

    function uploadRoot(bytes32 merkleRoot) external payable canAfford userAllowed isActive {
        emit AnchorRecord(msg.sender, merkleRoot, HashType.MerkleRoot, block.timestamp);
    }

    function modifyPermissions(address user, bool allowed) external isOwner {
        isAllowed[user] = allowed;
        emit IsAllowedUpdated(user, allowed);
    }

    function setCost(uint256 _cost) external isOwner {
        cost = _cost;
    }

    function withdrawFees() external isOwner {
        payable(owner).transfer(address(this).balance);
    }

    function getCost() external view returns (uint256) {
        return cost;
    }

    function setActiveState(bool _active) external isOwner {
        active = _active;
    }

    constructor() {
        owner = msg.sender;
        isAllowed[msg.sender] = true;
        active = true;
    }
}
