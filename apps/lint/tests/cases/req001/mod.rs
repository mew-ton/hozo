//! `Requirement.LINT_REQ1` のケース。

mod part1;
mod part2;
mod part3;
mod part4;
mod part5;

use super::*;

pub(super) fn lint_req1(t: &mut Suite) {
    part1::cases(t);
    part2::cases(t);
    part3::cases(t);
    part4::cases(t);
    part5::cases(t);
}
