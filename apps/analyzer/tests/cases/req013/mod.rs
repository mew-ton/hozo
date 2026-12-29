//! `Requirement.ANALYZER_REQ13` のケース。

mod part1;
mod part2;
mod part3;

use super::*;

pub(super) fn analyzer_req13(t: &mut Suite) {
    part1::cases(t);
    part2::cases(t);
    part3::cases(t);
}
