use std::any::Any;
use std::iter::from_fn;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{Builder, ScopedJoinHandle, available_parallelism, scope};

pub fn each<R: Send>(
    count: usize,
    work: impl Fn(usize) -> Option<R> + Sync,
) -> Result<Vec<R>, Box<dyn Any + Send>> {
    let next = AtomicUsize::new(0);
    let aside = crate::ffi::aside();
    let cpus = available_parallelism().map_or(1, |n| n.get());
    let mut workers = cpus.div_ceil(2);
    if !aside && crate::light::eye().is_some() {
        workers = workers.max(cpus.saturating_sub(1).min(8));
    }
    let helper = || {
        if aside {
            crate::ffi::step_aside();
        }
        let step = || {
            let i = next.fetch_add(1, Ordering::Relaxed);
            Some((i, work((i < count).then_some(i)?)?))
        };
        from_fn(step).collect::<Vec<_>>()
    };
    let results = scope(|scope| {
        let running: Vec<_> = (1..workers.min(count))
            .map_while(|_| Builder::new().spawn_scoped(scope, helper).ok())
            .collect();
        let own = catch_unwind(AssertUnwindSafe(helper));
        let others = running.into_iter().map(ScopedJoinHandle::join);
        others.chain([own]).collect::<Vec<_>>()
    });
    let results = results.into_iter().collect::<Result<Vec<_>, _>>()?;
    let mut done: Vec<(usize, R)> = results.into_iter().flatten().collect();
    done.sort_by_key(|(i, _)| *i);
    Ok(done.into_iter().map(|(_, one)| one).collect())
}

pub fn all<R: Send>(count: usize, portion: usize, work: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let portions = each(count.div_ceil(portion), |n| {
        let from = n * portion;
        Some(
            (from..count.min(from + portion))
                .map(&work)
                .collect::<Vec<_>>(),
        )
    });
    let portions = portions.unwrap_or_else(|panic| resume_unwind(panic));
    portions.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_hands_keep_the_order_and_stop_together() {
        assert_eq!(
            all(1000, 7, |i| i * 2),
            (0..1000).map(|i| i * 2).collect::<Vec<_>>()
        );
        assert!(all(0, 7, |i| i).is_empty());
        let some = each(100_000, |i| (i < 50).then_some(i)).unwrap_or_default();
        assert_eq!(some, (0..50).collect::<Vec<_>>());
        for _ in 0..50 {
            assert!(each(99, |i| (i % 2 == 0).then_some(9 / (i % 4))).is_err());
        }
    }
}
