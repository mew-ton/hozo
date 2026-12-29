//! `Requirement.CLI_REQ11` のケース。

mod part1;
mod part2;
mod part3;
mod part4;
mod part5;
mod part6;

use super::*;

pub(super) fn cli_req11(t: &mut Suite) {
    part1::cases(t);
    part2::cases(t);
    part3::cases(t);
    part4::cases(t);
    part5::cases(t);
    part6::cases(t);
}
