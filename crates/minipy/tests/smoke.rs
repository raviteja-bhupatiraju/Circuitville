mod common;
use common::*;

#[test]
fn hello() {
    assert_eq!(out("print('hi', 1+2)"), "hi 3\n");
}
