use std::collections::VecDeque;
use std::path::PathBuf;

use serde::Serialize;

use super::download::Outcome;

const MAX_PARALLEL: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub ref_id: u64,
    pub dir: PathBuf,
    pub batch: u32,
}

/// Snapshot limits (memory bound of the queue and of the JSON sent to the page).
const MAX_JOBS: usize = 100;
const MAX_BATCHES: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobInfo {
    ref_id: u64,
    state: &'static str,
    received: u64,
    expected: u64,
    batch: u32,
}

/// `folder` is only the last component of the chosen directory, never the full path.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatchInfo {
    id: u32,
    folder: String,
}

/// Field names are the JS keys of `Ilion.progress` (bar.js).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Progress {
    pub total: usize,
    pub done: usize,
    pub failed: usize,
    pub paused: bool,
    pub received: u64,
    pub expected: u64,
    pub jobs: Vec<JobInfo>,
    pub batches: Vec<BatchInfo>,
}

/// A running job with its byte counters.
struct Active {
    job: Job,
    received: u64,
    expected: Option<u64>,
}

/// A finished job in the history.
struct Finished {
    ref_id: u64,
    batch: u32,
    saved: bool,
}

#[derive(Default)]
pub struct Queue {
    pending: VecDeque<Job>,
    active: Vec<Active>,
    /// Oldest first; survives the counter reset of a new batch.
    history: VecDeque<Finished>,
    /// Target folder per batch, oldest first.
    dirs: VecDeque<(u32, PathBuf)>,
    next_batch: u32,
    done: usize,
    failed: usize,
    paused: bool,
    just_resumed: bool,
}

impl JobInfo {
    fn new(ref_id: u64, batch: u32, state: &'static str, received: u64, expected: u64) -> Self {
        Self { ref_id, state, received, expected, batch }
    }
}

impl Queue {
    /// One call is one batch; `None` if every id was already queued or running.
    pub fn push(&mut self, ids: &[u64], dir: PathBuf) -> Option<u32> {
        if self.pending.is_empty() && self.active.is_empty() {
            self.done = 0;
            self.failed = 0;
            self.just_resumed = false;
        }
        let batch = self.next_batch;
        let before = self.pending.len();
        for &ref_id in ids {
            if !self.pending.iter().any(|j| j.ref_id == ref_id) && !self.active.iter().any(|a| a.job.ref_id == ref_id) {
                self.pending.push_back(Job { ref_id, dir: dir.clone(), batch });
            }
        }
        if self.pending.len() == before {
            return None;
        }
        self.next_batch += 1;
        self.dirs.push_back((batch, dir));
        // Batches with queued or running jobs stay, so their folder button keeps working.
        while self.dirs.len() > MAX_BATCHES {
            let live = |b: u32| self.pending.iter().any(|j| j.batch == b) || self.active.iter().any(|a| a.job.batch == b);
            let Some(i) = self.dirs.iter().position(|d| !live(d.0)) else { break };
            self.dirs.remove(i);
        }
        Some(batch)
    }

    fn record(&mut self, job: &Job, saved: bool) {
        self.history.push_back(Finished { ref_id: job.ref_id, batch: job.batch, saved });
        if self.history.len() > MAX_JOBS {
            self.history.pop_front();
        }
    }

    /// Pure lookup for `open_folder`: only batches this queue created are known.
    pub fn folder(&self, batch: u32) -> Option<PathBuf> {
        self.dirs.iter().find(|d| d.0 == batch).map(|d| d.1.clone())
    }

    pub fn next_job(&mut self) -> Option<Job> {
        if self.paused || self.active.len() >= MAX_PARALLEL {
            return None;
        }
        let job = self.pending.pop_front()?;
        self.active.push(Active { job: job.clone(), received: 0, expected: None });
        Some(job)
    }

    pub fn report(&mut self, ref_id: u64, received: u64, expected: Option<u64>) {
        if let Some(a) = self.active.iter_mut().find(|a| a.job.ref_id == ref_id) {
            (a.received, a.expected) = (received, expected);
        }
    }

    /// `true` if exactly this call triggered the pause.
    pub fn finish(&mut self, job: Job, outcome: Outcome) -> bool {
        self.active.retain(|a| a.job.ref_id != job.ref_id);
        match outcome {
            Outcome::Saved => self.saved(&job),
            Outcome::Failed => self.failed(&job),
            Outcome::NeedsLogin if self.just_resumed => self.give_up_all(&job),
            Outcome::NeedsLogin => return self.pause_for_login(job),
        }
        false
    }

    fn saved(&mut self, job: &Job) {
        self.record(job, true);
        self.done += 1;
        self.just_resumed = false;
    }

    fn failed(&mut self, job: &Job) {
        self.record(job, false);
        self.failed += 1;
    }

    /// Re-login did not help: give up on everything instead of looping to the login page.
    fn give_up_all(&mut self, job: &Job) {
        self.failed += 1 + self.pending.len();
        self.record(job, false);
        for j in std::mem::take(&mut self.pending) {
            self.record(&j, false);
        }
    }

    /// Requeues the job and pauses; `true` if this call set the pause.
    fn pause_for_login(&mut self, job: Job) -> bool {
        self.pending.push_front(job);
        !std::mem::replace(&mut self.paused, true)
    }

    pub fn resume(&mut self) -> bool {
        let was_paused = std::mem::take(&mut self.paused);
        self.just_resumed |= was_paused;
        was_paused
    }

    pub fn snapshot(&self) -> Progress {
        let finished = self.history.iter().map(|f| JobInfo::new(f.ref_id, f.batch, if f.saved { "done" } else { "failed" }, 0, 0));
        let active = self.active.iter().map(|a| JobInfo::new(a.job.ref_id, a.job.batch, "active", a.received, a.expected.unwrap_or(0)));
        let pending = self.pending.iter().map(|j| JobInfo::new(j.ref_id, j.batch, "queued", 0, 0));
        let all: Vec<_> = finished.chain(active).chain(pending).collect();
        let jobs = all[all.len().saturating_sub(MAX_JOBS)..].to_vec();
        let batches = self.dirs.iter().map(|(id, dir)| BatchInfo {
            id: *id,
            folder: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        });
        Progress {
            total: self.done + self.failed + self.active.len() + self.pending.len(),
            done: self.done,
            failed: self.failed,
            paused: self.paused,
            received: self.active.iter().map(|a| a.received).sum(),
            expected: self.active.iter().map(|a| a.expected.unwrap_or(0)).sum(),
            jobs,
            batches: batches.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn batches_carry_their_dir_through_login_pause() {
        let (a, b) = (PathBuf::from("A"), PathBuf::from("B"));
        let mut q = Queue::default();
        q.push(&[1], a.clone());
        q.push(&[2], b.clone());
        let j1 = q.next_job().unwrap();
        assert_eq!(j1.dir, a);
        assert!(q.finish(j1, Outcome::NeedsLogin));
        assert!(q.resume());
        let (j1, j2) = (q.next_job().unwrap(), q.next_job().unwrap());
        assert_eq!((j1.ref_id, j1.dir), (1, a));
        assert_eq!((j2.ref_id, j2.dir), (2, b));
    }
    fn counts(q: &Queue) -> (usize, usize, usize) {
        let p = q.snapshot();
        (p.total, p.done, p.failed)
    }
    fn states(q: &Queue) -> Vec<(u64, &'static str)> {
        q.snapshot().jobs.iter().map(|j| (j.ref_id, j.state)).collect()
    }
    #[test] fn snapshot_has_per_job_states() {
        let mut q = Queue::default(); q.push(&[1, 2, 3, 4], PathBuf::from("d"));
        let a: Vec<_> = (0..3).map(|_| q.next_job().unwrap()).collect();
        q.report(1, 5, Some(10));
        assert_eq!(states(&q), [(1, "active"), (2, "active"), (3, "active"), (4, "queued")]);
        let j = &q.snapshot().jobs[0];
        assert_eq!((j.received, j.expected, j.batch), (5, 10, 0));
        q.finish(a[0].clone(), Outcome::Saved);
        q.finish(a[1].clone(), Outcome::Failed);
        assert_eq!(states(&q), [(1, "done"), (2, "failed"), (3, "active"), (4, "queued")]);
        assert_eq!(counts(&q), (4, 1, 1));
    }
    #[test] fn login_give_up_marks_rest_failed() {
        let mut q = Queue::default(); q.push(&[1, 2], PathBuf::from("d"));
        let j = q.next_job().unwrap();
        q.finish(j, Outcome::NeedsLogin);
        q.resume();
        let j = q.next_job().unwrap();
        q.finish(j, Outcome::NeedsLogin);
        assert_eq!(states(&q), [(1, "failed"), (2, "failed")]);
    }
    #[test] fn batches_map_to_basename_only() {
        let mut q = Queue::default();
        assert_eq!(q.push(&[1], PathBuf::from("/home/u/Uni/Seminar")), Some(0));
        assert_eq!(q.push(&[1], PathBuf::from("/x")), None, "nothing new, no batch");
        assert_eq!(q.push(&[2], PathBuf::from("/home/u/Mathe")), Some(1));
        let p = q.snapshot();
        assert_eq!(p.batches, [BatchInfo { id: 0, folder: "Seminar".into() }, BatchInfo { id: 1, folder: "Mathe".into() }]);
        assert_eq!(p.jobs.iter().map(|j| j.batch).collect::<Vec<_>>(), [0, 1]);
        assert!(!serde_json::to_string(&p).unwrap().contains("/home"));
    }
    #[test] fn history_survives_new_batch_and_is_bounded() {
        let mut q = Queue::default();
        let ids: Vec<u64> = (1..=150).collect();
        q.push(&ids[..100], PathBuf::from("a"));
        q.push(&ids[100..], PathBuf::from("b"));
        while let Some(j) = q.next_job() { q.finish(j, Outcome::Saved); }
        let p = q.snapshot();
        assert_eq!((p.jobs.len(), p.jobs[0].ref_id, p.total), (100, 51, 150));
        q.push(&[999], PathBuf::from("c"));
        let p = q.snapshot();
        assert_eq!((p.jobs.len(), p.jobs[99].state, p.total), (100, "queued", 1));
        for i in 0..30 {
            q.push(&[2000 + i], PathBuf::from(format!("d{i}")));
            while let Some(j) = q.next_job() { q.finish(j, Outcome::Saved); }
        }
        let p = q.snapshot();
        assert_eq!((p.batches.len(), p.batches[0].id), (20, 13));
        assert_eq!(q.folder(0), None);
    }
    #[test] fn folder_lookup_known_and_unknown() {
        let mut q = Queue::default();
        let b = q.push(&[1], PathBuf::from("/x/y")).unwrap();
        assert_eq!(q.folder(b), Some(PathBuf::from("/x/y")));
        assert_eq!(q.folder(b + 1), None);
    }
    #[test] fn live_batches_are_never_evicted() {
        let mut q = Queue::default();
        q.push(&[1], PathBuf::from("live")); // batch 0 stays queued
        for i in 0..MAX_BATCHES as u64 + 5 {
            q.push(&[100 + i], PathBuf::from("x"));
            let j = q.next_job().unwrap();
            if j.ref_id != 1 { q.finish(j, Outcome::Saved); }
        }
        assert_eq!(q.folder(0), Some(PathBuf::from("live")));
        assert_eq!(q.snapshot().batches.len(), MAX_BATCHES);
        assert_eq!(q.folder(1), None);
    }
    #[test] fn parallel_limit() {
        let mut q = Queue::default(); q.push(&[1, 2, 3, 4, 5], PathBuf::from("d"));
        let a: Vec<_> = (0..3).map(|_| q.next_job().unwrap()).collect();
        assert_eq!(q.next_job(), None);
        q.finish(a[0].clone(), Outcome::Saved);
        assert_eq!(q.next_job().map(|j| j.ref_id), Some(4));
        assert_eq!(counts(&q), (5, 1, 0));
    }
    #[test] fn needs_login_pauses_and_requeues() {
        let mut q = Queue::default(); q.push(&[1, 2], PathBuf::from("d"));
        let (j1, j2) = (q.next_job().unwrap(), q.next_job().unwrap());
        assert!(q.finish(j1, Outcome::NeedsLogin));
        assert!(!q.finish(j2, Outcome::NeedsLogin));
        assert!(q.snapshot().paused);
        assert_eq!(q.next_job(), None);
        assert!(q.resume());
        let mut ids = vec![q.next_job().unwrap().ref_id, q.next_job().unwrap().ref_id]; ids.sort();
        assert_eq!(ids, vec![1, 2]);
        assert_eq!((q.snapshot().total, q.snapshot().done), (2, 0));
        assert!(!q.resume());
    }
    #[test] fn needs_login_after_resume_fails_instead_of_looping() {
        let mut q = Queue::default(); q.push(&[1, 2, 3, 4], PathBuf::from("d"));
        let j = q.next_job().unwrap();
        assert!(q.finish(j, Outcome::NeedsLogin));
        assert!(q.resume());
        let j = q.next_job().unwrap();
        assert!(!q.finish(j, Outcome::NeedsLogin));
        let p = q.snapshot();
        assert!(!p.paused);
        assert_eq!((p.failed, p.done), (4, 0));
        assert_eq!(q.next_job(), None);
    }
    #[test] fn failed_and_bytes() {
        let mut q = Queue::default(); q.push(&[1, 2], PathBuf::from("d"));
        let (j1, _j2) = (q.next_job().unwrap(), q.next_job().unwrap());
        q.report(1, 50, Some(100)); q.report(2, 10, None);
        assert_eq!((q.snapshot().received, q.snapshot().expected), (60, 100));
        q.finish(j1, Outcome::Failed);
        assert_eq!((counts(&q), q.snapshot().received), ((2, 0, 1), 10));
    }
    #[test] fn new_batch_resets_counters() {
        let mut q = Queue::default(); q.push(&[1], PathBuf::from("d"));
        let j = q.next_job().unwrap(); q.finish(j, Outcome::Saved);
        q.push(&[2], PathBuf::from("d"));
        assert_eq!(counts(&q), (1, 0, 0));
    }
    #[test] fn new_batch_clears_stale_just_resumed() {
        let mut q = Queue::default(); q.push(&[1], PathBuf::from("d"));
        let j = q.next_job().unwrap();
        assert!(q.finish(j, Outcome::NeedsLogin));
        assert!(q.resume());
        let j = q.next_job().unwrap();
        q.finish(j, Outcome::Failed);
        q.push(&[2], PathBuf::from("d"));
        let j = q.next_job().unwrap();
        assert!(q.finish(j, Outcome::NeedsLogin));
        assert!(q.snapshot().paused);
    }
    #[test] fn push_skips_queued_and_running() {
        let mut q = Queue::default(); q.push(&[1, 2], PathBuf::from("d"));
        let j1 = q.next_job().unwrap();
        q.push(&[1, 2, 3], PathBuf::from("d"));
        assert_eq!(q.snapshot().total, 3);
        q.finish(j1, Outcome::Saved);
        q.push(&[1], PathBuf::from("d")); // finished files may be downloaded again
        assert_eq!(q.snapshot().total, 4);
    }
}
