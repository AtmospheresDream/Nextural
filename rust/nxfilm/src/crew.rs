use crate::Wrong;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{available_parallelism, scope};

pub fn hands() -> usize {
    available_parallelism().map_or(2, |n| n.get().div_ceil(2).clamp(2, 8))
}

pub fn each<R: Send>(
    count: usize,
    work: impl Fn(usize) -> Result<R, Wrong> + Sync,
) -> Result<Vec<R>, Wrong> {
    let next = AtomicUsize::new(0);
    let helper = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= count {
                return Ok(done);
            }
            match work(i) {
                Ok(one) => done.push((i, one)),
                Err(e) => {
                    next.store(count, Ordering::Relaxed);
                    return Err(e);
                }
            }
        }
    };
    let results = scope(|scope| {
        let all: Vec<_> = (0..hands().min(count))
            .map(|_| scope.spawn(helper))
            .collect();
        all.into_iter().map(|one| one.join()).collect::<Vec<_>>()
    });
    let mut done = Vec::with_capacity(count);
    for result in results {
        done.extend(result.map_err(|_| Wrong::new("film", "A thread stopped.".into()))??);
    }
    done.sort_by_key(|(i, _)| *i);
    Ok(done.into_iter().map(|(_, one)| one).collect())
}
