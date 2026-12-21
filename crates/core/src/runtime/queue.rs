//! One generation at a time, with bounded priority for interactive requests.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::sync::Notify;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Priority {
    Interactive,
    Background,
}

#[derive(Default)]
struct State {
    active: bool,
    next: u64,
    interactive_streak: u8,
    waiting: VecDeque<(u64, Priority)>,
}

#[derive(Default)]
pub(crate) struct Queue {
    state: Mutex<State>,
    changed: Notify,
}
struct Ticket {
    queue: Arc<Queue>,
    id: u64,
    pending: bool,
}
impl Drop for Ticket {
    fn drop(&mut self) {
        if self.pending {
            self.queue
                .state
                .lock()
                .unwrap()
                .waiting
                .retain(|(id, _)| *id != self.id);
            self.queue.changed.notify_waiters();
        }
    }
}
pub(crate) struct Lease {
    queue: Arc<Queue>,
    pub(crate) wait_ms: u64,
}
impl Drop for Lease {
    fn drop(&mut self) {
        self.queue.state.lock().unwrap().active = false;
        self.queue.changed.notify_waiters();
    }
}
impl Queue {
    pub(crate) async fn acquire(self: &Arc<Self>, priority: Priority) -> Lease {
        let started = Instant::now();
        let id = {
            let mut state = self.state.lock().unwrap();
            let id = state.next;
            state.next = state.next.wrapping_add(1);
            state.waiting.push_back((id, priority));
            id
        };
        let mut ticket = Ticket {
            queue: self.clone(),
            id,
            pending: true,
        };
        loop {
            let notified = self.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut state = self.state.lock().unwrap();
                let interactive = state
                    .waiting
                    .iter()
                    .find(|(_, p)| *p == Priority::Interactive)
                    .map(|(id, _)| *id);
                let background = state
                    .waiting
                    .iter()
                    .find(|(_, p)| *p == Priority::Background)
                    .map(|(id, _)| *id);
                let chosen = if state.interactive_streak >= 3 && background.is_some() {
                    background
                } else {
                    interactive.or(background)
                };
                if !state.active && chosen == Some(id) {
                    state.waiting.retain(|(candidate, _)| *candidate != id);
                    state.active = true;
                    state.interactive_streak = if priority == Priority::Interactive {
                        state.interactive_streak.saturating_add(1)
                    } else {
                        0
                    };
                    ticket.pending = false;
                    return Lease {
                        queue: self.clone(),
                        wait_ms: started.elapsed().as_millis().min(u64::MAX as u128) as u64,
                    };
                }
            }
            notified.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn wait_for(queue: &Queue, n: usize) {
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if queue.state.lock().unwrap().waiting.len() == n {
                    return;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn priority_is_bounded_and_cancelled_waiters_are_removed() {
        let queue = Arc::new(Queue::default());
        let first = queue.acquire(Priority::Interactive).await;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut tasks = Vec::new();
        for (id, priority) in [
            (0, Priority::Background),
            (1, Priority::Interactive),
            (2, Priority::Interactive),
            (3, Priority::Interactive),
            (4, Priority::Interactive),
        ] {
            let q = queue.clone();
            let tx = tx.clone();
            tasks.push(tokio::spawn(async move {
                let _lease = q.acquire(priority).await;
                tx.send(id).unwrap();
            }));
            wait_for(&queue, tasks.len()).await;
        }
        let q = queue.clone();
        let cancelled = tokio::spawn(async move { q.acquire(Priority::Background).await });
        wait_for(&queue, 6).await;
        cancelled.abort();
        let _ = cancelled.await;
        wait_for(&queue, 5).await;
        drop(first);
        let mut order = Vec::new();
        for _ in 0..5 {
            order.push(rx.recv().await.unwrap());
        }
        assert_eq!(order, vec![1, 2, 0, 3, 4]);
        for task in tasks {
            task.await.unwrap();
        }
    }
}
