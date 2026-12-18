pragma solidity ^0.8.13;

import {Test} from "forge-std/Test.sol";
import {FileRegister} from "../src/FileRegistry.sol";

contract FileRegisterTest is Test {
    FileRegister public fr;
    FileRegister public paid_fr;
    address public user = makeAddr("user");
    enum HashType {
        RawFileHash,
        MerkleRoot
    }
    event AnchorRecord(address indexed user, bytes32 indexed hashValue, HashType recordType, uint256 timestamp);

    function setUp() public {
        fr = new FileRegister();
        paid_fr = new FileRegister();
        fr.modifyPermissions(user, true);
        paid_fr.modifyPermissions(user, true);
        vm.deal(user, 1 ether);
        paid_fr.setCost(1 wei);
    }

    function testFuzz_modifyPermissions(address _user, bool allowed) public {
        fr.modifyPermissions(_user, allowed);
        assertEq(fr.isAllowed(_user), allowed);
    }

    function testFuzz_uploadHash(bytes32 fileHash, uint256 time) public {
        vm.warp(time);
        vm.expectEmit(true, true, false, true, address(fr));
        emit AnchorRecord(user, fileHash, HashType.RawFileHash, time);
        vm.prank(user);
        fr.uploadHash(fileHash);
    }

    function testFuzz_uploadRoot(bytes32 fileRoot, uint256 time) public {
        vm.warp(time);
        vm.expectEmit(true, true, false, true, address(fr));
        emit AnchorRecord(user, fileRoot, HashType.MerkleRoot, time);
        vm.prank(user);
        fr.uploadRoot(fileRoot);
    }

    function test_UploadHash_TransfersFeesCorrectly() public {
        bytes32 hash = keccak256("paid-file");
        uint256 userBalanceBefore = user.balance;
        uint256 contractBalanceBefore = address(paid_fr).balance;
        uint256 fee = paid_fr.getCost();
        vm.prank(user);
        paid_fr.uploadHash{value: fee}(hash);
        assertEq(user.balance, userBalanceBefore - fee);
        assertEq(address(paid_fr).balance, contractBalanceBefore + fee);
    }
}
