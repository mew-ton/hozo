//! 設定の `projects` をたどった結果（`Reach`）の判定。

use std::collections::{HashMap, HashSet, VecDeque};

use crate::generated::{Blocked, Opened, Other, Reach, Ring};

fn project<'a>(reach: &'a Reach, dir: &str) -> Option<&'a Opened> {
    reach.projects.iter().find(|project| project.dir == dir)
}

/// `from` から届くディレクトリと、その一つ手前のディレクトリ。並びは近い順で、同じ近さは `reads` の順。
fn reachable<'a>(reach: &'a Reach, from: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut found: Vec<(&str, &str)> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut waiting: VecDeque<&str> = VecDeque::from([from]);
    while let Some(at) = waiting.pop_front() {
        let reads = project(reach, at).map_or(&[][..], |project| &project.reads);
        for next in reads {
            if seen.insert(next) {
                found.push((next, at));
                waiting.push_back(next);
            }
        }
    }
    found
}

fn reaches(reach: &Reach, from: &str, to: &str) -> bool {
    reachable(reach, from).iter().any(|(dir, _)| *dir == to)
}

/// 直接の相手 `dir` が、読む側に戻る輪の上にあるか。
fn on_ring(reach: &Reach, dir: &str) -> bool {
    dir == reach.own || reaches(reach, dir, &reach.own)
}

pub(crate) fn rings(reach: &Reach) -> Vec<Ring> {
    let own = reach.own.as_str();
    let mut found = Vec::new();
    for dir in &reach.direct {
        if dir == own {
            found.push(Ring {
                dirs: vec![own.to_string(), own.to_string()],
            });
            continue;
        }
        let before: HashMap<&str, &str> = reachable(reach, dir).into_iter().collect();
        if !before.contains_key(own) {
            continue;
        }
        let mut at = own;
        let mut back = vec![own];
        while at != dir.as_str() {
            at = before[at];
            back.push(at);
        }
        back.push(own);
        back.reverse();
        found.push(Ring {
            dirs: back.into_iter().map(str::to_string).collect(),
        });
    }
    found
}

pub(crate) fn faulty(reach: &Reach) -> Vec<String> {
    let broken = |project: &Opened| match &project.loaded {
        None => true,
        Some(loaded) => !loaded.diagnostics.is_empty() || !project.diagnostics.is_empty(),
    };
    reach
        .projects
        .iter()
        .filter(|project| broken(project) || reaches(reach, &project.dir, &project.dir))
        .map(|project| project.dir.clone())
        .collect()
}

pub(crate) fn blocked(reach: &Reach, faults: &[String]) -> Vec<Blocked> {
    let mut found = Vec::new();
    for dir in &reach.direct {
        if on_ring(reach, dir) {
            continue;
        }
        let beyond = reachable(reach, dir);
        let near = std::iter::once(dir.as_str()).chain(beyond.iter().map(|(at, _)| *at));
        if let Some(at) = near.into_iter().find(|at| faults.iter().any(|f| f == at)) {
            found.push(Blocked {
                dir: dir.clone(),
                at: at.to_string(),
            });
        }
    }
    found
}

pub(crate) fn newly_blocked(reach: &Reach, faults: &[String]) -> Vec<Blocked> {
    let known = blocked(reach, &faulty(reach));
    let mut found = blocked(reach, faults);
    found.retain(|late| !known.iter().any(|early| early.dir == late.dir));
    found
}

pub(crate) fn readable(reach: &Reach, faults: &[String]) -> Vec<Other> {
    let stuck = blocked(reach, faults);
    let mut kept: HashSet<&str> = HashSet::new();
    for dir in &reach.direct {
        if on_ring(reach, dir) || stuck.iter().any(|found| found.dir == *dir) {
            continue;
        }
        kept.insert(dir);
        kept.extend(reachable(reach, dir).into_iter().map(|(at, _)| at));
    }
    reach
        .projects
        .iter()
        .filter(|project| kept.contains(project.dir.as_str()))
        .map(|project| Other {
            dir: project.dir.clone(),
            direct: reach.direct.contains(&project.dir),
            files: project.files.clone(),
        })
        .collect()
}

pub(crate) fn ring_message(ring: &Ring) -> String {
    format!(
        "`hozo.projects` が、輪になっている: {}（プロジェクトは、自分を読めない。互いにも、読めない）",
        ring.dirs.join(" → ")
    )
}

pub(crate) fn blocked_message(found: &Blocked, reach: &Reach) -> String {
    let at = &found.at;
    let mistaken = |project: &Opened| {
        let loaded = project.loaded.as_ref();
        !project.diagnostics.is_empty() || loaded.is_some_and(|l| !l.diagnostics.is_empty())
    };
    let why = match project(reach, at) {
        _ if at.starts_with('/') => format!("{at} は、`/` で始まる（相対パスで書く）"),
        Some(project) if project.loaded.is_none() => format!("{at} に、`hozo.toml` がない"),
        Some(project) if mistaken(project) => format!("{at} の設定に、誤りがある"),
        Some(project) if reaches(reach, &project.dir, &project.dir) => {
            format!("{at} の `projects` が、輪になっている")
        }
        _ => format!("{at} の仕様に、誤りがある（読む側の語彙で、読む）"),
    };
    format!(
        "`hozo.projects` の {} を読めない: {why}。中身は、そのプロジェクトで確かめる",
        found.dir
    )
}
