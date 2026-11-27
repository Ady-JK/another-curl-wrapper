//! Checks run against the local test server (`make server`).
//!
//! Each check sends one request and compares the outcome with an expectation.
//! This module is pure logic with no I/O, so every rule is unit-tested.

mod catalog;
mod evaluate;

pub use catalog::{Check, Expectation, TEST_LAB_BASE_URL, TEST_LAB_CHECKS, test_lab_request};
pub use evaluate::{CheckResult, describe, evaluate};
