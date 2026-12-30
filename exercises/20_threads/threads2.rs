// Building on the last exercise, we want all of the threads to complete their
// work. But this time, the spawned threads need to be in charge of updating a
// shared value: `JobStatus.jobs_done`

use std::{sync::Arc, thread, time::Duration};

struct JobStatus {
    jobs_done: u32,
}

fn run_jobs(job_count: u32) -> u32 {
    // TODO: `Arc` isn't enough if you want a **mutable** shared state.
    let status = Arc::new(JobStatus { jobs_done: 0 });

    let mut handles = Vec::new();
    for _ in 0..job_count {
        let status_shared = Arc::clone(&status);
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));

            // TODO: You must take an action before you update a shared value.
            status_shared.jobs_done += 1;
        });
        handles.push(handle);
    }

    // Waiting for all jobs to complete.
    for handle in handles {
        handle.join().unwrap();
    }

    // TODO: Return the value of `JobStatus.jobs_done`.
    todo!()
}

fn main() {
    println!("Jobs done: {}", run_jobs(10));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_completed_jobs() {
        for job_count in [1, 10] {
            assert_eq!(run_jobs(job_count), job_count);
        }
    }
}
