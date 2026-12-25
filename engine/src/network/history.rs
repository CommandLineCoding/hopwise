//! The event log, the history of earlier states, and moving the clock.

use super::*;

impl Network {
    // The event log and the history

    #[allow(clippy::too_many_arguments)]
    pub(super) fn log_event(
        &mut self,
        at_device: DeviceId,
        last_device: Option<DeviceId>,
        port: String,
        link: Option<LinkId>,
        inbound: Option<FrameInfo>,
        proto: Proto,
        summary: String,
        recorded: Recorded,
    ) {
        if self.event_log.len() >= EVENT_LOG_LIMIT {
            let drop = EVENT_LOG_LIMIT / 2;
            self.event_log.drain(..drop);
            self.event_base += drop;
        }
        let index = self.event_base + self.event_log.len();
        self.event_log.push(FrameEvent {
            index,
            time_us: self.now,
            last_device,
            at_device,
            port,
            link,
            proto,
            summary,
            inbound,
            outbound: recorded.sends,
            steps: recorded.notes,
        });
        self.events.push(SimEvent::FrameEvent { index });
    }

    /// A device made a frame without receiving one, for example a ping typed in a terminal.
    /// Returns true when it did, and that is an event of its own.
    pub(super) fn log_origination(&mut self, device: DeviceId, recorded: Recorded) -> bool {
        let Some(first) = recorded.sends.first() else {
            return false;
        };
        let (port, proto, summary) = (first.port.clone(), first.proto, first.summary.clone());
        self.log_event(device, None, port, None, None, proto, summary, recorded);
        true
    }

    /// Number of entries the log has had so far, counting the ones that were dropped.
    pub fn event_count(&self) -> usize {
        self.event_base + self.event_log.len()
    }

    pub fn event_rows(&self) -> Vec<EventRow> {
        self.event_log.iter().map(FrameEvent::row).collect()
    }

    pub fn event_detail(&self, index: usize) -> Option<&FrameEvent> {
        index
            .checked_sub(self.event_base)
            .and_then(|i| self.event_log.get(i))
    }

    /// Turns the history on or off. It is on while the app is in simulation mode.
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
        if !on {
            self.history.clear();
        }
    }

    pub(super) fn push_history(&mut self) {
        if !self.recording {
            return;
        }
        let history = std::mem::take(&mut self.history);
        let log = std::mem::take(&mut self.event_log);
        let mut copy = self.clone();
        self.history = history;
        self.event_log = log;
        copy.history = Vec::new();
        self.history.push((Box::new(copy), self.event_log.len()));
        if self.history.len() > HISTORY_LIMIT {
            self.history.remove(0);
        }
    }

    pub(super) fn drop_history_entry(&mut self) {
        if self.recording {
            self.history.pop();
        }
    }

    /// Runs until the next frame is made or received, and stops. Returns false when
    /// nothing is left to happen.
    pub fn step_event(&mut self) -> bool {
        self.push_history();
        let before = self.event_count();
        // With only background work left, such as RIP ticks, give up after a long stretch
        // of simulated time in which nothing happened.
        let mut idle_steps = 0u32;
        while let Some(entry) = self.pop() {
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
            if self.event_count() > before {
                return true;
            }
            if self.foreground == 0 {
                idle_steps += 1;
                if idle_steps > BACKGROUND_STEP_LIMIT {
                    break;
                }
            }
        }
        self.drop_history_entry();
        false
    }

    /// Goes back to the state before the last event. Returns false at the start.
    pub fn rewind(&mut self) -> bool {
        let Some((state, log_len)) = self.history.pop() else {
            return false;
        };
        let history = std::mem::take(&mut self.history);
        let mut log = std::mem::take(&mut self.event_log);
        let base = self.event_base;
        let recording = self.recording;
        *self = *state;
        log.truncate(log_len);
        self.event_log = log;
        self.event_base = base;
        self.history = history;
        self.recording = recording;
        self.pdus_changed = true;
        self.events.push(SimEvent::Rewound {
            events: self.event_count(),
        });
        true
    }

    /// Moves the clock forward by `real_us` of wall-clock time.
    ///
    /// While frames are on cables, one microsecond of simulated time takes
    /// `slow` microseconds to play, so the movement can be followed on screen.
    /// When nothing is on a cable, the clock jumps straight to the next timer.
    pub fn advance(&mut self, real_us: f64, slow: f64) -> Update {
        let slow = slow.max(1.0);
        let mut budget = real_us.max(0.0);
        while let Some(next) = self.queue.peek() {
            let gap = next.at.saturating_sub(self.now);
            // Only background work waiting: the clock runs at the speed of the real one.
            let background_only = self.foreground == 0;
            let cost = if self.in_flight > 0 {
                gap as f64 * slow
            } else if background_only {
                gap as f64
            } else {
                0.0
            };
            if cost > budget {
                let rate = if background_only { 1.0 } else { slow };
                self.now += (budget / rate) as Time;
                budget = 0.0;
                break;
            }
            budget -= cost;
            // Playing in simulation mode keeps a snapshot before each event, so Back works afterwards.
            // It is taken before the task leaves the queue, or Back would lose that task.
            self.push_history();
            let before = self.event_count();
            let entry = self.pop().expect("peeked entry");
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
            if self.event_count() == before {
                self.drop_history_entry();
            }
        }
        if self.queue.is_empty() && budget > 0.0 {
            self.now += budget as Time;
        }
        self.take_update()
    }

    /// Runs until nothing is left to happen, ignoring playback speed. Used by tests.
    pub fn run_until_idle(&mut self) -> Update {
        // Background work, such as RIP's tick, does not count: it never ends.
        while self.foreground > 0 {
            let Some(entry) = self.pop() else { break };
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
        }
        self.take_update()
    }

    /// Runs everything up to `us` microseconds from now, background work included.
    /// Used by tests, to let RIP run for a while.
    pub fn run_for(&mut self, us: Time) -> Update {
        let target = self.now + us;
        while self.queue.peek().is_some_and(|e| e.at <= target) {
            let Some(entry) = self.pop() else { break };
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
        }
        self.now = target;
        self.take_update()
    }

    pub fn take_update(&mut self) -> Update {
        if self.transits_sent < MAX_TRANSITS_PER_UPDATE {
            self.sampling = false;
        }
        self.transits_sent = 0;
        Update {
            time_us: self.now,
            events: std::mem::take(&mut self.events),
            terminal: std::mem::take(&mut self.terminal),
            pdus: if std::mem::take(&mut self.pdus_changed) {
                Some(self.pdu_views())
            } else {
                None
            },
            busy: self.foreground > 0,
        }
    }
}
