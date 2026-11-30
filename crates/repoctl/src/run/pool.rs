use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

/// The number of threads of the pool: one for each CPU core.
pub(crate) fn threads() -> usize {
    thread::available_parallelism().map_or(1, NonZero::get)
}

/// How long the receiver waits for a message before it reports a tick.
const TICK: Duration = Duration::from_millis(100);

/// A message of the pool. `usize` is the index of an item.
pub(crate) enum Message<'a, R> {
    Started(usize),
    Finished(usize, &'a R),
    /// No message came for a while.
    Tick,
}

enum Sent<R> {
    Started(usize),
    Finished(usize, R),
}

/// Applies `work` to each item on at most `threads` threads. The results are in the
/// order of `items`.
pub(crate) fn map<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    run_pool(items, None, threads, false, work, |_| {})
}

/// Like `map`. The calling thread also reports each message to `observe` while the
/// workers run.
#[cfg(test)]
pub(crate) fn map_observed<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
    observe: impl FnMut(Message<'_, R>),
) -> Vec<R> {
    run_pool(items, None, threads, true, work, observe)
}

/// Like `map_observed`, but workers claim items in the index order given by `order`.
/// Results are still returned in the original order of `items`.
pub(crate) fn map_scheduled<T: Sync, R: Send>(
    items: &[T],
    order: &[usize],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
    observe: impl FnMut(Message<'_, R>),
) -> Vec<R> {
    run_pool(items, Some(order), threads, true, work, observe)
}

fn run_pool<T: Sync, R: Send>(
    items: &[T],
    order: Option<&[usize]>,
    threads: usize,
    ticks: bool,
    work: impl Fn(&T) -> R + Sync,
    observe: impl FnMut(Message<'_, R>),
) -> Vec<R> {
    if items.is_empty() {
        return Vec::new();
    }
    let next = AtomicUsize::new(0);
    let (sender, receiver) = mpsc::channel();
    let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
    thread::scope(|scope| {
        let (next, work) = (&next, &work);
        for _ in 0..threads.clamp(1, items.len()) {
            let sender = sender.clone();
            scope.spawn(move || worker(items, order, next, work, &sender));
        }
        // The receiver ends when all workers drop their senders.
        drop(sender);
        receive(&receiver, &mut results, ticks, observe);
    });
    results.into_iter().flatten().collect()
}

fn worker<T, R>(
    items: &[T],
    order: Option<&[usize]>,
    next: &AtomicUsize,
    work: impl Fn(&T) -> R,
    sender: &Sender<Sent<R>>,
) {
    loop {
        let slot = next.fetch_add(1, Ordering::Relaxed);
        let index = match order {
            Some(order) => match order.get(slot) {
                Some(&index) => index,
                None => return,
            },
            None => slot,
        };
        let Some(item) = items.get(index) else {
            return;
        };
        // A send fails only when the receiver is gone, and then no one needs the result.
        if sender.send(Sent::Started(index)).is_err()
            || sender.send(Sent::Finished(index, work(item))).is_err()
        {
            return;
        }
    }
}

fn receive<R>(
    receiver: &Receiver<Sent<R>>,
    results: &mut [Option<R>],
    ticks: bool,
    mut observe: impl FnMut(Message<'_, R>),
) {
    loop {
        let message = if ticks {
            match receiver.recv_timeout(TICK) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => {
                    observe(Message::Tick);
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => None,
            }
        } else {
            receiver.recv().ok()
        };
        let Some(message) = message else { return };
        match message {
            Sent::Started(index) => observe(Message::Started(index)),
            Sent::Finished(index, result) => {
                observe(Message::Finished(index, &result));
                results[index] = Some(result);
            }
        }
    }
}
