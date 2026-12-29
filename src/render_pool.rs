//! A pool of render workers, shared by everything that rasterizes pages.
//!
//! The pool knows nothing about pages. It keeps a queue of tasks, runs each task on a worker of the output
//! target the task asks for, and hands the results back. What a worker does with a task is decided by the
//! factory the pool is given, so the rendering code stays separate from the pool.
//!
//! Workers come and go: the pool starts enough of them for the tasks waiting (within the processors and the free
//! memory of the host), and a worker that has been idle for a while stops, except that a minimum is kept while
//! the owner needs rendering.

mod memory;
mod policy;

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use memory::MemoryReading;
use policy::worker_count;

/// How long a worker waits for a task before it is considered idle.
const IDLE_WORKER_LIFETIME: Duration = Duration::from_secs(10);

/// The kinds of output a worker can make. Only raster output exists now; SVG and PDF output can join it later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum OutputTarget {
    Raster,
    Pdf,
}

/// How soon a task should run. Interactive tasks run before background ones, which is how a view stays responsive
/// while a long export is under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Priority {
    /// Something the user is looking at.
    Interactive,
    /// Something the user is likely to look at next.
    Nearby,
    Background,
}

/// A task for the pool, and how it should be run.
pub(crate) struct Submission<T> {
    pub(crate) target: OutputTarget,
    pub(crate) priority: Priority,
    /// When this is set, the task is dropped if it has not started yet.
    pub(crate) cancel: Option<Arc<AtomicBool>>,
    pub(crate) task: T,
}

/// Makes the function a worker runs its tasks with, for one output target.
type Factory<T, O> = dyn Fn(OutputTarget) -> Box<dyn FnMut(T) -> O + Send> + Send + Sync;

struct Queued<T> {
    order: u64,
    submission: Submission<T>,
}

struct State<T> {
    queue: VecDeque<Queued<T>>,
    order: u64,
    /// Tasks being run right now.
    busy: usize,
    /// Workers running, by output target.
    workers: HashMap<OutputTarget, usize>,
    /// Workers kept running for each target even when nothing is waiting.
    minimum: usize,
    shutdown: bool,
    /// Tasks whose work panicked. Their results never come, so owners check this as they wait.
    failures: usize,
}

struct Shared<T> {
    state: Mutex<State<T>>,
    ready: Condvar,
}

/// The index of the task a worker for `target` should run next: the most urgent, and the oldest of those.
fn next_index<T>(queue: &VecDeque<Queued<T>>, target: OutputTarget) -> Option<usize> {
    queue
        .iter()
        .enumerate()
        .filter(|(_, queued)| queued.submission.target == target)
        .min_by_key(|(_, queued)| (queued.submission.priority, queued.order))
        .map(|(index, _)| index)
}

fn is_cancelled<T>(submission: &Submission<T>) -> bool {
    submission.cancel.as_ref().is_some_and(|cancel| cancel.load(Ordering::Relaxed))
}

fn lock<T>(shared: &Shared<T>) -> MutexGuard<'_, State<T>> {
    // A task that panicked does not stop the others, so a poisoned lock is still used.
    shared.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A pool of render workers that run tasks of type `T` and produce results of type `O`.
pub(crate) struct RenderPool<T: Send + 'static, O: Send + 'static> {
    shared: Arc<Shared<T>>,
    factory: Arc<Factory<T, O>>,
    results_sender: Sender<O>,
    results: Receiver<O>,
    memory: MemoryReading,
    processors: usize,
    idle_lifetime: Duration,
}

impl<T: Send + 'static, O: Send + 'static> RenderPool<T, O> {
    /// A pool that makes its workers with `factory`, for the processors and the lifetime of an idle worker of this
    /// host.
    pub(crate) fn new(factory: impl Fn(OutputTarget) -> Box<dyn FnMut(T) -> O + Send> + Send + Sync + 'static) -> Self {
        let processors = thread::available_parallelism().map_or(1, std::num::NonZero::get);
        Self::with_limits(factory, processors, IDLE_WORKER_LIFETIME)
    }

    /// A pool for a host with `processors` logical processors, so that at most `processors - 1` workers run.
    pub(crate) fn with_processors(
        factory: impl Fn(OutputTarget) -> Box<dyn FnMut(T) -> O + Send> + Send + Sync + 'static,
        processors: usize,
    ) -> Self {
        Self::with_limits(factory, processors, IDLE_WORKER_LIFETIME)
    }

    fn with_limits(
        factory: impl Fn(OutputTarget) -> Box<dyn FnMut(T) -> O + Send> + Send + Sync + 'static,
        processors: usize,
        idle_lifetime: Duration,
    ) -> Self {
        let (results_sender, results) = mpsc::channel();
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    queue: VecDeque::new(),
                    order: 0,
                    busy: 0,
                    workers: HashMap::new(),
                    minimum: 0,
                    shutdown: false,
                    failures: 0,
                }),
                ready: Condvar::new(),
            }),
            factory: Arc::new(factory),
            results_sender,
            results,
            memory: MemoryReading::default(),
            processors,
            idle_lifetime,
        }
    }

    /// Queues a task, and starts workers for the tasks waiting when the host has the processors and the memory.
    pub(crate) fn submit(&mut self, submission: Submission<T>) {
        let free = self.memory.free_bytes();
        let target = submission.target;
        let mut state = lock(&self.shared);
        if state.shutdown {
            return;
        }
        let order = state.order;
        state.order += 1;
        state.queue.push_back(Queued { order, submission });
        let pending = state.queue.len() + state.busy;
        let wanted = worker_count(pending, free, self.processors);
        let mut running = state.workers.get(&target).copied().unwrap_or(0);
        while running < wanted {
            let render = (self.factory)(target);
            let started = spawn_worker(
                self.shared.clone(),
                target,
                render,
                self.results_sender.clone(),
                self.idle_lifetime,
            );
            if !started {
                break;
            }
            running += 1;
        }
        state.workers.insert(target, running);
        drop(state);
        self.shared.ready.notify_all();
    }

    /// Looks over the tasks that have not started yet: `priority_of` says how soon each should run now, or that it is no
    /// longer wanted. The unwanted ones are taken out of the queue and returned; their results never come.
    pub(crate) fn revise(&self, mut priority_of: impl FnMut(&T, Priority) -> Option<Priority>) -> Vec<T> {
        let mut state = lock(&self.shared);
        let mut dropped = Vec::new();
        for mut queued in std::mem::take(&mut state.queue) {
            match priority_of(&queued.submission.task, queued.submission.priority) {
                Some(priority) => {
                    queued.submission.priority = priority;
                    state.queue.push_back(queued);
                }
                None => dropped.push(queued.submission.task),
            }
        }
        dropped
    }

    /// Sets how many workers stay running for each output target when nothing is waiting. Owners that need
    /// rendering keep one; with nothing to render, the minimum is zero and every worker stops when idle.
    pub(crate) fn set_minimum(&self, minimum: usize) {
        lock(&self.shared).minimum = minimum;
        self.shared.ready.notify_all();
    }

    /// The results that have been produced since the last call, in the order they were produced.
    pub(crate) fn take_results(&self) -> Vec<O> {
        self.results.try_iter().collect()
    }

    /// Waits up to `timeout` for the next result. Nothing comes back when the wait ends first.
    pub(crate) fn wait_result(&self, timeout: Duration) -> Option<O> {
        self.results.recv_timeout(timeout).ok()
    }

    /// How many tasks have panicked. Their results never come.
    pub(crate) fn failures(&self) -> usize {
        lock(&self.shared).failures
    }

    #[cfg(test)]
    fn live_workers(&self) -> usize {
        lock(&self.shared).workers.values().sum()
    }

    #[cfg(test)]
    fn outstanding(&self) -> usize {
        let state = lock(&self.shared);
        state.queue.len() + state.busy
    }
}

impl<T: Send + 'static, O: Send + 'static> Drop for RenderPool<T, O> {
    fn drop(&mut self) {
        lock(&self.shared).shutdown = true;
        self.shared.ready.notify_all();
    }
}

/// Starts one worker thread for `target`. Returns false when the thread could not be started.
fn spawn_worker<T: Send + 'static, O: Send + 'static>(
    shared: Arc<Shared<T>>,
    target: OutputTarget,
    mut render: Box<dyn FnMut(T) -> O + Send>,
    results: Sender<O>,
    idle_lifetime: Duration,
) -> bool {
    thread::Builder::new()
        .name(format!("render-worker-{target:?}"))
        .spawn(move || worker_loop(&shared, target, &mut render, &results, idle_lifetime))
        .is_ok()
}

fn worker_loop<T, O>(
    shared: &Shared<T>,
    target: OutputTarget,
    render: &mut Box<dyn FnMut(T) -> O + Send>,
    results: &Sender<O>,
    idle_lifetime: Duration,
) {
    loop {
        let submission = {
            let mut state = lock(shared);
            loop {
                if state.shutdown {
                    retire(&mut state, target);
                    return;
                }
                if let Some(index) = next_index(&state.queue, target)
                    && let Some(queued) = state.queue.remove(index)
                {
                    if is_cancelled(&queued.submission) {
                        continue;
                    }
                    state.busy += 1;
                    break queued.submission;
                }
                let (waited, timeout) = shared.ready.wait_timeout(state, idle_lifetime).unwrap_or_else(std::sync::PoisonError::into_inner);
                state = waited;
                let running = state.workers.get(&target).copied().unwrap_or(0);
                if timeout.timed_out() && running > state.minimum && next_index(&state.queue, target).is_none() {
                    retire(&mut state, target);
                    return;
                }
            }
        };
        // A task that panics is counted as a failure; the worker itself carries on with the next task.
        let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render(submission.task)));
        match output {
            // The owner may have stopped listening, in which case the output is simply dropped.
            Ok(output) => {
                let _ = results.send(output);
            }
            Err(_) => lock(shared).failures += 1,
        }
        lock(shared).busy -= 1;
    }
}

fn retire<T>(state: &mut State<T>, target: OutputTarget) {
    if let Some(running) = state.workers.get_mut(&target) {
        *running = running.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn doubling() -> impl Fn(OutputTarget) -> Box<dyn FnMut(u32) -> u32 + Send> + Send + Sync {
        |_| Box::new(|value| value * 2)
    }

    fn submission(task: u32, priority: Priority) -> Submission<u32> {
        Submission { target: OutputTarget::Raster, priority, cancel: None, task }
    }

    /// Waits until `count` results have arrived, or fails after a few seconds.
    fn collect(pool: &RenderPool<u32, u32>, count: usize) -> Vec<u32> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut results = Vec::new();
        while results.len() < count && Instant::now() < deadline {
            results.extend(pool.take_results());
            thread::sleep(Duration::from_millis(5));
        }
        results
    }

    #[test]
    fn tasks_are_run_and_their_results_returned() {
        let mut pool = RenderPool::with_limits(doubling(), 4, IDLE_WORKER_LIFETIME);
        for task in 1..=3 {
            pool.submit(submission(task, Priority::Interactive));
        }
        let mut results = collect(&pool, 3);
        results.sort_unstable();
        assert_eq!(results, [2, 4, 6]);
    }

    #[test]
    fn the_most_urgent_then_the_oldest_task_is_run_first() {
        let mut queue = VecDeque::new();
        for (order, priority) in [(0, Priority::Background), (1, Priority::Interactive), (2, Priority::Interactive)] {
            queue.push_back(Queued { order, submission: submission(order as u32, priority) });
        }
        assert_eq!(next_index(&queue, OutputTarget::Raster), Some(1));
        queue.remove(1);
        assert_eq!(next_index(&queue, OutputTarget::Raster), Some(1));
        queue.remove(1);
        assert_eq!(next_index(&queue, OutputTarget::Raster), Some(0));
    }

    #[test]
    fn a_task_cancelled_before_it_starts_is_dropped() {
        let mut pool = RenderPool::with_limits(doubling(), 4, IDLE_WORKER_LIFETIME);
        let cancel = Arc::new(AtomicBool::new(true));
        pool.submit(Submission { target: OutputTarget::Raster, priority: Priority::Interactive, cancel: Some(cancel), task: 100 });
        pool.submit(submission(5, Priority::Interactive));
        assert_eq!(collect(&pool, 1), [10]);
        thread::sleep(Duration::from_millis(50));
        assert!(pool.take_results().is_empty());
    }

    #[test]
    fn a_task_that_panics_is_counted_and_the_others_still_finish() {
        let factory = |_: OutputTarget| -> Box<dyn FnMut(u32) -> u32 + Send> {
            Box::new(|value| {
                assert_ne!(value, 0, "a task that panics");
                value * 2
            })
        };
        let mut pool = RenderPool::with_limits(factory, 4, IDLE_WORKER_LIFETIME);
        pool.submit(submission(0, Priority::Interactive));
        pool.submit(submission(5, Priority::Interactive));
        assert_eq!(collect(&pool, 1), [10]);
        let deadline = Instant::now() + Duration::from_secs(5);
        while pool.failures() == 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(pool.failures(), 1);
    }

    #[test]
    fn idle_workers_stop_and_a_minimum_is_kept() {
        let mut pool = RenderPool::with_limits(doubling(), 4, Duration::from_millis(30));
        pool.submit(submission(1, Priority::Interactive));
        collect(&pool, 1);
        let deadline = Instant::now() + Duration::from_secs(2);
        while pool.live_workers() > 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(pool.live_workers(), 0);

        pool.set_minimum(1);
        pool.submit(submission(2, Priority::Interactive));
        collect(&pool, 1);
        thread::sleep(Duration::from_millis(200));
        assert_eq!(pool.live_workers(), 1);
        assert_eq!(pool.outstanding(), 0);
    }

    #[test]
    fn what_is_no_longer_wanted_leaves_the_queue_and_the_rest_is_reordered() {
        let (entered, first_runs) = mpsc::channel();
        let (release, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let mut pool: RenderPool<u32, u32> = RenderPool::with_processors(
            move |_| {
                let (entered, held) = (entered.clone(), held.clone());
                Box::new(move |task| {
                    if task == 0 {
                        let _ = entered.send(());
                        let _ = held.lock().map(|held| held.recv());
                    }
                    task
                })
            },
            2,
        );
        // One worker, kept busy by the first task while the others wait.
        for task in 0..6 {
            pool.submit(submission(task, Priority::Interactive));
        }
        first_runs.recv_timeout(Duration::from_secs(5)).expect("the first task runs");
        let dropped = pool.revise(|task, _| match task {
            1 | 2 => None,
            5 => Some(Priority::Interactive),
            _ => Some(Priority::Nearby),
        });
        assert_eq!(dropped, [1, 2], "the task that is running is not in the queue any more");
        release.send(()).expect("the worker waits");
        let results: Vec<u32> = (0..4).filter_map(|_| pool.wait_result(Duration::from_secs(5))).collect();
        assert_eq!(results, [0, 5, 3, 4]);
        assert!(pool.wait_result(Duration::from_millis(50)).is_none(), "nothing comes of the dropped ones");
    }
}
