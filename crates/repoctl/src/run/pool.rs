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
    map_observed(items, threads, work, |_| {})
}

/// Like `map`. The calling thread also reports each message to `observe` while the
/// workers run.
pub(crate) fn map_observed<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
    observe: impl FnMut(Message<'_, R>),
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let (sender, receiver) = mpsc::channel();
    let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
    thread::scope(|scope| {
        let (next, work) = (&next, &work);
        for _ in 0..threads.clamp(1, items.len().max(1)) {
            let sender = sender.clone();
            scope.spawn(move || worker(items, next, work, &sender));
        }
        // The receiver ends when all workers drop their senders.
        drop(sender);
        receive(&receiver, &mut results, observe);
    });
    results.into_iter().flatten().collect()
}

fn worker<T, R>(items: &[T], next: &AtomicUsize, work: impl Fn(&T) -> R, sender: &Sender<Sent<R>>) {
    loop {
        let index = next.fetch_add(1, Ordering::Relaxed);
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
    mut observe: impl FnMut(Message<'_, R>),
) {
    loop {
        match receiver.recv_timeout(TICK) {
            Ok(Sent::Started(index)) => observe(Message::Started(index)),
            Ok(Sent::Finished(index, result)) => {
                observe(Message::Finished(index, &result));
                results[index] = Some(result);
            }
            Err(RecvTimeoutError::Timeout) => observe(Message::Tick),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
