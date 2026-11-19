use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::sleep;
use std::time::Duration;

use crate::run::pool::{Message, map, map_observed, threads};

#[test]
fn results_are_in_the_order_of_the_items() {
    let items: Vec<u64> = (0..20).collect();
    let results = map(&items, 4, |item| {
        sleep(Duration::from_millis(20 - item));
        item * 2
    });
    assert_eq!(results, (0..20).map(|item| item * 2).collect::<Vec<u64>>());
}

#[test]
fn at_most_the_given_number_of_threads_run_at_one_time() {
    let running = AtomicUsize::new(0);
    let most = AtomicUsize::new(0);
    let items = [0; 8];
    map(&items, 2, |_| {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        sleep(Duration::from_millis(30));
        running.fetch_sub(1, Ordering::SeqCst);
    });
    assert_eq!(most.load(Ordering::SeqCst), 2);
}

#[test]
fn no_items_make_no_results() {
    let items: [u8; 0] = [];
    assert_eq!(map(&items, 4, |item| *item).len(), 0);
}

#[test]
fn the_pool_has_at_least_one_thread() {
    assert!(threads() >= 1);
}

#[test]
fn each_item_starts_before_it_finishes_and_ticks_come_while_waiting() {
    let items = [0, 1, 2];
    let mut seen = Vec::new();
    let mut ticks = 0;
    map_observed(
        &items,
        1,
        |_| sleep(Duration::from_millis(150)),
        |message| match message {
            Message::Started(index) => seen.push(format!("start {index}")),
            Message::Finished(index, ()) => seen.push(format!("finish {index}")),
            Message::Tick => ticks += 1,
        },
    );
    assert_eq!(
        seen,
        [
            "start 0", "finish 0", "start 1", "finish 1", "start 2", "finish 2"
        ]
    );
    assert!(ticks >= 1);
}
