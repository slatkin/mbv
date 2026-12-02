//! Pure-helper tests for the worker: the RPC version check owns the contract
//! that only major version 23 is accepted.

use serde_json::json;

use crate::error::SnapcastError;
use crate::worker::handshake::check_rpc_version;

#[test]
fn accepts_major_23() {
    assert_eq!(
        check_rpc_version(&json!({"major": 23, "minor": 0, "patch": 0})),
        Ok(())
    );
}

#[test]
fn refuses_other_major() {
    assert_eq!(
        check_rpc_version(&json!({"major": 24, "minor": 0, "patch": 0})),
        Err(SnapcastError::UnsupportedRpcVersion)
    );
}

#[test]
fn missing_major_is_malformed() {
    assert!(matches!(
        check_rpc_version(&json!({"minor": 0})),
        Err(SnapcastError::MalformedFrame { .. })
    ));
}
